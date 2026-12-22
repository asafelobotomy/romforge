//! The pictures a game's own file carries ([`crate::gamefile`]), kept
//! before any source is asked.

use std::path::PathBuf;

use super::game::{Got, Shared};
use crate::enrich::ArtKind;
use crate::gamefile::{self, SOURCE};

/// The pictures in the game's own files, before any source is asked.
pub(super) fn pictures(
    sh: &Shared,
    game: &str,
    files: &[(PathBuf, String)],
    wanted: &mut Vec<ArtKind>,
    got: &mut Vec<Got>,
) {
    if files.is_empty() {
        return;
    }
    // A drive that is away: looked at again next time.
    let Ok(found) = gamefile::pictures(sh.system, files) else {
        return;
    };
    for (kind, data) in found {
        if wanted.contains(&kind)
            && super::ask::keep(sh, game, kind, &data, SOURCE, &gamefile::url(kind), got)
        {
            wanted.retain(|k| *k != kind);
        }
    }
    got.push(Got::Asked(SOURCE));
}
