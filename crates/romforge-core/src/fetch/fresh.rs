//! Asking a server whether a file changed before downloading it again: the
//! validator it gave last time (its `ETag`, else its `Last-Modified`) goes
//! back as `If-None-Match` / `If-Modified-Since`, and a 304 means the copy
//! romforge already read is still current. A server that sends neither
//! gets a plain download, as before.

use super::*;

/// What a conditional GET got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched {
    /// The body, and the validator to send next time (if the server gave
    /// one).
    Body(Vec<u8>, Option<String>),
    /// 304: unchanged since the validator sent.
    Unchanged,
}

impl Fetched {
    /// The body; `None` when unchanged.
    pub fn body(self) -> Option<Vec<u8>> {
        match self {
            Fetched::Body(b, _) => Some(b),
            Fetched::Unchanged => None,
        }
    }
}

const ETAG: &str = "etag:";
const DATE: &str = "date:";

/// The request header that sends `validator` back.
fn condition(validator: &str) -> Option<(&'static str, String)> {
    if let Some(tag) = validator.strip_prefix(ETAG) {
        return Some(("If-None-Match", tag.to_owned()));
    }
    validator
        .strip_prefix(DATE)
        .map(|d| ("If-Modified-Since", d.to_owned()))
}

/// The validator a response gives: its ETag, else its Last-Modified.
fn validator_of(response: &ureq::http::Response<ureq::Body>) -> Option<String> {
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    header("etag")
        .map(|t| format!("{ETAG}{t}"))
        .or_else(|| header("last-modified").map(|d| format!("{DATE}{d}")))
}

/// GET `url` unless it is unchanged since `since` (a validator this
/// returned before); `Ok(None)` for 404.
pub fn get_if_changed(url: &str, since: Option<&str>) -> Result<Option<Fetched>, Error> {
    let mut req = Request::get(url);
    req.headers.extend(since.and_then(condition));
    let _one = one_at_a_time(url);
    let Some(mut response) = respond(&req)? else {
        return Ok(None);
    };
    if response.status().as_u16() == 304 {
        return Ok(Some(Fetched::Unchanged));
    }
    let validator = validator_of(&response);
    let body = read_body(&req, &mut response)?;
    Ok(Some(Fetched::Body(body, validator)))
}
