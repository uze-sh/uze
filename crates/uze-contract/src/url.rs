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
}
