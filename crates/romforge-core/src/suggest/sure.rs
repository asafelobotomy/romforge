//! Whether a row's suggestions are sure enough to name it without asking
//! (Search's "Auto-identify"): several independent facts agree, at least
//! one of them read from the file's own bytes, none contradicts, and no
//! other game fits as well. A file named so is still never verified
//! (house rule 8): it is "identified by you", marked as romforge's pick.

use super::{Band, Evidence, Suggestion};

/// Facts read from the file's own bytes that point at one game.
const FROM_BYTES: &[&str] = &["header_title", "serial", "size", "crc", "nkit", "patch"];
/// Facts that count besides: the title (when it matches, see [`counts`]),
/// the region and the platform the header names.
const ALSO: &[&str] = &["name", "region", "platform"];
/// Facts that, when they disagree, rule a game out.
const BLOCKING: &[&str] = &["header_title", "platform", "region", "size"];
/// How many facts must agree.
pub const MIN_FACTS: usize = 3;

/// Whether one piece of evidence counts as an agreeing fact. A title counts
/// only when it matches (score 0.9 or more, or a LaunchBox alias), not when
/// it is merely alike.
fn counts(s: &Suggestion, e: &Evidence) -> bool {
    e.agrees
        && (FROM_BYTES.contains(&e.kind.as_str())
            || (ALSO.contains(&e.kind.as_str()) && (e.kind != "name" || s.score >= 0.9)))
}

/// The agreeing facts of a suggestion, each kind once.
pub fn facts(s: &Suggestion) -> Vec<&Evidence> {
    let mut seen: Vec<&str> = Vec::new();
    s.evidence
        .iter()
        .filter(|e| counts(s, e))
        .filter(|e| {
            let new = !seen.contains(&e.kind.as_str());
            seen.push(&e.kind);
            new
        })
        .collect()
}

/// The suggestion to name a row by, or why there is none: `list` is the
/// row's suggestions, strongest first ([`super::Suggester::suggest`]).
pub fn sure(list: &[Suggestion]) -> Result<&Suggestion, String> {
    let Some(top) = list.first() else {
        return Err("no suggestion".into());
    };
    if !top.band.acceptable() {
        return Err(format!("only possibly {}", top.title));
    }
    // The bytes prove more than the name: a CRC32, a compressed image's ID
    // or a patch's proof stands even when the file is named otherwise.
    let by_bytes = top.band <= Band::LikelyCompressed;
    for e in top.evidence.iter().filter(|e| !e.agrees) {
        let blocks = BLOCKING.contains(&e.kind.as_str())
            // A translation or hack may be expanded.
            && !(e.kind == "size" && top.derived.is_some());
        if blocks || (e.kind == "name" && !by_bytes) {
            return Err(e.text.to_lowercase());
        }
    }
    let agree = facts(top);
    if !agree.iter().any(|e| FROM_BYTES.contains(&e.kind.as_str())) {
        return Err("only its name agrees: nothing in the file itself".into());
    }
    if agree.len() < MIN_FACTS {
        return Err(format!(
            "{} of {MIN_FACTS} facts agree: {}",
            agree.len(),
            agree
                .iter()
                .map(|e| e.text.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    let n = agree.len();
    if let Some(other) = list[1..].iter().find(|o| {
        (o.system != top.system || o.title != top.title) && o.band <= top.band && facts(o).len() >= n
    }) {
        return Err(format!("{} fits as well", other.title));
    }
    Ok(top)
}

/// What a sure suggestion rests on, for the record kept with its name.
pub fn because(s: &Suggestion) -> String {
    facts(s)
        .iter()
        .map(|e| e.text.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: &str, agrees: bool) -> Evidence {
        Evidence {
            kind: kind.into(),
            agrees,
            text: format!("{kind} {}", if agrees { "fits" } else { "differs" }),
        }
    }

    fn sug(title: &str, band: Band, score: f32, evidence: &[(&str, bool)]) -> Suggestion {
        Suggestion {
            system: "snes".into(),
            title: title.into(),
            band,
            score,
            evidence: evidence.iter().map(|(k, a)| ev(k, *a)).collect(),
            derived: None,
        }
    }

    #[test]
    fn many_facts_name_it() {
        let s = sug(
            "Game (USA)",
            Band::LikelyModified,
            1.0,
            &[
                ("name", true),
                ("header_title", true),
                ("region", true),
                ("size", true),
                ("hash", false),
            ],
        );
        let list = [s];
        assert_eq!(sure(&list).unwrap().title, "Game (USA)");
        assert_eq!(
            because(&list[0]),
            "name fits; header_title fits; region fits; size fits"
        );
    }

    #[test]
    fn a_name_alone_is_not_enough() {
        let list = [sug(
            "Game (USA)",
            Band::Suggested,
            1.0,
            &[("name", true), ("region", true), ("extension", true)],
        )];
        assert!(sure(&list).unwrap_err().contains("nothing in the file"));
    }

    #[test]
    fn too_few_facts() {
        let list = [sug(
            "Game (USA)",
            Band::Suggested,
            1.0,
            &[("name", true), ("size", false), ("serial", true)],
        )];
        assert_eq!(sure(&list).unwrap_err(), "size differs");
        let list = [sug(
            "Game (USA)",
            Band::Suggested,
            1.0,
            &[("name", true), ("serial", true)],
        )];
        assert!(sure(&list).unwrap_err().starts_with("2 of 3 facts agree"));
    }

    #[test]
    fn a_similar_title_does_not_count() {
        let list = [sug(
            "Game II (USA)",
            Band::LikelyModified,
            0.6,
            &[("name", true), ("serial", true), ("size", true)],
        )];
        assert!(sure(&list).is_err());
    }

    #[test]
    fn contradictions_rule_it_out() {
        for kind in ["header_title", "platform", "region"] {
            let list = [sug(
                "Game (USA)",
                Band::LikelyModified,
                1.0,
                &[("name", true), ("serial", true), ("size", true), (kind, false)],
            )];
            assert!(sure(&list).is_err(), "{kind}");
        }
        // An extension is a hint only.
        let list = [sug(
            "Game (USA)",
            Band::LikelyModified,
            1.0,
            &[
                ("name", true),
                ("serial", true),
                ("size", true),
                ("extension", false),
            ],
        )];
        assert!(sure(&list).is_ok());
    }

    #[test]
    fn bytes_outweigh_a_different_name() {
        let list = [sug(
            "Game (USA)",
            Band::LikelyCrc,
            0.0,
            &[("name", false), ("size", true), ("crc", true), ("platform", true)],
        )];
        assert!(sure(&list).is_ok());
        let list = [sug(
            "Game (USA)",
            Band::LikelyModified,
            0.0,
            &[
                ("name", false),
                ("size", true),
                ("serial", true),
                ("platform", true),
            ],
        )];
        assert!(sure(&list).is_err());
    }

    #[test]
    fn two_games_that_fit_as_well_are_left() {
        let e = [("name", true), ("size", true), ("region", true)];
        let list = [
            sug("Game (USA)", Band::LikelyModified, 1.0, &e),
            sug("Game (USA) (Rev 1)", Band::LikelyModified, 0.9, &e),
        ];
        assert_eq!(sure(&list).unwrap_err(), "Game (USA) (Rev 1) fits as well");
        // One with fewer facts doesn't stand in the way.
        let list = [
            sug("Game (USA)", Band::LikelyModified, 1.0, &e),
            sug(
                "Game (Europe)",
                Band::LikelyModified,
                1.0,
                &[("name", true), ("size", true)],
            ),
        ];
        assert!(sure(&list).is_ok());
    }

    #[test]
    fn possible_is_never_taken() {
        let list = [sug(
            "Game",
            Band::Possible,
            0.6,
            &[("serial", true), ("size", true), ("region", true)],
        )];
        assert!(sure(&list).is_err());
    }
}
