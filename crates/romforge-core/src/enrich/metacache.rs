//! libretro's metadata files (`metadat/<field>/<system>.dat`, and its own
//! DATs) kept in the cache folder's `metadat/`, each beside the validator
//! its server gave: the next Enrich asks whether a file changed
//! ([`fetch::get_if_changed`]) and reads the kept copy when it hasn't,
//! instead of downloading every field of every system again. The folder
//! can be deleted at any time; it is fetched again.

use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

use super::art::Halted;
use super::*;

pub(super) const METADAT_DIR: &str = "metadat";

/// Where `url`'s copy and its validator are kept.
fn paths(cache: &Path, url: &str) -> (PathBuf, PathBuf) {
    let name = crate::hash::hex(&Sha256::digest(url.as_bytes())[..12]);
    let dir = cache.join(METADAT_DIR);
    (
        dir.join(format!("{name}.dat")),
        dir.join(format!("{name}.validator")),
    )
}

/// `url`'s body, from the kept copy when the server says it is unchanged;
/// `None` when the server has no such file. A host that rate-limits is
/// added to `halted` and not asked again this run.
pub(super) fn get_kept(
    cache: &Path,
    url: &str,
    halted: &mut std::collections::HashSet<String>,
) -> Result<Option<Vec<u8>>, Error> {
    let host = fetch::host_of(url).to_owned();
    if halted.has(&host) {
        return Err(Error::RateLimited(format!(
            "{host}: rate limiting, not asked again this run"
        )));
    }
    let (body_path, validator_path) = paths(cache, url);
    let since = body_path
        .is_file()
        .then(|| std::fs::read_to_string(&validator_path).ok())
        .flatten();
    let got = match fetch::get_if_changed(url, since.as_deref()) {
        Err(e) => {
            if fetch::is_rate_limited(&e) {
                halted.add(host);
            }
            return Err(e);
        }
        Ok(got) => got,
    };
    match got {
        None => {
            let _ = std::fs::remove_file(&body_path);
            let _ = std::fs::remove_file(&validator_path);
            Ok(None)
        }
        Some(fetch::Fetched::Unchanged) => match std::fs::read(&body_path) {
            Ok(b) => Ok(Some(b)),
            // The copy went meanwhile: fetched whole.
            Err(_) => {
                let _ = std::fs::remove_file(&validator_path);
                Ok(fetch::get_if_changed(url, None)?.and_then(fetch::Fetched::body))
            }
        },
        Some(fetch::Fetched::Body(b, validator)) => {
            // A copy that can't be kept only costs a download next time.
            let _ = std::fs::remove_file(&validator_path);
            if let Some(v) = validator
                && crate::atomic::write(&body_path, &b).is_ok()
            {
                let _ = crate::atomic::write(&validator_path, v.as_bytes());
            }
            Ok(Some(b))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex};

    /// A server whose one file has ETag `"v1"`: 304 to a request that
    /// sends it back. Logs the status of each answer.
    fn serve() -> (String, Arc<Mutex<Vec<u16>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/genre/x.dat", listener.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let seen = log.clone();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { continue };
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut line, mut tagged) = (String::new(), false);
                while r.read_line(&mut line).unwrap_or(0) > 2 {
                    tagged |= line.to_ascii_lowercase().starts_with("if-none-match: \"v1\"");
                    line.clear();
                }
                let (status, body): (u16, &[u8]) = if tagged {
                    (304, b"")
                } else {
                    (200, b"game ( name \"A\" )")
                };
                seen.lock().unwrap().push(status);
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} X\r\nETag: \"v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(body);
            }
        });
        (url, log)
    }

    #[test]
    fn a_kept_copy_is_read_while_the_server_says_unchanged() {
        let (url, log) = serve();
        let cache = tempfile::tempdir().unwrap();
        let mut halted = Default::default();
        let first = super::get_kept(cache.path(), &url, &mut halted).unwrap();
        let again = super::get_kept(cache.path(), &url, &mut halted).unwrap();
        assert_eq!(first.as_deref(), Some(&b"game ( name \"A\" )"[..]));
        assert_eq!(again, first);
        assert_eq!(*log.lock().unwrap(), [200, 304]);
        // The copy gone: fetched whole again.
        std::fs::remove_dir_all(cache.path().join(super::METADAT_DIR)).unwrap();
        assert_eq!(super::get_kept(cache.path(), &url, &mut halted).unwrap(), first);
        assert_eq!(*log.lock().unwrap(), [200, 304, 200]);
    }
}
