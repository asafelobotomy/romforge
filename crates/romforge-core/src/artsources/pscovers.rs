//! xlenore's PlayStation and PlayStation 2 cover collections
//! (github.com/xlenore/psx-covers and ps2-covers), the ones DuckStation and
//! PCSX2 users point their emulators at: a flat cover and a 3D box per
//! serial, at fixed addresses. Published without a licence, so never
//! shipped, and only what every other online source left empty is asked
//! for (house rule 10). A game is found by its exact serial, never a title.

use super::{Bases, Found, Job};
use crate::enrich::{ArtFound, ArtKind};
use crate::systems::System;

/// The most serials of one game asked for (each is a request).
const MAX_SERIALS: usize = 4;

/// The collection for `system`.
pub(super) fn folder(system: &System) -> Option<&'static str> {
    system.ident.iter().find_map(|k| match *k {
        "ps1" => Some("psx-covers"),
        "ps2" => Some("ps2-covers"),
        _ => None,
    })
}

/// A serial's key as the files are named: `SLUS00707` is `SLUS-00707`.
/// `None` for one of another form (it goes into the address).
fn file_name(key: &str) -> Option<String> {
    let (letters, digits) = key.split_at_checked(4)?;
    (letters.bytes().all(|b| b.is_ascii_uppercase())
        && digits.len() == 5
        && digits.bytes().all(|b| b.is_ascii_digit()))
    .then(|| format!("{letters}-{digits}"))
}

pub(super) fn lookup(bases: &Bases, job: &Job) -> Found {
    let mut out = Found::default();
    let Some(folder) = folder(job.system) else {
        return out;
    };
    let serials = job.serials.iter().filter_map(|k| file_name(k)).take(MAX_SERIALS);
    for serial in serials {
        for (kind, dir, ext) in [(ArtKind::Boxart, "default", "jpg"), (ArtKind::Box3d, "3d", "png")] {
            out.art.push(ArtFound {
                kind,
                url: format!("{}/{folder}/main/covers/{dir}/{serial}.{ext}", bases.pscovers),
                thumb: None,
                label: Some(serial.clone()),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serials_make_the_addresses() {
        assert_eq!(file_name("SLUS00707").as_deref(), Some("SLUS-00707"));
        for odd in ["SLUS0070", "SLUS007071", "SLU/00707", "../../../", "SLUSé0070"] {
            assert_eq!(file_name(odd), None, "{odd}");
        }
        let ps2 = crate::systems::by_key("PlayStation 2").unwrap();
        let job = Job {
            system: ps2,
            title: "x",
            rom: None,
            prefs: &[],
            language: "en",
            year: None,
            serial: None,
            serials: vec!["PBPX95503X".into(), "SLUS20312".into()],
            video: false,
        };
        let urls: Vec<String> = lookup(&Bases::default(), &job)
            .art
            .into_iter()
            .map(|a| a.url)
            .collect();
        let base = "https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers";
        assert_eq!(
            urls,
            [
                format!("{base}/default/SLUS-20312.jpg"),
                format!("{base}/3d/SLUS-20312.png")
            ]
        );
    }
}
