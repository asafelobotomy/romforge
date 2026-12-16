//! Where a game can be bought on PC today: on Steam and GOG. The game's
//! own item gives its store IDs (`steam_appid`, `gog_id`, in
//! [`super::ID_FIELDS`]: a port to PC is the same item); its remakes,
//! remasters and editions are items of their own, linked to it by "based
//! on" (P144, its "subject has role" qualifier naming a remake or
//! remaster), "derivative work" (P4969), "edition of" (P629), or "follows"
//! (P155/P156: only with a title that says so, as sequels follow too).
//! Those with a store ID are kept as one `pc_releases` field (JSON), so
//! the list can badge the game and Details can link each one.

use super::*;

#[cfg(test)]
mod tests;

pub const STEAM_PROP: &str = "P1733";
pub const GOG_PROP: &str = "P2725";

/// A remake, remaster or edition of a game, on Steam or GOG.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PcRelease {
    pub qid: String,
    pub title: String,
    /// "remake", "remaster", "edition" or "version" ([`kind_of`]).
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steam: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gog: Vec<String>,
}

/// Wikidata's "video game remake" and "video game remaster": as the role
/// (P2868) on a "based on" statement, or (rarely) as the item's class.
pub const REMAKE: &str = "Q4393107";
pub const REMASTER: &str = "Q65963104";

/// What a related item is: by the role on its "based on" statement, else
/// its classes' labels, else words in its title; `hows` says how it was
/// linked. One linked by "based on", "derivative work" or "edition of"
/// with none of those is a "version" (Oddworld: New 'n' Tasty!); one only
/// "following" the game (P155/P156) must say it in its title
/// ("Grim Fandango Remastered"), or it is a sequel: `None`.
pub fn kind_of(roles: &str, classes: &str, title: &str, hows: &BTreeSet<String>) -> Option<&'static str> {
    let c = classes.to_lowercase();
    let t = format!(" {} ", title.to_lowercase().replace([':', '-', '(', ')'], " "));
    let titled = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    if roles.contains(REMASTER) || c.contains("remaster") {
        return Some("remaster");
    }
    if roles.contains(REMAKE) || c.contains("remake") {
        return Some("remake");
    }
    if titled(&["remaster", " hd ", "hd remaster"]) {
        return Some("remaster");
    }
    if titled(&["remake", "reimagin"]) {
        return Some("remake");
    }
    if titled(&[
        " edition ",
        "definitive",
        "enhanced",
        "anniversary",
        "redux",
        "director's cut",
    ]) {
        return Some("edition");
    }
    if hows.contains("edition") {
        return Some("edition");
    }
    hows.iter().any(|h| h != "follows").then_some("version")
}

/// The remakes, remasters and editions of each of `qids` (games) that are
/// on Steam or GOG.
pub(super) fn pc_releases(endpoint: &str, qids: &[String]) -> Result<HashMap<String, Vec<PcRelease>>, Error> {
    let values: String = qids.iter().map(|q| format!("wd:{q} ")).collect();
    let q = format!(
        "SELECT ?g ?r ?rLabel ?how ?steam ?gog (MIN(?d) AS ?date)
                (GROUP_CONCAT(DISTINCT STR(?role); separator=\"|\") AS ?roles)
                (GROUP_CONCAT(DISTINCT ?cl; separator=\"|\") AS ?classes) WHERE {{
           VALUES ?g {{ {values} }}
           {{ ?r p:P144 ?st. ?st ps:P144 ?g. OPTIONAL {{ ?st pq:P2868 ?role }} BIND(\"based\" AS ?how) }}
           UNION {{ ?g wdt:P4969 ?r. BIND(\"derivative\" AS ?how) }}
           UNION {{ ?r wdt:P629 ?g. BIND(\"edition\" AS ?how) }}
           UNION {{ ?r wdt:P155 ?g. BIND(\"follows\" AS ?how) }}
           UNION {{ ?g wdt:P156 ?r. BIND(\"follows\" AS ?how) }}
           FILTER(?r != ?g)
           OPTIONAL {{ ?r wdt:{STEAM_PROP} ?steam }}
           OPTIONAL {{ ?r wdt:{GOG_PROP} ?gog }}
           FILTER(BOUND(?steam) || BOUND(?gog))
           OPTIONAL {{ ?r wdt:P577 ?d }}
           OPTIONAL {{ ?r wdt:P31 ?c. ?c rdfs:label ?cl. FILTER(lang(?cl) = \"en\") }}
           SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en,mul\". }}
         }} GROUP BY ?g ?r ?rLabel ?how ?steam ?gog"
    );
    Ok(collect(sparql(endpoint, &q)?))
}

/// What one game and item's rows say together.
#[derive(Default)]
struct Found {
    release: PcRelease,
    hows: BTreeSet<String>,
    roles: BTreeSet<String>,
    classes: BTreeSet<String>,
}

/// Rows of [`pc_releases`]' query, one release per game and item.
pub(super) fn collect(rows: Vec<HashMap<String, String>>) -> HashMap<String, Vec<PcRelease>> {
    let mut by: BTreeMap<(String, String), Found> = BTreeMap::new();
    for row in rows {
        let (Some(g), Some(r)) = (row.get("g"), row.get("r")) else {
            continue;
        };
        let title = row.get("rLabel").cloned().unwrap_or_default();
        if title.is_empty() || is_qid(&title) {
            continue;
        }
        let e = by.entry((g.clone(), r.clone())).or_default();
        e.release.qid = r.clone();
        e.release.title = title;
        e.hows.insert(row.get("how").cloned().unwrap_or_default());
        let split = |k: &str| {
            row.get(k)
                .into_iter()
                .flat_map(|v| v.split('|'))
                .filter(|v| !v.is_empty())
                .map(|v| v.trim_start_matches("http://www.wikidata.org/entity/").to_owned())
                .collect::<Vec<_>>()
        };
        e.roles.extend(split("roles"));
        e.classes.extend(split("classes"));
        let year = row.get("date").and_then(|d| year_of(d));
        e.release.year = match (e.release.year, year) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        for (key, ids) in [("steam", &mut e.release.steam), ("gog", &mut e.release.gog)] {
            if let Some(v) = row.get(key).filter(|v| !v.trim().is_empty())
                && !ids.contains(v)
            {
                ids.push(v.clone());
            }
        }
    }
    let mut out: HashMap<String, Vec<PcRelease>> = HashMap::new();
    for ((g, _), f) in by {
        let join = |s: &BTreeSet<String>| s.iter().cloned().collect::<Vec<_>>().join("|");
        let Some(kind) = kind_of(&join(&f.roles), &join(&f.classes), &f.release.title, &f.hows) else {
            continue;
        };
        let mut rel = f.release;
        rel.kind = kind.to_owned();
        out.entry(g).or_default().push(rel);
    }
    for v in out.values_mut() {
        v.sort_by(|a, b| a.year.cmp(&b.year).then_with(|| a.title.cmp(&b.title)));
    }
    out
}

/// The `game_meta` field [`PcRelease`]s are kept in, as JSON.
pub const PC_RELEASES: &str = "pc_releases";

/// Keep a game's [`PcRelease`]s (none: drop the ones kept before).
pub(super) fn put_pc_releases(
    conn: &Connection,
    system_id: i64,
    title: &str,
    found: &[PcRelease],
) -> Result<(), Error> {
    if found.is_empty() {
        conn.execute(
            "DELETE FROM game_meta WHERE system_id = ?1 AND title = ?2 AND field = ?3",
            params![system_id, title, PC_RELEASES],
        )?;
        return Ok(());
    }
    let json = serde_json::to_string(found).unwrap_or_default();
    crate::enrich::put_field(
        conn,
        system_id,
        title,
        PC_RELEASES,
        &json,
        crate::enrich::WIKIDATA,
        false,
    )?;
    Ok(())
}
