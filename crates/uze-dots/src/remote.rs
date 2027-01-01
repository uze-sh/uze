//! The Git remote a project or a marketplace is declared by.

use uze_core::{
    acquisition::{forge, git::redact},
    authored::control_character,
};

use crate::{DotsError, Name, shown};

/// A repository anybody on the team can reach, as somebody wrote it: HTTPS
/// or SSH, with no credential in it. Plain HTTP reaches this machine alone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Remote(String);

impl Remote {
    /// The refusal never repeats an address that holds a credential.
    pub fn parse(written: &str) -> Result<Self, DotsError> {
        let refused = |why: &str| Err(DotsError::InvalidRemote(why.to_owned()));
        if written.chars().any(char::is_whitespace) || control_character(written, true).is_some() {
            return refused("it holds a space or a control character");
        }
        let Some(Parts {
            scheme,
            user,
            host,
            path,
        }) = Parts::of(written)
        else {
            return not_an_address(written);
        };
        // Over SSH the user is a name, and the secret is a key on disk.
        if user.contains(':') || (scheme != "ssh" && !user.is_empty()) {
            return refused(
                "it holds a credential, which everybody who reads this file would have; write it \
                 without one, and Git asks each machine for its own",
            );
        }
        match scheme {
            "https" | "ssh" => {}
            "http" if forge::is_loopback(written) => {}
            "http" => return refused("plain HTTP is not used; write `https://`"),
            _ => return not_an_address(written),
        }
        if path.contains(['?', '#']) {
            return refused("a repository's address has no `?` or `#`; remove what follows it");
        }
        let repository = path.trim_matches('/');
        if host.is_empty() || repository.is_empty() || repository == ".git" {
            return refused("it names no repository");
        }
        // What Git or `ssh` would read as an option, or as another transport.
        if user.starts_with('-') || host.starts_with('-') || path.starts_with(['-', ':']) {
            return not_an_address(written);
        }
        Ok(Self(written.to_owned()))
    }

    /// The address a clone's own configuration holds. One with a credential
    /// is read without it: there it is the person's, and it goes no further.
    pub(crate) fn of_clone(configured: &str) -> Result<Self, DotsError> {
        for scheme in ["https://", "http://"] {
            if let Some(rest) = configured.strip_prefix(scheme) {
                let (authority, _) = rest.split_once('/').unwrap_or((rest, ""));
                if let Some((credential, _)) = authority.rsplit_once('@') {
                    return Self::parse(&format!("{scheme}{}", &rest[credential.len() + 1..]));
                }
            }
        }
        Self::parse(configured)
    }

    /// As it was written, which is how Git is handed it.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The repository's own name, which `git clone` would give the directory.
    pub fn name(&self) -> Result<Name, DotsError> {
        let path = self.0.trim_end_matches('/');
        let last = path.rsplit(['/', ':']).next().unwrap_or(path);
        last.strip_suffix(".git").unwrap_or(last).parse()
    }

    /// Whether both name one repository, however each is spelled.
    pub fn same_repository(&self, other: &Self) -> bool {
        forge::canonical(&self.0) == forge::canonical(&other.0)
    }
}

struct Parts<'a> {
    scheme: &'a str,
    user: &'a str,
    host: &'a str,
    path: &'a str,
}

impl<'a> Parts<'a> {
    fn of(written: &'a str) -> Option<Self> {
        if let Some((scheme, rest)) = written.split_once("://") {
            let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
            let (user, host) = authority.rsplit_once('@').unwrap_or(("", authority));
            return Some(Self {
                scheme,
                user,
                host,
                path,
            });
        }
        // `user@host:path`, Git's short spelling of SSH.
        let (before, path) = written.split_once(':')?;
        let (user, host) = before.split_once('@')?;
        (!user.is_empty() && !before.contains('/')).then_some(Self {
            scheme: "ssh",
            user,
            host,
            path,
        })
    }
}

fn not_an_address(written: &str) -> Result<Remote, DotsError> {
    Err(DotsError::InvalidRemote(format!(
        "`{}` is no place the whole team can reach; write `https://host/team/repository` or \
         `git@host:team/repository`",
        shown(&redact(written))
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_names_what_it_is_cloned_as() {
        for (address, name) in [
            ("git@h:team/back.git", "back"),
            ("git@h:back", "back"),
            ("https://h.example/team/next.js.git/", "next.js"),
            ("ssh://git@h.example:22/team/back", "back"),
        ] {
            let named = Remote::parse(address).unwrap().name().unwrap();
            assert_eq!(named.as_str(), name, "{address}");
        }
    }

    #[test]
    fn a_remote_is_an_address_others_reach() {
        for accepted in [
            "https://git.example.com/team/back",
            "git@git.example.com:team/back.git",
            "ssh://git@git.example.com/team/back.git",
            "ssh://deploy@git.example.com:2222/team/back.git",
            "http://127.0.0.1:8080/team/back.git",
        ] {
            assert_eq!(Remote::parse(accepted).unwrap().as_str(), accepted);
        }
        for refused in [
            "",
            "back",
            "/srv/back",
            "../back",
            "~/back",
            "C:/src/back",
            "a/b@c:d",
            "file:///srv/back",
            "ext::sh -c id",
            "ext::id",
            "git://git.example.com/team/back",
            "HTTPS://git.example.com/team/back",
            "http://git.example.com/team/back",
            "--upload-pack=id",
            "-oProxyCommand=id@host:back",
            "git@-oProxyCommand=id:back",
            "ssh://-oProxyCommand=id/back",
            "git@host::id",
            "git@host:--upload-pack=id",
            "https://git.example.com",
            "https://git.example.com/.git",
            "https:///team/back",
            "https://git.example.com/team/back?tab=readme",
            "https://git.example.com/team/back#readme",
            "https://git.example.com/team/ba ck",
            "https://git.example.com/team/back\u{1b}[2J",
        ] {
            assert!(Remote::parse(refused).is_err(), "{refused:?} was accepted");
        }
    }

    #[test]
    fn a_credential_is_refused_and_never_repeated() {
        for holding in [
            "https://me:s3cret@git.example.com/team/back",
            "https://s3cret@git.example.com/team/back",
            "ssh://git:s3cret@git.example.com/team/back",
            "HTTPS://s3cret@git.example.com/team/back",
        ] {
            let reason = Remote::parse(holding).unwrap_err().to_string();
            assert!(reason.contains("credential"), "{reason}");
            assert!(!reason.contains("s3cret"), "{reason}");
        }
    }

    #[test]
    fn spellings_of_one_repository_are_one() {
        let remote = |written| Remote::parse(written).unwrap();
        let ssh = remote("git@git.example.com:team/back.git");
        assert!(ssh.same_repository(&remote("https://GIT.example.com/team/back")));
        assert!(!ssh.same_repository(&remote("https://git.example.com/team/front")));
    }
}
