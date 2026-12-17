//! What romforge keeps of the Web API's answers, read from their JSON
//! leniently: the API gives numbers as numbers or strings, a missing map
//! as `[]`, and adds fields over time. Pictures are the site's paths
//! (`/Images/012345.png`, `/Badge/250336.png`, `/UserPic/Name.png`),
//! fetched on demand ([`super::pictures`]).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The account's profile and standing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub user: String,
    pub pic: String,
    pub member_since: String,
    pub motto: String,
    /// What the emulator last said the player is doing.
    pub rich_presence: String,
    pub points: i64,
    pub softcore_points: i64,
    /// Points weighted by how rare each unlock is.
    pub true_points: i64,
    pub rank: Option<i64>,
    pub ranked: Option<i64>,
    pub status: String,
    pub last_game_id: Option<i64>,
}

/// One game the account has played: progress and its highest award.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameProgress {
    pub game_id: i64,
    pub title: String,
    pub icon: String,
    pub console_id: i64,
    pub console: String,
    pub total: i64,
    pub earned: i64,
    pub earned_hardcore: i64,
    pub last_unlock: Option<String>,
    /// `mastered`, `completed`, `beaten-hardcore`, `beaten-softcore`.
    pub award: Option<String>,
    pub award_at: Option<String>,
    pub last_played: Option<String>,
}

/// A badge on the profile (mastery, completion, beaten, events).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Award {
    pub kind: String,
    pub hardcore: bool,
    pub at: String,
    pub game_id: i64,
    pub title: String,
    pub console: String,
    pub icon: String,
}

/// A recent unlock.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Unlock {
    pub id: i64,
    pub game_id: i64,
    pub game_title: String,
    pub title: String,
    pub description: String,
    pub points: i64,
    pub badge: String,
    pub at: String,
    pub hardcore: bool,
}

/// One achievement of a game, and when the account earned it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Achievement {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub points: i64,
    pub true_ratio: i64,
    pub badge: String,
    /// `progression`, `win_condition`, `missable`, or empty.
    pub kind: String,
    /// How many players have it (softcore or hardcore).
    pub unlocked_by: i64,
    pub earned_at: Option<String>,
    pub earned_hardcore_at: Option<String>,
    pub order: i64,
}

/// A game's set and the account's progress in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameDetail {
    pub game_id: i64,
    pub title: String,
    pub console: String,
    pub icon: String,
    pub box_art: String,
    pub publisher: String,
    pub developer: String,
    pub genre: String,
    pub released: String,
    pub players: i64,
    pub earned: i64,
    pub earned_hardcore: i64,
    /// What the site counted, in seconds.
    pub playtime: i64,
    pub award: Option<String>,
    pub achievements: Vec<Achievement>,
}

/// The account's entry on one of a game's leaderboards.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub rank: i64,
    pub score: String,
    pub at: String,
}

/// A number from a number, a numeric string or nothing (0).
pub(crate) fn int(v: &Value, k: &str) -> i64 {
    match &v[k] {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Value::String(s) => s.trim().parse().unwrap_or(0),
        Value::Bool(b) => i64::from(*b),
        _ => 0,
    }
}

/// A string, a number as text, or "" for null or missing.
pub(crate) fn text(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// [`text`], `None` when empty.
pub(crate) fn some(v: &Value, k: &str) -> Option<String> {
    Some(text(v, k)).filter(|s| !s.is_empty())
}

/// The values of a JSON map (`{"9": {...}}`) or array (`[]` for none).
pub(crate) fn items(v: &Value) -> Vec<&Value> {
    match v {
        Value::Object(m) => m.values().collect(),
        Value::Array(a) => a.iter().collect(),
        _ => Vec::new(),
    }
}

impl Profile {
    /// From `API_GetUserSummary`.
    pub fn from_summary(v: &Value) -> Profile {
        Profile {
            user: text(v, "User"),
            pic: text(v, "UserPic"),
            member_since: text(v, "MemberSince"),
            motto: text(v, "Motto"),
            rich_presence: text(v, "RichPresenceMsg"),
            points: int(v, "TotalPoints"),
            softcore_points: int(v, "TotalSoftcorePoints"),
            true_points: int(v, "TotalTruePoints"),
            rank: Some(int(v, "Rank")).filter(|&r| r > 0),
            ranked: Some(int(v, "TotalRanked")).filter(|&r| r > 0),
            status: text(v, "Status"),
            last_game_id: Some(int(v, "LastGameID")).filter(|&g| g > 0),
        }
    }
}

impl GameProgress {
    /// One of `API_GetUserCompletionProgress`'s results.
    pub fn from_completion(v: &Value) -> GameProgress {
        GameProgress {
            game_id: int(v, "GameID"),
            title: text(v, "Title"),
            icon: text(v, "ImageIcon"),
            console_id: int(v, "ConsoleID"),
            console: text(v, "ConsoleName"),
            total: int(v, "MaxPossible"),
            earned: int(v, "NumAwarded"),
            earned_hardcore: int(v, "NumAwardedHardcore"),
            last_unlock: some(v, "MostRecentAwardedDate"),
            award: some(v, "HighestAwardKind"),
            award_at: some(v, "HighestAwardDate"),
            last_played: None,
        }
    }
}

/// `API_GetUserSummary`'s recent unlocks, newest first.
pub fn unlocks_from_summary(v: &Value) -> Vec<Unlock> {
    let mut out: Vec<Unlock> = items(&v["RecentAchievements"])
        .into_iter()
        .flat_map(items)
        .map(|a| Unlock {
            id: int(a, "ID"),
            game_id: int(a, "GameID"),
            game_title: text(a, "GameTitle"),
            title: text(a, "Title"),
            description: text(a, "Description"),
            points: int(a, "Points"),
            badge: text(a, "BadgeName"),
            at: text(a, "DateAwarded"),
            hardcore: int(a, "HardcoreAchieved") == 1,
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

/// `API_GetUserRecentAchievements`' unlocks, oldest first (the order
/// they were earned in).
pub fn unlocks_from_recent(v: &Value) -> Vec<Unlock> {
    let mut out: Vec<Unlock> = items(v)
        .into_iter()
        .map(|a| Unlock {
            id: int(a, "AchievementID"),
            game_id: int(a, "GameID"),
            game_title: text(a, "GameTitle"),
            title: text(a, "Title"),
            description: text(a, "Description"),
            points: int(a, "Points"),
            badge: text(a, "BadgeName"),
            at: text(a, "Date"),
            hardcore: int(a, "HardcoreMode") == 1,
        })
        .collect();
    out.sort_by(|a, b| a.at.cmp(&b.at));
    out
}

/// `API_GetUserAwards`' visible awards, newest first.
pub fn awards_from(v: &Value) -> Vec<Award> {
    let mut out: Vec<Award> = items(&v["VisibleUserAwards"])
        .into_iter()
        .map(|a| Award {
            kind: text(a, "AwardType"),
            hardcore: int(a, "AwardDataExtra") == 1,
            at: text(a, "AwardedAt"),
            game_id: int(a, "AwardData"),
            title: text(a, "Title"),
            console: text(a, "ConsoleName"),
            icon: text(a, "ImageIcon"),
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

impl GameDetail {
    /// From `API_GetGameInfoAndUserProgress` (with `a=1`).
    pub fn from_info(v: &Value) -> GameDetail {
        let mut achievements: Vec<Achievement> = items(&v["Achievements"])
            .into_iter()
            .map(|a| Achievement {
                id: int(a, "ID"),
                title: text(a, "Title"),
                description: text(a, "Description"),
                points: int(a, "Points"),
                true_ratio: int(a, "TrueRatio"),
                badge: text(a, "BadgeName"),
                kind: text(a, "type"),
                unlocked_by: int(a, "NumAwarded"),
                earned_at: some(a, "DateEarned"),
                earned_hardcore_at: some(a, "DateEarnedHardcore"),
                order: int(a, "DisplayOrder"),
            })
            .collect();
        achievements.sort_by_key(|a| (a.order, a.id));
        GameDetail {
            game_id: int(v, "ID"),
            title: text(v, "Title"),
            console: text(v, "ConsoleName"),
            icon: text(v, "ImageIcon"),
            box_art: text(v, "ImageBoxArt"),
            publisher: text(v, "Publisher"),
            developer: text(v, "Developer"),
            genre: text(v, "Genre"),
            released: text(v, "Released"),
            players: int(v, "NumDistinctPlayers"),
            earned: int(v, "NumAwardedToUser"),
            earned_hardcore: int(v, "NumAwardedToUserHardcore"),
            playtime: int(v, "UserTotalPlaytime"),
            award: some(v, "HighestAwardKind"),
            achievements,
        }
    }
}

/// `API_GetUserGameLeaderboards`' results: the account's entries.
pub fn boards_from(v: &Value) -> Vec<Board> {
    items(&v["Results"])
        .into_iter()
        .map(|b| {
            let e = &b["UserEntry"];
            Board {
                id: int(b, "ID"),
                title: text(b, "Title"),
                description: text(b, "Description"),
                rank: int(e, "Rank"),
                score: text(e, "FormattedScore"),
                at: text(e, "DateUpdated"),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
