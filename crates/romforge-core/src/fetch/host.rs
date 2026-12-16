//! The host of a URL, and which hosts are which: one reading for every
//! check that decides where a request may go or what it may carry.

/// This computer's own names: asked without waiting, and trusted to serve
/// pictures as they are (tests and local mirrors).
pub const LOOPBACK: &[&str] = &["127.0.0.1", "localhost", "[::1]"];

/// The host (and port) of a URL: "a.org:8080" of "https://a.org:8080/x?y".
/// Userinfo ("user:pass@") is not part of it.
pub(crate) fn host_of(url: &str) -> &str {
    let authority = authority_of(url);
    authority.rsplit_once('@').map_or(authority, |(_, h)| h)
}

/// Whether a URL's authority carries userinfo ("user@host"): a URL that
/// may pass for one host's while it goes to another.
pub(crate) fn has_userinfo(url: &str) -> bool {
    authority_of(url).contains('@')
}

/// Everything between "://" and the path, query or fragment.
fn authority_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// `host` without its port: "a.org" of "a.org:8080", "[::1]" of
/// "[::1]:8080" or of "[::1]".
pub(crate) fn without_port(host: &str) -> &str {
    if host.starts_with('[') {
        return host.find(']').map_or(host, |i| &host[..=i]);
    }
    host.rsplit_once(':').map_or(host, |(h, _)| h)
}

/// The host name of a URL: [`host_of`] without the port.
pub(crate) fn host_name(url: &str) -> &str {
    without_port(host_of(url))
}

/// Whether host `name` is `domain` or a host under it ("a.b.org" is under
/// "b.org"; "xb.org" is not).
pub(crate) fn on_domain(name: &str, domain: &str) -> bool {
    name == domain || name.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.'))
}

/// Whether host `name` is this computer ([`LOOPBACK`]).
pub(crate) fn is_loopback(name: &str) -> bool {
    LOOPBACK.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_ports_and_domains() {
        assert_eq!(host_name("https://a.org:8080/x"), "a.org");
        assert_eq!(host_name("http://[::1]:8080/x"), "[::1]");
        assert_eq!(host_name("http://[::1]/x"), "[::1]", "no port: still bracketed");
        assert_eq!(host_name("https://u:p@b.org/x"), "b.org");
        assert!(is_loopback(host_name("http://[::1]/x")));
        assert!(is_loopback(host_name("http://127.0.0.1:9/x")));
        assert!(on_domain("www.screenscraper.fr", "screenscraper.fr"));
        assert!(on_domain("screenscraper.fr", "screenscraper.fr"));
        assert!(!on_domain("evilscreenscraper.fr", "screenscraper.fr"));
    }
}
