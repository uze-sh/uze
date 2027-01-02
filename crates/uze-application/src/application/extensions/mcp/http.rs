//! One HTTP request to a remote MCP server or to where its sign-in is
//! renewed, as one run of the system's `curl` (`extension-mcp-remote` D2,
//! D19).
//!
//! The URL is the only argument a caller chose; every header and the body
//! go in `curl`'s configuration on standard input. The status and the
//! headers are read from a file in the run's directory, which holds them
//! before the first byte of the body arrives. No redirect is followed.

use std::path::PathBuf;
use std::time::Duration;

use uze_core::UzeHome;
use uze_core::machine::extension_program::{ProgramOutcome, Watch};

use crate::application::extensions::fetch::quoted;
use crate::application::extensions::program::{CURL_BODY, CURL_HEADERS, CurlRun, curl_watched};

/// The longest body written in `curl`'s configuration: 7.81 refuses one
/// whose line passes 100 KiB.
const INLINE_MAX: usize = 90 << 10;

/// What `curl` is run with.
#[derive(Clone, Debug)]
pub(in crate::application::extensions) struct Http {
    pub home: UzeHome,
    /// The `curl` executed: the system's own, by path.
    pub curl: PathBuf,
    /// The confinement helper, when the runner confines.
    pub helper: Option<PathBuf>,
}

pub(super) struct Request<'a> {
    pub method: &'static str,
    pub url: &'a str,
    /// Each value checked by whoever took it in: a token or an identifier
    /// of somebody else's making.
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<&'a str>,
    pub within: Duration,
    /// The most of the answer read.
    pub most: usize,
}

pub(super) struct Response {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// The first header named `name`, in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn succeeded(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Why there is no whole answer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Failure {
    TimedOut,
    /// Nobody wants the answer any more.
    Stopped,
    TooLarge,
    /// The server began to answer and ended before the whole of it.
    Cut,
    Unreachable(String),
}

impl Http {
    /// Makes `request`. `enough` is handed the body as it arrives and ends
    /// the run once it says so; `stopped` ends it whenever it does.
    pub(super) fn send(
        &self,
        request: &Request<'_>,
        enough: &mut dyn FnMut(&[u8]) -> bool,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Response, Failure> {
        if request.within.is_zero() {
            return Err(Failure::TimedOut);
        }
        let (config, body) = config(request);
        let run = CurlRun {
            home: &self.home,
            curl: &self.curl,
            args: arguments(request),
            config: config.into_bytes(),
            body,
            time_limit: request.within,
            helper: self.helper.as_deref(),
        };
        let watch = Watch {
            stdout_max: request.most,
            enough,
            cancelled: stopped,
        };
        let (ended, head) = curl_watched(&run, watch);
        let head = head_of(&head);
        let status = head.as_ref().map(|(status, _)| *status);
        let answered = |body| {
            let (status, headers) =
                head.ok_or_else(|| Failure::Unreachable("it answered no status".to_owned()))?;
            Ok(Response {
                status,
                headers,
                body,
            })
        };
        match ended {
            ProgramOutcome::Answered { stdout } => answered(stdout),
            _ if stopped() => Err(Failure::Stopped),
            ProgramOutcome::TimedOut { .. } => Err(Failure::TimedOut),
            ProgramOutcome::Flooded { .. } => Err(Failure::TooLarge),
            ProgramOutcome::Refused { reason } | ProgramOutcome::Failed { reason } => {
                match status {
                    Some(200..=299) => Err(Failure::Cut),
                    // What the server refused with says enough without its
                    // body.
                    Some(_) => answered(Vec::new()),
                    None => Err(Failure::Unreachable(reason)),
                }
            }
            ProgramOutcome::Unenforced { reason } => Err(Failure::Unreachable(format!(
                "the request's confinement did not apply ({reason}); nothing was sent"
            ))),
            ProgramOutcome::NotStarted { reason } => Err(Failure::Unreachable(format!(
                "curl did not start: {reason}"
            ))),
        }
    }
}

/// The arguments after the fixed ones, each one `curl` 7.81 knows. Its own
/// time limit is past the run's, which is the one that says a call timed
/// out.
fn arguments(request: &Request<'_>) -> Vec<String> {
    let limit = (request.within.as_secs() + 2).to_string();
    [
        "--silent",
        "--show-error",
        "--globoff",
        "--no-buffer",
        "--max-redirs",
        "0",
        "--max-time",
        &limit,
        "--suppress-connect-headers",
        "--dump-header",
        CURL_HEADERS,
        "--config",
        "-",
        "--url",
        request.url,
    ]
    .iter()
    .map(|arg| (*arg).to_owned())
    .collect()
}

/// `curl`'s configuration for `request`, and the body to leave in a file
/// where the configuration cannot hold it.
fn config<'a>(request: &Request<'a>) -> (String, Option<&'a [u8]>) {
    let mut lines = vec![format!("request = {}", quoted(request.method))];
    for (name, value) in &request.headers {
        lines.push(format!("header = {}", quoted(&format!("{name}: {value}"))));
    }
    // A body over 1 MiB would wait for a `100 Continue` few servers send.
    lines.push("header = \"Expect:\"".to_owned());
    let mut in_file = None;
    if let Some(body) = request.body {
        let inline = quoted(body);
        if inline.len() <= INLINE_MAX {
            lines.push(format!("data-raw = {inline}"));
        } else {
            lines.push(format!("data-binary = \"@{CURL_BODY}\""));
            in_file = Some(body.as_bytes());
        }
    }
    lines.push(String::new());
    (lines.join("\n"), in_file)
}

/// The status and the headers of the last response in `written`, past any
/// `100 Continue` before it.
fn head_of(written: &[u8]) -> Option<(u16, Vec<(String, String)>)> {
    let text = String::from_utf8_lossy(written);
    let mut head = None;
    for line in text.lines() {
        if line.starts_with("HTTP/") {
            let status = line.split_whitespace().nth(1)?.parse::<u16>().ok()?;
            head = Some((status, Vec::new()));
        } else if let Some((_, headers)) = &mut head
            && let Some((name, value)) = line.split_once(':')
        {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    head.filter(|(status, _)| *status >= 200)
}

/// The data of each event of a `text/event-stream`, as its bytes arrive.
#[derive(Default)]
pub(super) struct Events {
    line: Vec<u8>,
    data: Option<String>,
    /// Whether the last byte ended a line as the first half of `\r\n`.
    halfway: bool,
}

impl Events {
    /// Takes `bytes` and gives the events they complete.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut events = Vec::new();
        for &byte in bytes {
            let second_half = std::mem::take(&mut self.halfway) && byte == b'\n';
            match byte {
                b'\n' if second_half => {}
                b'\n' | b'\r' => {
                    self.halfway = byte == b'\r';
                    events.extend(self.end_line());
                }
                _ => self.line.push(byte),
            }
        }
        events
    }

    fn end_line(&mut self) -> Option<String> {
        let line = std::mem::take(&mut self.line);
        if line.is_empty() {
            return self.data.take();
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.strip_prefix('\u{feff}').unwrap_or(&line);
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        if field == "data" {
            let value = value.strip_prefix(' ').unwrap_or(value);
            match &mut self.data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(value);
                }
                None => self.data = Some(value.to_owned()),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_events_data_is_read_however_its_bytes_arrive() {
        let stream = b"\xef\xbb\xbf: hi\r\n\r\ndata: {\"a\":\r\ndata: 1}\r\n\r\n\
            event: message\nid: 7\ndata:two\n\nretry: 5\n\ndata: three\r\rdata: unended";
        let expected = ["{\"a\":\n1}", "two", "three"];
        for size in [1, 2, 3, 7, stream.len()] {
            let mut events = Events::default();
            let read: Vec<String> = stream
                .chunks(size)
                .flat_map(|bytes| events.feed(bytes))
                .collect();
            assert_eq!(read, expected, "{size} bytes at a time");
        }
    }

    #[test]
    fn the_last_response_is_the_one_read() {
        let (status, headers) = head_of(
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/2 200 \r\nContent-Type: a/b; c=\"d:e\"\r\n\r\n",
        )
        .unwrap();
        assert_eq!(status, 200);
        assert_eq!(
            headers,
            [("Content-Type".to_owned(), "a/b; c=\"d:e\"".to_owned())]
        );
        assert!(head_of(b"HTTP/1.1 100 Continue\r\n\r\n").is_none());
        assert!(head_of(b"").is_none());
    }

    /// Everything but the URL is on standard input, and a body longer than
    /// a line of it holds is left in a file.
    #[test]
    fn a_request_is_written_where_no_argument_shows_it() {
        let mut request = Request {
            method: "POST",
            url: "https://tracker.example/mcp",
            headers: vec![("Authorization", "Bearer abc".to_owned())],
            body: Some("{\"a\":\"\\n\"}"),
            within: Duration::from_millis(1_500),
            most: 1,
        };
        let args = arguments(&request);
        assert_eq!(args.last().unwrap(), "https://tracker.example/mcp");
        assert!(!args.iter().any(|arg| arg.contains("abc")), "{args:?}");
        assert_eq!(
            args[args.iter().position(|a| a == "--max-time").unwrap() + 1],
            "3"
        );
        let (written, in_file) = config(&request);
        assert_eq!(
            written,
            "request = \"POST\"\nheader = \"Authorization: Bearer abc\"\n\
             header = \"Expect:\"\ndata-raw = \"{\\\"a\\\":\\\"\\\\n\\\"}\"\n"
        );
        assert_eq!(in_file, None);

        let long = "\"".repeat(INLINE_MAX / 2);
        request.body = Some(&long);
        let (written, in_file) = config(&request);
        assert!(written.ends_with("data-binary = \"@request-body\"\n"));
        assert_eq!(in_file, Some(long.as_bytes()));
    }
}
