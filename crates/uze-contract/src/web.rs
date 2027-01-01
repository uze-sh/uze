//! The address of a page an extension may ask the person's browser to show.
//!
//! An address is judged once every `{field}` in it is filled, and is never
//! repaired: one that is not what it should be is refused with the rule it
//! met. What passes is a [`WebAddress`], the only form in which the host
//! shows, copies or opens one. Its text is the parser's own serialisation,
//! so what was judged and what is used are the same bytes.

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use crate::binding::{TextPart, parse_text};
use crate::clean::{Clean, is_invisible};
use crate::manifest::is_host_name;

/// The longest an address may be, as written and as opened. A terminal
/// drops a hyperlink a little over this, and one limit is simpler to know
/// than two.
pub const ADDRESS_MAX: usize = 2048;

/// How every address begins. The author or the data writes it out; nothing
/// adds it.
pub const SCHEME: &str = "https://";

/// An `https` address of a host in the set it was judged against, in
/// printable ASCII throughout.
///
/// Made by [`WebAddress::read`] alone, and never deserialized: an answer or
/// a compiled view holds text, which is judged where it is used.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WebAddress {
    address: String,
    host: String,
}

/// The one rule an address met that it does not hold.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AddressRefused {
    TooLong,
    Space,
    Invisible,
    Backslash,
    NotHttps,
    Credentials,
    Port,
    /// What stands where the host should is not a site's full name.
    Host(String),
    Malformed,
    /// A site's full name, and not one the extension may open.
    NotAllowed(String),
}

impl std::fmt::Display for AddressRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLong => write!(f, "the address is over {ADDRESS_MAX} bytes"),
            Self::Space => f.write_str("the address holds a space"),
            Self::Invisible => f.write_str("the address holds an invisible character"),
            Self::Backslash => f.write_str("the address holds a `\\`"),
            Self::NotHttps => write!(f, "the address does not begin with `{SCHEME}`"),
            Self::Credentials => f.write_str("the address holds a user name or a password"),
            Self::Port => f.write_str("the address names a port"),
            Self::Host(host) => write!(f, "`{host}` is not a site's full name"),
            Self::Malformed => f.write_str("the address is not one a browser reads"),
            Self::NotAllowed(host) => write!(f, "this extension may not open `{host}`"),
        }
    }
}

impl WebAddress {
    /// `text` as an address of one of `hosts`, or the first rule it breaks.
    pub fn read(text: &str, hosts: &BTreeSet<String>) -> Result<Self, AddressRefused> {
        if text.len() > ADDRESS_MAX {
            return Err(AddressRefused::TooLong);
        }
        plain(text)?;
        let rest = text.strip_prefix(SCHEME).ok_or(AddressRefused::NotHttps)?;
        let (authority, _) = split_authority(rest);
        let host = host_in(authority)?;
        let parsed = url::Url::parse(text).map_err(|_| AddressRefused::Malformed)?;
        // The parser follows browsers, which repair a host; one it reads
        // another way than it is written is refused, whatever the repair.
        if !matches!(parsed.host(), Some(url::Host::Domain(read)) if read == host) {
            return Err(AddressRefused::Host(said(&host)));
        }
        let address = String::from(parsed);
        if address.len() > ADDRESS_MAX {
            return Err(AddressRefused::TooLong);
        }
        if !address.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(AddressRefused::Malformed);
        }
        if !hosts.contains(&host) {
            return Err(AddressRefused::NotAllowed(host));
        }
        Ok(Self { address, host })
    }

    pub fn as_str(&self) -> &str {
        &self.address
    }

    /// The site's name, a non-ASCII one in its `xn--` form.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Everything after the host: the path, the query and the fragment.
    pub fn path(&self) -> &str {
        self.address
            .strip_prefix(SCHEME)
            .and_then(|rest| rest.strip_prefix(&self.host))
            .unwrap_or_default()
    }
}

/// Whether `host` is a name in another script, spelled in ASCII.
pub fn is_in_another_script(host: &str) -> bool {
    host.split('.').any(|label| label.starts_with("xn--"))
}

/// The characters no address holds, looked for in the text as it came.
fn plain(text: &str) -> Result<(), AddressRefused> {
    let broken = text.chars().try_for_each(|ch| {
        ControlFlow::Break(match ch {
            ' ' => AddressRefused::Space,
            '\\' => AddressRefused::Backslash,
            ch if ch.is_whitespace() || ch.is_control() || is_invisible(ch) => {
                AddressRefused::Invisible
            }
            _ => return ControlFlow::Continue(()),
        })
    });
    match broken {
        ControlFlow::Break(why) => Err(why),
        ControlFlow::Continue(()) => Ok(()),
    }
}

/// What follows `https://`, cut where the host and its port end, and
/// whether anything ends them.
fn split_authority(rest: &str) -> (&str, bool) {
    match rest.find(['/', '?', '#']) {
        Some(end) => (&rest[..end], true),
        None => (rest, false),
    }
}

/// The site `authority` names, in lower case, without the one port it may
/// write out.
fn host_in(authority: &str) -> Result<String, AddressRefused> {
    if authority.contains('@') {
        return Err(AddressRefused::Credentials);
    }
    let named = authority.strip_suffix(":443").unwrap_or(authority);
    if named.contains(':') && !named.starts_with('[') {
        return Err(AddressRefused::Port);
    }
    let host = named.to_ascii_lowercase();
    if is_host_name(&host) {
        Ok(host)
    } else {
        Err(AddressRefused::Host(said(&host)))
    }
}

fn said(host: &str) -> String {
    Clean::label(host).into_string()
}

/// The two ways a template of an address may be written.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AddressTemplate {
    /// `https://` written out, then text and references. `host` is the site
    /// when it is written out too.
    Written { host: Option<String> },
    /// Exactly one reference, to a value that holds the whole address.
    HandedOver,
}

/// Why a template is neither.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TemplateRefused {
    /// It is not text with references in it.
    Unreadable(String),
    /// It begins with neither `https://` nor a lone reference.
    Shape,
    /// What is written out already breaks a rule of every address.
    Address(AddressRefused),
}

impl AddressTemplate {
    pub fn read(template: &str) -> Result<Self, TemplateRefused> {
        let parts = parse_text(template).map_err(TemplateRefused::Unreadable)?;
        Self::of(&parts)
    }

    pub fn of(parts: &[TextPart]) -> Result<Self, TemplateRefused> {
        let first = match parts {
            [TextPart::Literal(first), ..] => first,
            [_] => return Ok(Self::HandedOver),
            _ => return Err(TemplateRefused::Shape),
        };
        let rest = first.strip_prefix(SCHEME).ok_or(TemplateRefused::Shape)?;
        for part in parts {
            if let TextPart::Literal(text) = part {
                plain(text).map_err(TemplateRefused::Address)?;
            }
        }
        let (authority, ended) = split_authority(rest);
        if !ended && parts.len() > 1 {
            return Ok(Self::Written { host: None });
        }
        host_in(authority)
            .map(|host| Self::Written { host: Some(host) })
            .map_err(TemplateRefused::Address)
    }

    /// The site it opens, when its author wrote it out.
    pub fn host(&self) -> Option<&str> {
        match self {
            Self::Written { host } => host.as_deref(),
            Self::HandedOver => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosts(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn read(text: &str) -> Result<WebAddress, AddressRefused> {
        WebAddress::read(
            text,
            &hosts(&["x.io", "xn--mnchen-3ya.de", "docs.gitlab.com"]),
        )
    }

    #[test]
    fn each_rule_refuses_an_address_by_its_own_name() {
        use AddressRefused as Refused;
        let host = |name: &str| Refused::Host(name.to_owned());
        let fill = |bytes: usize| format!("https://x.io/{}", "a".repeat(bytes - 13));
        let cases = [
            (fill(ADDRESS_MAX + 1), Refused::TooLong),
            // Short as written, and over the limit once encoded.
            (
                format!("https://x.io/{}", "é".repeat(900)),
                Refused::TooLong,
            ),
            ("https://x.io/a b".into(), Refused::Space),
            (" https://x.io/".into(), Refused::Space),
            ("https://x.io/ ".into(), Refused::Space),
            ("https://x.io/a\tb".into(), Refused::Invisible),
            ("https://x.io/a\nb".into(), Refused::Invisible),
            ("https://x.io/a\u{a0}b".into(), Refused::Invisible),
            ("https://x.io/a\u{1b}b".into(), Refused::Invisible),
            ("https://x.io/a\u{202e}b".into(), Refused::Invisible),
            ("https://x.\u{200b}io/".into(), Refused::Invisible),
            ("https:\\\\x.io/".into(), Refused::Backslash),
            ("https://x.io\\a".into(), Refused::Backslash),
            (String::new(), Refused::NotHttps),
            ("http://x.io/".into(), Refused::NotHttps),
            ("HTTPS://x.io/".into(), Refused::NotHttps),
            ("https:x.io".into(), Refused::NotHttps),
            ("x.io/a".into(), Refused::NotHttps),
            ("file:///x".into(), Refused::NotHttps),
            ("https://me@x.io/".into(), Refused::Credentials),
            ("https://me:word@x.io/".into(), Refused::Credentials),
            ("https://@x.io/".into(), Refused::Credentials),
            ("https://x.io:8443/".into(), Refused::Port),
            ("https://x.io:/".into(), Refused::Port),
            ("https://x.io:0443/".into(), Refused::Port),
            ("https:///x.io".into(), host("")),
            ("https://x.io./".into(), host("x.io.")),
            ("https://x%2eio/".into(), host("x%2eio")),
            ("https://münchen.de/".into(), host("münchen.de")),
            ("https://ⅹ.io/".into(), host("ⅹ.io")),
            ("https://a_b.io/".into(), host("a_b.io")),
            ("https://intranet/".into(), host("intranet")),
            ("https://localhost/".into(), host("localhost")),
            ("https://app.localhost/".into(), host("app.localhost")),
            ("https://127.0.0.1/".into(), host("127.0.0.1")),
            ("https://0x7f.1/".into(), host("0x7f.1")),
            ("https://a.0x7f/".into(), host("a.0x7f")),
            ("https://2130706433/".into(), host("2130706433")),
            ("https://[::1]/".into(), host("[::1]")),
            ("https://[::1]:443/".into(), host("[::1]")),
            // Spelled as a name is, and one no name can be read from.
            ("https://xn--a.io/".into(), Refused::Malformed),
            ("https://y.io/".into(), Refused::NotAllowed("y.io".into())),
            (
                "https://gitlab.com/".into(),
                Refused::NotAllowed("gitlab.com".into()),
            ),
        ];
        for (text, why) in cases {
            assert_eq!(read(&text), Err(why), "{text:?}");
        }
        for (text, opened) in [
            ("https://x.io", "https://x.io/"),
            ("https://X.io/A", "https://x.io/A"),
            ("https://x.io:443/a", "https://x.io/a"),
            ("https://x.io?q=1#top", "https://x.io/?q=1#top"),
            ("https://x.io/é", "https://x.io/%C3%A9"),
            ("https://x.io/@me:1", "https://x.io/@me:1"),
            ("https://xn--mnchen-3ya.de/", "https://xn--mnchen-3ya.de/"),
        ] {
            assert_eq!(read(text).unwrap().as_str(), opened, "{text:?}");
        }
        assert_eq!(
            read(&fill(ADDRESS_MAX)).unwrap().as_str().len(),
            ADDRESS_MAX
        );
        let encoded = |tail: &str| format!("https://x.io/{}{tail}", "é".repeat(339));
        assert_eq!(read(&encoded("a")).unwrap().as_str().len(), ADDRESS_MAX);
        assert_eq!(read(&encoded("aa")), Err(AddressRefused::TooLong));
    }

    #[test]
    fn each_refusal_says_a_sentence_of_its_own() {
        use AddressRefused as Refused;
        let all = [
            Refused::TooLong,
            Refused::Space,
            Refused::Invisible,
            Refused::Backslash,
            Refused::NotHttps,
            Refused::Credentials,
            Refused::Port,
            Refused::Host("a".into()),
            Refused::Malformed,
            Refused::NotAllowed("a".into()),
        ];
        let said: BTreeSet<String> = all.iter().map(ToString::to_string).collect();
        assert_eq!(said.len(), all.len());
    }

    #[test]
    fn an_address_tells_its_host_from_its_path() {
        let address = read("https://docs.gitlab.com/a/b?c=1").unwrap();
        assert_eq!(address.host(), "docs.gitlab.com");
        assert_eq!(address.path(), "/a/b?c=1");
        assert!(is_in_another_script("www.xn--mnchen-3ya.de"));
        assert!(!is_in_another_script("docs.gitlab.com"));
    }

    /// A small generator of repeatable cases: the same seed, the same text.
    struct Cases(u64);

    impl Cases {
        fn next(&mut self, below: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % below as u64).unwrap()
        }

        fn text(&mut self, pieces: &[&str], most: usize) -> String {
            (0..self.next(most + 1))
                .map(|_| pieces[self.next(pieces.len())])
                .collect()
        }
    }

    #[test]
    fn an_address_is_printable_ascii_of_an_allowed_host() {
        const HOSTS: &[&str] = &[
            "x.io", "X.io", "y.io", ".", ":443", ":80", "@", "%2e", "ü", "xn--", "1", "0x1", "[",
            "]", "-",
        ];
        const REST: &[&str] = &[
            "/",
            "?",
            "#",
            "a",
            ";",
            "%",
            "%0a",
            "é",
            "日",
            "'",
            "\"",
            "<",
            "`",
            "{",
            "\u{7f}",
            "\u{1b}",
            "\u{9c}",
            "\\",
            " ",
            "\u{202e}",
            "..",
            "@",
            ":",
            "\u{1f600}",
        ];
        let allowed = hosts(&["x.io", "xn--mnchen-3ya.de"]);
        let mut accepted = 0;
        for seed in 1..20_000 {
            let mut cases = Cases(seed * 0x9e37_79b9);
            let host = match cases.next(3) {
                0 => cases.text(HOSTS, 4),
                _ => "x.io".to_owned(),
            };
            let text = format!("https://{host}/{}", cases.text(REST, 8));
            let Ok(address) = WebAddress::read(&text, &allowed) else {
                continue;
            };
            accepted += 1;
            let opened = address.as_str();
            assert!(
                opened.bytes().all(|byte| (0x21..=0x7e).contains(&byte)),
                "seed {seed}: {text:?}"
            );
            assert!(allowed.contains(address.host()), "seed {seed}: {text:?}");
            assert!(
                text.to_ascii_lowercase()
                    .starts_with(&format!("https://{}", address.host())),
                "seed {seed}: {text:?}"
            );
            assert_eq!(
                WebAddress::read(opened, &allowed).as_ref(),
                Ok(&address),
                "seed {seed}: {text:?}"
            );
        }
        assert!(accepted > 500, "{accepted} addresses were accepted");
    }

    #[test]
    fn a_template_is_written_out_or_handed_over_whole() {
        let written = |host: Option<&str>| {
            Ok(AddressTemplate::Written {
                host: host.map(str::to_owned),
            })
        };
        let refused = |why| Err(TemplateRefused::Address(why));
        for (template, read) in [
            ("https://x.io/{path}", written(Some("x.io"))),
            ("https://X.io", written(Some("x.io"))),
            ("https://x.io?{query}", written(Some("x.io"))),
            ("https://{host}/a", written(None)),
            ("https://{org}.x.io/a", written(None)),
            ("https://x.io{rest}", written(None)),
            ("{url}", Ok(AddressTemplate::HandedOver)),
            ("{table:url}", Ok(AddressTemplate::HandedOver)),
            ("{scheme}://x.io/", Err(TemplateRefused::Shape)),
            ("{base}/x", Err(TemplateRefused::Shape)),
            ("{url} ", Err(TemplateRefused::Shape)),
            (" {url}", Err(TemplateRefused::Shape)),
            ("http://x.io/{id}", Err(TemplateRefused::Shape)),
            ("", Err(TemplateRefused::Shape)),
            ("https://x.io:8443/{id}", refused(AddressRefused::Port)),
            ("https://me@x.io/{id}", refused(AddressRefused::Credentials)),
            ("https://x.io/{id} b", refused(AddressRefused::Space)),
            (
                "https://intranet/{id}",
                refused(AddressRefused::Host("intranet".into())),
            ),
        ] {
            assert_eq!(AddressTemplate::read(template), read, "{template:?}");
        }
        assert!(matches!(
            AddressTemplate::read("https://x.io/{a b"),
            Err(TemplateRefused::Unreadable(_))
        ));
    }
}
