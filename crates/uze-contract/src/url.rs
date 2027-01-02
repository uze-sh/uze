//! The one reading of a URL UZE sends a request to: `fetch` and a remote
//! MCP server share it, so the host an operator reads at consent is the
//! host reached.

use crate::manifest::is_host_name;

/// The longest URL a request is sent to.
pub const URL_MAX: usize = 8192;

/// Why a URL is not one a request is sent to. Each caller says it in the
/// words of what it was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UrlFault {
    NotHttps,
    TooLong,
    /// A control character, a space, or one the transport reads specially.
    Character,
    UserInformation,
    /// A port other than 443, with the authority that names it.
    Port(String),
    /// What stands where a host name should.
    Host(String),
}

/// The host of an `https` URL, lower-cased, refusing what would make the
/// host read at consent differ from the one reached: user information, a
/// port other than 443, a character the transport reads specially.
pub fn https_host(url: &str) -> Result<String, UrlFault> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(UrlFault::NotHttps);
    };
    if url.len() > URL_MAX {
        return Err(UrlFault::TooLong);
    }
    if url.chars().any(|ch| {
        ch.is_control() || ch.is_whitespace() || matches!(ch, '\\' | '{' | '}' | '[' | ']')
    }) {
        return Err(UrlFault::Character);
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err(UrlFault::UserInformation);
    }
    let host = match authority.rsplit_once(':') {
        Some((host, "443")) => host,
        Some(_) => return Err(UrlFault::Port(authority.to_owned())),
        None => authority,
    };
    let host = host.to_ascii_lowercase();
    if !is_host_name(&host) {
        return Err(UrlFault::Host(host));
    }
    Ok(host)
}

/// Why a URL is not one a remote MCP server is named by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerUrlFault {
    Url(UrlFault),
    NotAscii,
    /// An address where a DNS name should stand.
    Address(String),
    Query,
    Fragment,
    /// A `..` segment, written out or percent-encoded.
    Climbs,
}

/// The host of a remote server's URL: an [`https_host`] that is a DNS name,
/// over a URL that is a host and a path and nothing else, so what the
/// operator reads is the whole of where a credential goes
/// (`extension-mcp-remote` D16).
pub fn server_host(url: &str) -> Result<String, ServerUrlFault> {
    if !url.is_ascii() {
        return Err(ServerUrlFault::NotAscii);
    }
    let host = https_host(url).map_err(ServerUrlFault::Url)?;
    if is_address(&host) {
        return Err(ServerUrlFault::Address(host));
    }
    if url.contains('#') {
        return Err(ServerUrlFault::Fragment);
    }
    if url.contains('?') {
        return Err(ServerUrlFault::Query);
    }
    let climbs = |segment: &str| segment.to_ascii_lowercase().replace("%2e", ".") == "..";
    if url.split('/').any(climbs) {
        return Err(ServerUrlFault::Climbs);
    }
    Ok(host)
}

/// Whether `host` is an IPv4 address in one of the notations a resolver
/// takes (`10.0.0.5`, `2130706433`, `0x7f.1`): its last label is a number,
/// which no top-level domain is.
fn is_address(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or_default();
    match last.strip_prefix("0x") {
        Some(hex) => hex.bytes().all(|byte| byte.is_ascii_hexdigit()),
        None => last.bytes().all(|byte| byte.is_ascii_digit()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_is_read_lower_cased_with_or_without_its_default_port() {
        for url in [
            "https://API.example.com/mcp?x=1#top",
            "https://api.example.com:443",
        ] {
            assert_eq!(https_host(url).as_deref(), Ok("api.example.com"), "{url}");
        }
    }

    #[test]
    fn each_fault_is_told_apart() {
        for (url, fault) in [
            ("http://api.example.com/", UrlFault::NotHttps),
            ("https://user@api.example.com/", UrlFault::UserInformation),
            (
                "https://api.example.com:8443/",
                UrlFault::Port("api.example.com:8443".to_owned()),
            ),
            ("https://api.example.com/a b", UrlFault::Character),
            ("https://[::1]/", UrlFault::Character),
            ("https:///mcp", UrlFault::Host(String::new())),
            (
                "https://-api.example.com/",
                UrlFault::Host("-api.example.com".to_owned()),
            ),
        ] {
            assert_eq!(https_host(url), Err(fault), "{url}");
        }
        let long = format!("https://api.example.com/{}", "a".repeat(URL_MAX));
        assert_eq!(https_host(&long), Err(UrlFault::TooLong));
    }
    #[test]
    fn a_server_is_named_by_a_host_and_a_path() {
        for (url, host) in [
            ("https://GitLab.com/api/v4/mcp", "gitlab.com"),
            ("https://mcp.atlassian.com:443/v2/mcp", "mcp.atlassian.com"),
            ("https://tracker.example", "tracker.example"),
            ("https://7.tracker.0xample/a..b/...", "7.tracker.0xample"),
        ] {
            assert_eq!(server_host(url).as_deref(), Ok(host), "{url}");
        }
    }

    #[test]
    fn what_a_server_is_not_named_by_is_told_apart() {
        for (url, fault) in [
            (
                "http://tracker.example/mcp",
                ServerUrlFault::Url(UrlFault::NotHttps),
            ),
            ("https://tracker.example/m\u{e7}p", ServerUrlFault::NotAscii),
            ("https://tr\u{e4}cker.example/mcp", ServerUrlFault::NotAscii),
            ("https://tracker.example/mcp?key=abc", ServerUrlFault::Query),
            ("https://tracker.example?key=abc", ServerUrlFault::Query),
            ("https://tracker.example/mcp#top", ServerUrlFault::Fragment),
            ("https://tracker.example/a/../mcp", ServerUrlFault::Climbs),
            ("https://tracker.example/a/..", ServerUrlFault::Climbs),
            (
                "https://tracker.example/a/%2E%2e/mcp",
                ServerUrlFault::Climbs,
            ),
            ("https://tracker.example/a/.%2e/mcp", ServerUrlFault::Climbs),
        ] {
            assert_eq!(server_host(url), Err(fault), "{url}");
        }
        for address in [
            "10.0.0.5",
            "2130706433",
            "127.1",
            "0x7f000001",
            "0x7f.0.0.0x1",
            "0177.0.0.01",
            "tracker.example.8",
        ] {
            assert_eq!(
                server_host(&format!("https://{address}/mcp")),
                Err(ServerUrlFault::Address(address.to_owned()))
            );
        }
    }
}
