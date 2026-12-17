//! RetroAchievements' Web API (`/API/API_<name>.php`, the key as `y`)
//! and the connect login (`/dorequest.php`, `r=login2`) the emulators use.
//! Fields and limits as in its API docs (api-docs.retroachievements.org,
//! 2026-12). Requests go one at a time, a second apart
//! (`fetch::delay_for`).

use serde_json::Value;

use crate::Error;
use crate::fetch::{self, Request, encode_segment};

pub const SITE: &str = "https://retroachievements.org";
/// Where the site's pictures are.
pub const MEDIA: &str = "https://media.retroachievements.org";

/// The most `API_GetUserCompletionProgress` gives at once.
pub const PAGE: usize = 500;

/// What a refusal of the Web API key says.
const BAD_KEY: &str = "RetroAchievements didn't accept the Web API key: copy it again from \
     retroachievements.org, Settings, Authentication";

fn json(body: &[u8]) -> Result<Value, Error> {
    serde_json::from_slice(body)
        .map_err(|e| Error::Cheevos(format!("RetroAchievements answered something unexpected ({e})")))
}

/// Ask the Web API's `endpoint` with `key` and `query`; `Ok(None)` for
/// what it doesn't know (404).
pub fn web(key: &str, endpoint: &str, query: &[(&str, String)]) -> Result<Option<Value>, Error> {
    let mut url = format!("{SITE}/API/API_{endpoint}.php?y={}", encode_segment(key));
    for (k, v) in query {
        url.push_str(&format!("&{k}={}", encode_segment(v)));
    }
    match fetch::get_small_optional(&url) {
        Ok(Some(body)) => json(&body).map(Some),
        Ok(None) => Ok(None),
        Err(Error::Refused(_)) => Err(Error::Cheevos(BAD_KEY.into())),
        Err(e) => Err(e),
    }
}

fn needed(v: Option<Value>, what: &str) -> Result<Value, Error> {
    v.ok_or_else(|| Error::Cheevos(format!("RetroAchievements has no {what}")))
}

/// The account's profile, rank and recent unlocks (`a` of them).
pub fn summary(key: &str, user: &str, recent: usize) -> Result<Value, Error> {
    let q = [
        ("u", user.to_owned()),
        ("g", "0".into()),
        ("a", recent.to_string()),
    ];
    needed(web(key, "GetUserSummary", &q)?, &format!("user {user}"))
}

pub fn awards(key: &str, user: &str) -> Result<Value, Error> {
    Ok(web(key, "GetUserAwards", &[("u", user.to_owned())])?.unwrap_or(Value::Null))
}

/// One page of every game the account has played, and how many there are.
pub fn completion(key: &str, user: &str, offset: usize) -> Result<Value, Error> {
    let q = [
        ("u", user.to_owned()),
        ("c", PAGE.to_string()),
        ("o", offset.to_string()),
    ];
    Ok(web(key, "GetUserCompletionProgress", &q)?.unwrap_or(Value::Null))
}

/// The games played last (at most 50), with when.
pub fn recently_played(key: &str, user: &str) -> Result<Value, Error> {
    let q = [("u", user.to_owned()), ("c", "50".into())];
    Ok(web(key, "GetUserRecentlyPlayedGames", &q)?.unwrap_or(Value::Null))
}

/// A game's set and the account's progress and play time in it.
pub fn game(key: &str, user: &str, game: i64) -> Result<Option<Value>, Error> {
    let q = [("u", user.to_owned()), ("g", game.to_string()), ("a", "1".into())];
    web(key, "GetGameInfoAndUserProgress", &q)
}

/// The account's entries on a game's leaderboards.
pub fn boards(key: &str, user: &str, game: i64) -> Result<Value, Error> {
    let q = [
        ("u", user.to_owned()),
        ("i", game.to_string()),
        ("c", "500".into()),
    ];
    Ok(web(key, "GetUserGameLeaderboards", &q)?.unwrap_or(Value::Null))
}

/// A console's games that have achievements, with the hashes each takes.
pub fn hashes(key: &str, console: u32) -> Result<Value, Error> {
    let q = [("i", console.to_string()), ("f", "1".into()), ("h", "1".into())];
    Ok(web(key, "GetGameList", &q)?.unwrap_or(Value::Null))
}

/// The connect token for `user`'s password, as the emulators sign in:
/// (the user name as the site spells it, the token). The password goes
/// in the request's body only, and is not kept.
pub fn login(user: &str, password: &str) -> Result<(String, String), Error> {
    let url = format!("{SITE}/dorequest.php");
    let req = Request {
        headers: vec![("Content-Type", "application/x-www-form-urlencoded".into())],
        body: Some(format!(
            "r=login2&u={}&p={}",
            encode_segment(user),
            encode_segment(password)
        )),
        ..Request::small(&url)
    };
    let refused = || Error::Cheevos("RetroAchievements didn't accept that user name and password".into());
    let body = match fetch::request(&req) {
        Ok(Some(b)) => b,
        Ok(None) | Err(Error::Refused(_)) => return Err(refused()),
        Err(e) => return Err(e),
    };
    let v = json(&body)?;
    let token = v["Token"].as_str().filter(|t| !t.is_empty());
    match (v["Success"].as_bool(), token) {
        (Some(true), Some(t)) => Ok((
            v["User"]
                .as_str()
                .filter(|u| !u.is_empty())
                .unwrap_or(user)
                .to_owned(),
            t.to_owned(),
        )),
        _ => match v["Error"].as_str() {
            Some(e) => Err(Error::Cheevos(format!("RetroAchievements: {e}"))),
            None => Err(refused()),
        },
    }
}

/// What the account unlocked in the last `minutes`.
pub fn recent(key: &str, user: &str, minutes: u64) -> Result<Value, Error> {
    let q = [("u", user.to_owned()), ("m", minutes.max(1).to_string())];
    Ok(web(key, "GetUserRecentAchievements", &q)?.unwrap_or(Value::Null))
}
