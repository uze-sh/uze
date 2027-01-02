//! The person's desktop: what opens a web address in their browser, and
//! whether they asked it for light or dark.

use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// What came of asking for a page in the person's browser.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WebPage {
    /// Handed to this program, which took it. Whether the browser showed it
    /// is the browser's to know.
    Opened(String),
    /// Nothing here opens one.
    NoBrowser,
    /// The person is at another machine, so nothing was started on this one.
    Remote,
}

/// Shows the page at `url` in the person's browser: the one `$BROWSER` names,
/// or else the one their desktop opens addresses with. Takes as long as a
/// launcher does to hand the address over, up to two seconds.
///
/// Only `http` and `https` open: an opener handed a path or another scheme
/// starts whatever the desktop associates with it. The address is always one
/// argument, and never part of a command line an interpreter reads.
pub fn open_web_page(url: &str) -> WebPage {
    Desktop {
        browser: std::env::var_os("BROWSER").unwrap_or_default(),
        remote: is_remote(std::env::var_os),
        openers: imp::openers(),
        patience: Duration::from_secs(2),
    }
    .open(url)
}

/// Whether the person is at another machine, as `variable` of their session
/// says. One a multiplexer kept is that of whoever started it.
fn is_remote(variable: impl Fn(&'static str) -> Option<OsString>) -> bool {
    ["SSH_CONNECTION", "SSH_TTY"]
        .into_iter()
        .any(|name| variable(name).is_some_and(|value| !value.is_empty()))
}

/// What opens a page where this process runs.
struct Desktop {
    /// `$BROWSER`, empty when it is not set.
    browser: OsString,
    remote: bool,
    /// The system's own, in the order they are asked.
    openers: Vec<Opener>,
    /// How long a launcher is given to exit before it is taken to be a
    /// browser running in the foreground.
    patience: Duration,
}

/// A program that opens an address, and how it says it did not.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Opener {
    program: PathBuf,
    /// What precedes the address, or holds its place as `%s`.
    arguments: Vec<String>,
    declines: Declines,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Declines {
    /// It hands the address over and exits at once, and its exit code says
    /// whether it could.
    ByItsExitCode,
    /// Only by failing to start: `rundll32.exe` says nothing of what the
    /// function it called came to, and its exit code is no answer.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    ByNotStarting,
}

impl Opener {
    fn launcher(program: PathBuf) -> Self {
        Self {
            program,
            arguments: Vec::new(),
            declines: Declines::ByItsExitCode,
        }
    }

    #[cfg(not(target_os = "macos"))]
    /// Windows' own, which hands an address to the default browser. It takes
    /// all that follows the function's name as it is: `explorer.exe` splits
    /// its command line at a comma, and `cmd /C start` at an `&`.
    fn of_windows() -> Self {
        Self {
            program: crate::tools::windows_system_directory().join("rundll32.exe"),
            arguments: vec!["url.dll,FileProtocolHandler".to_owned()],
            declines: Declines::ByNotStarting,
        }
    }

    /// An entry of `$BROWSER`: a program, spaces and all, when a file of
    /// that whole path is there; else a program, looked up as the person's
    /// shell would, and its arguments.
    fn named(entry: &Path) -> Option<Self> {
        if entry.is_absolute() && entry.is_file() {
            return Some(Self::launcher(entry.to_path_buf()));
        }
        let text = entry.to_string_lossy();
        let mut words = text.split_whitespace().map(str::to_owned);
        Some(Self {
            program: words.next()?.into(),
            arguments: words.collect(),
            declines: Declines::ByItsExitCode,
        })
    }

    fn name(&self) -> String {
        self.program
            .file_name()
            .unwrap_or(self.program.as_os_str())
            .to_string_lossy()
            .into_owned()
    }

    fn command(&self, url: &str) -> Command {
        let mut command = Command::new(&self.program);
        command.args(self.arguments.iter().map(|word| word.replace("%s", url)));
        if !self.arguments.iter().any(|word| word.contains("%s")) {
            command.arg(url);
        }
        // A browser's startup chatter written to the terminal would land in
        // the middle of the frame.
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    /// Whether it took `url`.
    fn takes(&self, url: &str, patience: Duration) -> bool {
        let Ok(mut child) = self.command(url).spawn() else {
            return false;
        };
        let exited = match self.declines {
            Declines::ByItsExitCode => exit_within(&mut child, patience),
            Declines::ByNotStarting => None,
        };
        if exited.is_none() {
            // Reaped off this thread rather than left a zombie for as long
            // as the program runs.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        exited.unwrap_or(true)
    }
}

/// Whether `child` succeeded, or `None` while it still runs after `patience`.
fn exit_within(child: &mut std::process::Child, patience: Duration) -> Option<bool> {
    let deadline = Instant::now() + patience;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return Some(false),
        }
    }
    None
}

impl Desktop {
    fn open(&self, url: &str) -> WebPage {
        if !is_web_address(url) {
            return WebPage::NoBrowser;
        }
        if self.remote {
            return WebPage::Remote;
        }
        preferred(&self.browser)
            .chain(self.openers.iter().cloned())
            .find(|opener| opener.takes(url, self.patience))
            .map_or(WebPage::NoBrowser, |opener| WebPage::Opened(opener.name()))
    }
}

/// The openers `$BROWSER` names, separated as the platform separates paths.
fn preferred(browser: &OsStr) -> impl Iterator<Item = Opener> {
    std::env::split_paths(browser).filter_map(|entry| Opener::named(&entry))
}

fn is_web_address(url: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
    })
}

/// What the person set their desktop to draw in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorScheme {
    Light,
    Dark,
}

/// The desktop's light-or-dark setting, as a browser reads it for
/// `prefers-color-scheme`. `None` where there is no desktop to ask, or it
/// expresses no preference. Under WSL the desktop is Windows'.
///
/// Asking may start a process (`defaults`, `reg.exe`, `gdbus`), tens of
/// milliseconds: not for a path that is budgeted per command.
pub fn color_scheme() -> Option<ColorScheme> {
    imp::color_scheme()
}

/// Every change to the desktop's light-or-dark setting, starting with the
/// setting as it is now. Blocks between changes, so it belongs on a thread
/// of its own; ends where there is no desktop to watch.
///
/// Each platform is watched the cheapest way it allows. Windows signals a
/// change to the registry key and the freedesktop portal emits one, so
/// neither is asked again until something changed. macOS and WSL offer
/// nothing this process can wait on — one needs a Cocoa run loop, the other
/// a Windows process of its own — so they are asked every few seconds.
pub fn color_scheme_changes() -> ColorSchemeChanges {
    ColorSchemeChanges {
        settings: imp::settings(),
        last: None,
    }
}

/// See [`color_scheme_changes`].
pub struct ColorSchemeChanges {
    settings: imp::Settings,
    last: Option<ColorScheme>,
}

impl Iterator for ColorSchemeChanges {
    type Item = ColorScheme;

    fn next(&mut self) -> Option<ColorScheme> {
        distinct(&mut self.settings, &mut self.last)
    }
}

/// The next setting unlike the last one handed out. A watch wakes on any
/// write to where the setting lives and a poll on a clock; neither is a
/// change by itself.
fn distinct(
    settings: &mut impl Iterator<Item = ColorScheme>,
    last: &mut Option<ColorScheme>,
) -> Option<ColorScheme> {
    let next = settings.find(|setting| Some(*setting) != *last)?;
    *last = Some(next);
    Some(next)
}

/// Asking a desktop that cannot say when it changed, on a clock.
#[cfg(unix)]
mod polling {
    use std::time::Duration;

    use super::ColorScheme;

    /// About as soon as a person who flipped the setting looks back, and
    /// rarely enough that a process every few seconds costs nothing.
    const EVERY: Duration = Duration::from_secs(5);

    pub(super) struct Polling {
        asked_yet: bool,
    }

    impl Polling {
        pub(super) fn now() -> Self {
            Self { asked_yet: false }
        }
    }

    impl Iterator for Polling {
        type Item = ColorScheme;

        fn next(&mut self) -> Option<ColorScheme> {
            loop {
                if self.asked_yet {
                    std::thread::sleep(EVERY);
                }
                self.asked_yet = true;
                if let Some(setting) = super::color_scheme() {
                    return Some(setting);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(browser: impl Into<OsString>, openers: Vec<Opener>) -> Desktop {
        Desktop {
            browser: browser.into(),
            remote: false,
            openers,
            patience: Duration::from_secs(60),
        }
    }

    #[test]
    fn only_a_web_address_is_handed_to_an_opener() {
        assert!(is_web_address("https://example.com"));
        assert!(is_web_address("HTTP://example.com"));
        let asked = desktop("", Vec::new());
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "vscode://open",
            "/usr/bin/xterm",
            "http:/",
            "",
        ] {
            assert!(!is_web_address(refused), "{refused}");
            assert_eq!(asked.open(refused), WebPage::NoBrowser, "{refused}");
        }
    }

    #[test]
    fn the_systems_opener_is_never_found_by_path() {
        let directories: Vec<PathBuf> = crate::tools::system_directories()
            .into_iter()
            .chain([crate::tools::windows_system_directory()])
            .collect();
        for opener in imp::openers() {
            let program = &opener.program;
            assert!(program.is_absolute(), "{program:?}");
            assert!(
                directories.iter().any(|dir| program.parent() == Some(dir)),
                "{program:?}"
            );
        }
    }

    #[test]
    fn a_session_is_remote_when_either_variable_says_so() {
        let with = |set: &'static str, value: &'static str| {
            is_remote(move |name| (name == set).then(|| value.into()))
        };
        assert!(with("SSH_CONNECTION", "10.0.0.1 1 10.0.0.2 22"));
        assert!(with("SSH_TTY", "/dev/pts/0"));
        assert!(!with("SSH_TTY", ""));
        assert!(!with("DISPLAY", ":0"));
    }

    /// Programs that note what each was given, one argument a line.
    #[cfg(unix)]
    mod recorded {
        use super::*;
        use uze_testkit::temp::TempDir;

        const PAGE: &str = "https://example.com/a?b=c&d='e'$F,g;h%20i";

        /// Written by a child, so that no descriptor of this process is open
        /// for writing on a program another test's spawn is starting.
        fn recorder(dir: &TempDir, name: &str, exits: u8) -> PathBuf {
            let program = dir.join(name);
            let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$0.said\"\nexit {exits}\n");
            let wrote = Command::new("/bin/sh")
                .args(["-c", r#"printf '%s' "$2" > "$1" && chmod 755 "$1""#, "sh"])
                .arg(&program)
                .arg(script)
                .status()
                .unwrap();
            assert!(wrote.success());
            program
        }

        fn said(program: &Path) -> Vec<String> {
            let mut at = program.as_os_str().to_owned();
            at.push(".said");
            std::fs::read_to_string(at)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        }

        #[test]
        fn an_opener_is_given_the_address_as_one_argument() {
            let dir = TempDir::new("desktop-arguments");
            for (name, entry, given) in [
                ("alone", "{}", vec![PAGE.to_owned()]),
                ("my browser", "{}", vec![PAGE.to_owned()]),
                (
                    "flagged",
                    "{} --new-tab",
                    vec!["--new-tab".to_owned(), PAGE.to_owned()],
                ),
                (
                    "placed",
                    "{} --url=%s --last",
                    vec![format!("--url={PAGE}"), "--last".to_owned()],
                ),
            ] {
                let program = recorder(&dir, name, 0);
                let browser = entry.replace("{}", &program.to_string_lossy());
                let opened = desktop(browser, Vec::new()).open(PAGE);
                assert_eq!(opened, WebPage::Opened(name.to_owned()));
                assert_eq!(said(&program), given, "{name}");
            }
        }

        #[test]
        fn the_persons_browser_goes_first_and_each_entry_in_turn() {
            let dir = TempDir::new("desktop-browser");
            let [declining, chosen, system] = [("declining", 3), ("chosen", 0), ("system", 0)]
                .map(|(name, exits)| recorder(&dir, name, exits));
            let listed = std::env::join_paths([&declining, &chosen]).unwrap();
            let opened = desktop(listed, vec![Opener::launcher(system.clone())]).open(PAGE);
            assert_eq!(opened, WebPage::Opened("chosen".to_owned()));
            assert_eq!(said(&declining), [PAGE]);
            assert_eq!(said(&system), Vec::<String>::new());
        }

        #[test]
        fn each_opener_declines_by_its_own_rule() {
            let dir = TempDir::new("desktop-declines");
            let [first, next] =
                [("first", 1), ("next", 0)].map(|(name, exits)| recorder(&dir, name, exits));
            let opened = |program: PathBuf, declines| {
                let first = Opener {
                    declines,
                    ..Opener::launcher(program)
                };
                desktop("", vec![first, Opener::launcher(next.clone())]).open(PAGE)
            };
            let by = |name: &str| WebPage::Opened(name.to_owned());
            assert_eq!(opened(first.clone(), Declines::ByNotStarting), by("first"));
            assert_eq!(said(&next), Vec::<String>::new());
            assert_eq!(opened(first.clone(), Declines::ByItsExitCode), by("next"));
            let absent = dir.join("absent");
            assert_eq!(opened(absent, Declines::ByNotStarting), by("next"));
            let alone = desktop("", vec![Opener::launcher(first)]);
            assert_eq!(alone.open(PAGE), WebPage::NoBrowser);
        }

        #[test]
        fn a_remote_session_starts_no_opener() {
            let dir = TempDir::new("desktop-remote");
            let program = recorder(&dir, "browser", 0);
            let remote = Desktop {
                remote: true,
                ..desktop(&program, vec![Opener::launcher(program.clone())])
            };
            assert_eq!(remote.open(PAGE), WebPage::Remote);
            assert_eq!(said(&program), Vec::<String>::new());
        }
    }

    #[test]
    fn only_a_change_is_handed_out() {
        use ColorScheme::{Dark, Light};
        let mut seen = [Dark, Dark, Light, Light, Light, Dark].into_iter();
        let mut last = None;
        let changes: Vec<ColorScheme> =
            std::iter::from_fn(|| distinct(&mut seen, &mut last)).collect();
        assert_eq!(changes, [Dark, Light, Dark]);
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::ColorScheme;

    /// `open` is the one opener there.
    pub(super) fn openers() -> Vec<super::Opener> {
        vec![super::Opener::launcher(crate::tools::system_program(
            "open",
        ))]
    }

    pub(super) type Settings = super::polling::Polling;

    pub(super) fn settings() -> Settings {
        Settings::now()
    }

    /// `AppleInterfaceStyle` is `Dark` while the desktop is dark, the
    /// automatic setting included, and absent while it is light.
    pub(super) fn color_scheme() -> Option<ColorScheme> {
        let output = crate::tools::system("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        Some(interface_style(
            output.status.success(),
            &String::from_utf8_lossy(&output.stdout),
        ))
    }

    fn interface_style(set: bool, value: &str) -> ColorScheme {
        if set && value.trim().eq_ignore_ascii_case("dark") {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_a_dark_interface_style_is_dark() {
            assert_eq!(interface_style(true, "Dark\n"), ColorScheme::Dark);
            assert_eq!(interface_style(false, ""), ColorScheme::Light);
            assert_eq!(interface_style(true, "Light\n"), ColorScheme::Light);
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use std::process::{Command, Stdio};

    use super::{ColorScheme, Opener, polling::Polling};

    pub(super) fn openers() -> Vec<Opener> {
        openers_of(under_wsl())
    }

    /// What the desktop answers with, then Debian's fallback. Under WSL the
    /// person's browser is Windows', so its own opener goes first: there
    /// `xdg-open` is some other package's dependency, and takes up to two
    /// seconds to say it opened nothing.
    ///
    /// `wslview` is absent on purpose: its project (`wslutilities/wslu`) was
    /// archived in March 2025, and it only wraps what is asked directly here.
    fn openers_of(wsl: bool) -> Vec<Opener> {
        let windows = wsl.then(Opener::of_windows);
        let here = ["xdg-open", "sensible-browser"]
            .map(|name| Opener::launcher(crate::tools::system_program(name)));
        windows.into_iter().chain(here).collect()
    }

    const PERSONALIZE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    /// Under WSL the person's desktop is Windows', read through its own
    /// `reg.exe`; elsewhere the freedesktop portal, which every desktop
    /// environment answers for its own setting, then GNOME's key for one
    /// running without the portal. With no display there is no desktop.
    pub(super) fn color_scheme() -> Option<ColorScheme> {
        if under_wsl() {
            return windows_setting();
        }
        if !has_display() {
            return None;
        }
        portal_setting().or_else(gnome_setting)
    }

    fn under_wsl() -> bool {
        std::env::var_os("WSL_DISTRO_NAME").is_some()
    }

    fn has_display() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()
    }

    pub(super) enum Settings {
        Nothing,
        Polling(Polling),
        Portal { monitor: Monitor, asked_yet: bool },
    }

    /// The portal's signal where a desktop runs one; WSL's Windows and a
    /// desktop with no `gdbus` on a clock; nothing without a display.
    pub(super) fn settings() -> Settings {
        if under_wsl() {
            return Settings::Polling(Polling::now());
        }
        if !has_display() {
            return Settings::Nothing;
        }
        match Monitor::start() {
            Some(monitor) => Settings::Portal {
                monitor,
                asked_yet: false,
            },
            None => Settings::Polling(Polling::now()),
        }
    }

    impl Iterator for Settings {
        type Item = ColorScheme;

        fn next(&mut self) -> Option<ColorScheme> {
            match self {
                Self::Nothing => None,
                Self::Polling(polling) => polling.next(),
                Self::Portal { monitor, asked_yet } => {
                    // The monitor is started before the first read, so a
                    // change between the two is heard rather than missed.
                    if !*asked_yet {
                        *asked_yet = true;
                        if let Some(setting) = color_scheme() {
                            return Some(setting);
                        }
                    }
                    if let Some(setting) = monitor.next_change() {
                        return Some(setting);
                    }
                    // The monitor went away: the desktop is still there to
                    // be asked, on a clock.
                    *self = Self::Polling(Polling::now());
                    self.next()
                }
            }
        }
    }

    /// `gdbus monitor` on the portal: one process waiting on the session
    /// bus, rather than one started every few seconds.
    pub(super) struct Monitor {
        child: std::process::Child,
        lines: std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
    }

    impl Monitor {
        fn start() -> Option<Self> {
            use std::io::BufRead as _;
            let mut command = crate::tools::system("gdbus");
            command
                .args([
                    "monitor",
                    "--session",
                    "--dest",
                    "org.freedesktop.portal.Desktop",
                    "--object-path",
                    "/org/freedesktop/portal/desktop",
                ])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .stdout(Stdio::piped());
            // Safety: `prctl` is async-signal-safe, which is all a
            // `pre_exec` hook may call between fork and exec. The monitor
            // ends with the thread that started it, which is the watching
            // thread, which lives as long as the process: it never outlives
            // UZE waiting on a bus nobody reads. Linux's own call: elsewhere
            // the monitor ends when its pipe does.
            #[cfg(any(target_os = "linux", target_os = "android"))]
            {
                use std::os::unix::process::CommandExt as _;
                unsafe {
                    command.pre_exec(|| {
                        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                        Ok(())
                    });
                }
            }
            let mut child = command.spawn().ok()?;
            let stdout = child.stdout.take()?;
            Some(Self {
                child,
                lines: std::io::BufReader::new(stdout).lines(),
            })
        }

        fn next_change(&mut self) -> Option<ColorScheme> {
            self.lines
                .by_ref()
                .map_while(Result::ok)
                .find_map(|line| setting_changed(&line))
        }
    }

    impl Drop for Monitor {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// `/org/freedesktop/portal/desktop: org.freedesktop.portal.Settings.SettingChanged
    /// ('org.freedesktop.appearance', 'color-scheme', <uint32 1>)`.
    fn setting_changed(line: &str) -> Option<ColorScheme> {
        (line.contains(".SettingChanged ")
            && line.contains("'org.freedesktop.appearance', 'color-scheme'"))
        .then(|| portal_color_scheme(line))
        .flatten()
    }

    fn windows_setting() -> Option<ColorScheme> {
        // Interop puts Windows' directories on `PATH`, unless it was told
        // not to; the drive is where WSL mounts it by default.
        ["reg.exe", "/mnt/c/Windows/System32/reg.exe"]
            .into_iter()
            .find_map(|program| {
                let output = quiet(crate::tools::system(program).args([
                    "query",
                    PERSONALIZE,
                    "/v",
                    "AppsUseLightTheme",
                ]))?;
                apps_use_light_theme(&output)
            })
    }

    fn portal_setting() -> Option<ColorScheme> {
        let output = quiet(crate::tools::system("gdbus").args([
            "call",
            "--session",
            "--timeout",
            "1",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "color-scheme",
        ]))?;
        portal_color_scheme(&output)
    }

    fn gnome_setting() -> Option<ColorScheme> {
        let output = quiet(crate::tools::system("gsettings").args([
            "get",
            "org.gnome.desktop.interface",
            "color-scheme",
        ]))?;
        gnome_color_scheme(&output)
    }

    /// What a command printed, when it ran and succeeded.
    fn quiet(command: &mut Command) -> Option<String> {
        let output = command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// `AppsUseLightTheme    REG_DWORD    0x1`.
    fn apps_use_light_theme(output: &str) -> Option<ColorScheme> {
        let line = output
            .lines()
            .find(|line| line.contains("AppsUseLightTheme"))?;
        match line.split_whitespace().last()? {
            "0x0" => Some(ColorScheme::Dark),
            "0x1" => Some(ColorScheme::Light),
            _ => None,
        }
    }

    /// `(<<uint32 1>>,)`: 1 prefers dark, 2 prefers light, 0 says nothing.
    fn portal_color_scheme(output: &str) -> Option<ColorScheme> {
        let value = output.split("uint32").nth(1)?;
        let digits: String = value
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        match digits.as_str() {
            "1" => Some(ColorScheme::Dark),
            "2" => Some(ColorScheme::Light),
            _ => None,
        }
    }

    /// `'prefer-dark'`, `'prefer-light'` or `'default'`, which says nothing.
    fn gnome_color_scheme(output: &str) -> Option<ColorScheme> {
        match output.trim().trim_matches('\'') {
            "prefer-dark" => Some(ColorScheme::Dark),
            "prefer-light" => Some(ColorScheme::Light),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn wsl_asks_the_windows_side_first() {
            let names =
                |wsl: bool| -> Vec<String> { openers_of(wsl).iter().map(Opener::name).collect() };
            assert_eq!(
                names(true),
                ["rundll32.exe", "xdg-open", "sensible-browser"]
            );
            assert_eq!(names(false), ["xdg-open", "sensible-browser"]);
        }

        #[test]
        fn windows_opener_is_given_the_address_as_it_is() {
            const PAGE: &str = "https://example.com/a,b?c=d&e=f";
            let command = openers_of(true)[0].command(PAGE);
            let program = "/mnt/c/Windows/System32/rundll32.exe";
            assert_eq!(command.get_program(), program);
            let given: Vec<_> = command.get_args().collect();
            assert_eq!(given, ["url.dll,FileProtocolHandler", PAGE]);
        }

        #[test]
        fn windows_says_light_or_dark_in_one_dword() {
            let printed = |value: &str| {
                format!(
                    "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\r\n    \
                     AppsUseLightTheme    REG_DWORD    {value}\r\n\r\n"
                )
            };
            assert_eq!(
                apps_use_light_theme(&printed("0x0")),
                Some(ColorScheme::Dark)
            );
            assert_eq!(
                apps_use_light_theme(&printed("0x1")),
                Some(ColorScheme::Light)
            );
            assert_eq!(apps_use_light_theme(&printed("0x2")), None);
            assert_eq!(apps_use_light_theme(""), None);
        }

        #[test]
        fn the_portal_answers_in_either_wrapping() {
            assert_eq!(
                portal_color_scheme("(<<uint32 1>>,)\n"),
                Some(ColorScheme::Dark)
            );
            assert_eq!(
                portal_color_scheme("(<uint32 2>,)\n"),
                Some(ColorScheme::Light)
            );
            assert_eq!(portal_color_scheme("(<<uint32 0>>,)\n"), None);
            assert_eq!(portal_color_scheme("()"), None);
        }

        #[test]
        fn only_the_portals_color_scheme_signal_is_a_change() {
            let signal = |namespace: &str, key: &str, value: &str| {
                format!(
                    "/org/freedesktop/portal/desktop: org.freedesktop.portal.Settings.SettingChanged \
                     ('{namespace}', '{key}', <uint32 {value}>)"
                )
            };
            assert_eq!(
                setting_changed(&signal("org.freedesktop.appearance", "color-scheme", "2")),
                Some(ColorScheme::Light)
            );
            assert_eq!(
                setting_changed(&signal("org.freedesktop.appearance", "color-scheme", "1")),
                Some(ColorScheme::Dark)
            );
            assert_eq!(
                setting_changed(&signal("org.freedesktop.appearance", "accent-color", "1")),
                None
            );
            assert_eq!(
                setting_changed(&signal("org.gnome.desktop.interface", "color-scheme", "1")),
                None
            );
            assert_eq!(
                setting_changed("The name :1.42 is now owned by :1.42"),
                None
            );
        }

        #[test]
        fn gnome_default_is_no_preference() {
            assert_eq!(
                gnome_color_scheme("'prefer-dark'\n"),
                Some(ColorScheme::Dark)
            );
            assert_eq!(
                gnome_color_scheme("'prefer-light'\n"),
                Some(ColorScheme::Light)
            );
            assert_eq!(gnome_color_scheme("'default'\n"), None);
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;

    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RegCloseKey,
        RegNotifyChangeKeyValue, RegOpenKeyExW,
    };

    use super::ColorScheme;
    use crate::win::{registry_dword, wide};

    pub(super) fn openers() -> Vec<super::Opener> {
        vec![super::Opener::of_windows()]
    }

    const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    /// The setting Settings → Personalization → Colors writes for apps.
    pub(super) fn color_scheme() -> Option<ColorScheme> {
        match registry_dword(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme")? {
            0 => Some(ColorScheme::Dark),
            1 => Some(ColorScheme::Light),
            _ => None,
        }
    }

    /// The key that setting lives in, opened to be told when it is written.
    pub(super) struct Settings {
        key: Option<HKEY>,
        asked_yet: bool,
    }

    // SAFETY: a registry key handle is usable from any thread.
    unsafe impl Send for Settings {}

    pub(super) fn settings() -> Settings {
        let path = wide(OsStr::new(PERSONALIZE));
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: `path` is NUL-terminated; `key` is written on success.
        let opened =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_NOTIFY, &mut key) };
        Settings {
            key: (opened == 0).then_some(key),
            asked_yet: false,
        }
    }

    impl Iterator for Settings {
        type Item = ColorScheme;

        fn next(&mut self) -> Option<ColorScheme> {
            let key = self.key?;
            loop {
                if self.asked_yet {
                    // Blocks until a value under the key is written; the
                    // watch is one-shot, so it is asked for again each time.
                    // SAFETY: `key` is open for the life of `self`.
                    let status = unsafe {
                        RegNotifyChangeKeyValue(
                            key,
                            0,
                            REG_NOTIFY_CHANGE_LAST_SET,
                            std::ptr::null_mut(),
                            0,
                        )
                    };
                    if status != 0 {
                        return None;
                    }
                }
                self.asked_yet = true;
                if let Some(setting) = color_scheme() {
                    return Some(setting);
                }
            }
        }
    }

    impl Drop for Settings {
        fn drop(&mut self) {
            if let Some(key) = self.key {
                // SAFETY: opened by `settings`, closed once.
                unsafe { RegCloseKey(key) };
            }
        }
    }
}
