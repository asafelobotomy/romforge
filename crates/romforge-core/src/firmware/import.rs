//! Milestone 20, step 3: BIOS files the user drops (a folder, a file, a
//! zip or 7z of any of them) go where each emulator finds them.
//!
//! Every file is matched by its contents, never its name: size + SHA1 or
//! MD5 against what each core or emulator accepts (house rule 8), so a pack
//! that renamed everything still works. A file only whose name fits is
//! offered, not placed, unless the user picks it; so is an archive
//! dropped whole that has the name of a set an emulator loads as it is
//! (MAME's `fm7.zip`, whose zip hashes no list can give). Nothing is written by
//! [`plan`]; [`apply`] copies (never moves: the drop stays as it was),
//! writes each file once and hard-links it to its other places, re-hashes
//! what it wrote, never replaces a file, and journals every file it makes
//! so [`undo`] takes them away (house rule 6).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use super::places::{Place, in_table_order, is_zip, named, places, sets, vouched};
use super::walk::{Progress, SourceId};
use super::{digest, load, slots};
use crate::Error;
use crate::home::Home;
use crate::launch::Env;

/// How a dropped file matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Match {
    /// Its size and hash are ones an emulator accepts.
    Accepted,
    /// Told by its format, having no hash to match: a Switch key file or
    /// firmware NCA (`switch.rs`). Placed as an accepted file is.
    Format,
    /// Only its name is one an emulator loads: placed only if picked.
    NameOnly,
    Unknown,
}

impl Match {
    /// It is placed without being picked.
    pub fn placed(self) -> bool {
        matches!(self, Match::Accepted | Match::Format)
    }
}

/// What is at a place already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetState {
    /// Nothing: the file goes there.
    New,
    /// The same file.
    AlreadyThere,
    /// Another file, left as it is (nothing is ever replaced).
    Taken,
    /// Another dropped file goes there.
    Claimed,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ImportTarget {
    pub place: PathBuf,
    /// The cores and emulators that load it from there.
    pub used_by: Vec<String>,
    /// The systems (as the systems table names them) they load it for.
    pub systems: Vec<&'static str>,
    pub state: TargetState,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ImportFile {
    pub source: SourceId,
    /// As the user sees it (`pack.zip › bios/scph5501.bin`).
    pub shown: String,
    pub name: String,
    pub size: u64,
    pub sha1: String,
    pub matched: Match,
    pub targets: Vec<ImportTarget>,
    /// Its targets' systems, in the systems table's order: what the app
    /// groups the plan by. Empty for a file no emulator loads.
    pub systems: Vec<&'static str>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ImportPlan {
    pub files: Vec<ImportFile>,
    /// Parts that couldn't be read, and why.
    pub skipped: Vec<(String, String)>,
    /// Places an apply would fill.
    pub new_places: usize,
    /// What the antivirus said; files it holds back are left out above.
    pub antivirus: Option<crate::av::record::AvCheck>,
}

impl ImportPlan {
    /// The name-only files with an empty place to fill, by `shown`: what
    /// the app's "Select all" ticks (`firmware import --all-names`).
    pub fn name_only_open(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|f| f.matched == Match::NameOnly && f.targets.iter().any(|t| t.state == TargetState::New))
            .map(|f| f.shown.clone())
            .collect()
    }

    /// Places an apply with the name-only files in `also` would fill: each
    /// place once, though two of them go there (only the first is written).
    pub fn fills(&self, also: &[String]) -> usize {
        let mut places = HashSet::new();
        for f in &self.files {
            if f.matched == Match::NameOnly && also.contains(&f.shown) {
                places.extend(
                    f.targets
                        .iter()
                        .filter(|t| t.state == TargetState::New)
                        .map(|t| &t.place),
                );
            }
        }
        self.new_places + places.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Imported {
    /// Files written.
    pub written: usize,
    /// Originals moved to the trash (Settings: not leaving BIOS files where
    /// they are).
    #[serde(default)]
    pub moved: usize,
    /// Further places given a hard link (or a copy) of one.
    pub linked: usize,
    pub batch: Option<i64>,
}

/// What dropping `paths` would do; `progress` as each file is read.
pub fn plan(
    dir: &Path,
    home: &Home,
    env: &Env,
    paths: &[PathBuf],
    progress: &mut Progress,
) -> Result<ImportPlan, Error> {
    let (profiles, _) = load(dir)?;
    let slots = slots(&profiles, home, env);
    let places = places(&slots);
    let mut out = ImportPlan::default();
    let sets = sets(&places);
    let (found, skipped) = super::read::read(paths, progress);
    out.skipped = skipped;
    // Each zip's members, for a BIOS zip matched by what it holds.
    let mut members_of: BTreeMap<SourceId, Vec<(String, crate::hash::Digest)>> = BTreeMap::new();
    for (id, d, _) in &found {
        if let Some(parent) = id.parent() {
            members_of.entry(parent).or_default().push((id.name(), d.clone()));
        }
    }
    // The Switch firmware in the drop: one version, into each emulator's
    // `registered/` folder holding no other.
    let (firmware, others) = super::switch::firmware(&found.iter().map(|f| &f.0).collect::<Vec<_>>());
    for c in others {
        out.skipped
            .push((c, "another firmware version: drop one at a time".into()));
    }
    let registered: Vec<(PathBuf, &Place)> = places
        .iter()
        .filter(|(d, p)| p.reqs.iter().any(|f| f.directory) && !super::switch::other_version(d, &firmware))
        .map(|(d, p)| (d.clone(), p))
        .collect();
    let mut rows = Vec::new();
    for (id, d, format) in found {
        let name = id.name();
        let mut matched = Match::Unknown;
        let whole = is_zip(&name);
        if firmware.contains(&name) || format.is_some() {
            let hits: Vec<(PathBuf, &Place)> = match format {
                Some(k) => places
                    .iter()
                    .filter(|(_, p)| p.reqs.iter().any(|f| f.name.eq_ignore_ascii_case(k.name())))
                    .map(|(pl, p)| (pl.clone(), p))
                    .collect(),
                None => registered
                    .iter()
                    .map(|(dir, p)| (super::switch::firmware_file(dir, &name), *p))
                    .collect(),
            };
            let matched = if hits.is_empty() {
                Match::Unknown
            } else {
                Match::Format
            };
            rows.push((id, d, matched, hits));
            continue;
        }
        let mut hits: Vec<(&PathBuf, &Place)> = if whole {
            // A zip is a BIOS file only as a set: every member a place's
            // zip should hold is in it, by contents (its name aside).
            let members = members_of.get(&id).map_or(&[][..], Vec::as_slice);
            places
                .iter()
                .filter(|(_, p)| {
                    p.reqs.iter().any(|f| {
                        !f.contents.is_empty() && f.contents.iter().all(|m| super::members::holds(members, m))
                    })
                })
                .collect()
        } else {
            places
                .iter()
                .filter(|(_, p)| p.reqs.iter().any(|f| f.accepts(&d)))
                .collect()
        };
        if whole && hits.is_empty() && !sets.contains(&name.to_ascii_lowercase()) {
            continue; // an ordinary zip: its members are what count
        }
        if hits.is_empty() {
            hits = super::fit::narrow(&id, paths, &home.bios(), named(&places, &name), |p| &p.used_by);
            let vouched = vouched(&hits, &name, &d);
            if !vouched.is_empty() {
                (hits, matched) = (vouched, Match::Accepted);
            } else if !hits.is_empty() {
                matched = Match::NameOnly;
            }
        } else {
            // A dump another emulator's hash vouches for also fills a place
            // of its name that lists no hash (Gearcoleco's colecovision.rom).
            // Only for a system it is already accepted for (3DS keys never
            // fill Cemu's `keys.txt`).
            let systems: Vec<&str> = hits.iter().flat_map(|(_, p)| p.systems.iter().copied()).collect();
            let more: Vec<_> = places
                .iter()
                .filter(|(pl, p)| {
                    !hits.iter().any(|(h, _)| h == pl)
                        && p.systems.iter().any(|s| systems.contains(s))
                        && p.reqs.iter().any(|f| {
                            !f.hashed()
                                && f.size.is_none_or(|s| s == d.size)
                                && f.name.eq_ignore_ascii_case(&name)
                        })
                })
                .collect();
            hits.extend(more);
            matched = Match::Accepted;
        }
        let hits = hits.into_iter().map(|(pl, p)| (pl.clone(), p)).collect();
        rows.push((id, d, matched, hits));
    }
    // What is at each place now, and which accepted file fills an empty
    // one: one of the place's own name first (`CM32L_CONTROL.ROM` over a
    // `CM32LN_CONTROL.ROM` that DOSBox also accepts there), else the first.
    let there: BTreeMap<&PathBuf, Option<crate::hash::Digest>> = rows
        .iter()
        .flat_map(|r: &(SourceId, crate::hash::Digest, Match, Vec<(PathBuf, &Place)>)| &r.3)
        .map(|(place, _)| place)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|place| (place, digest(place)))
        .collect();
    let mut claim: BTreeMap<&PathBuf, usize> = BTreeMap::new();
    for own_name in [true, false] {
        for (i, (id, _, matched, hits)) in rows.iter().enumerate() {
            for (place, _) in hits.iter().filter(|_| matched.placed()) {
                let named = place
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&id.name()));
                if named == own_name && there[place].is_none() {
                    claim.entry(place).or_insert(i);
                }
            }
        }
    }
    let there: BTreeMap<PathBuf, Option<crate::hash::Digest>> =
        there.into_iter().map(|(p, d)| (p.clone(), d)).collect();
    let claim: BTreeMap<PathBuf, usize> = claim.into_iter().map(|(p, i)| (p.clone(), i)).collect();
    for (i, (id, d, matched, hits)) in rows.into_iter().enumerate() {
        let name = id.name();
        let targets = hits
            .into_iter()
            .map(|(place, p)| {
                let state = match &there[&place] {
                    Some(t) if t.sha1 == d.sha1 => TargetState::AlreadyThere,
                    Some(_) => TargetState::Taken,
                    // An accepted file fills it, even when this one is only
                    // name-only (Cemu's `keys.txt` at Azahar's place).
                    None if claim.get(&place).is_some_and(|c| *c != i) => TargetState::Claimed,
                    None => TargetState::New,
                };
                if matched.placed() && state == TargetState::New {
                    out.new_places += 1;
                }
                ImportTarget {
                    place,
                    used_by: p.used_by.clone(),
                    systems: p.systems.clone(),
                    state,
                }
            })
            .collect::<Vec<_>>();
        let systems = in_table_order(targets.iter().flat_map(|t| &t.systems));
        out.files.push(ImportFile {
            shown: id.shown(),
            source: id,
            name,
            size: d.size,
            sha1: d.sha1,
            matched,
            targets,
            systems,
        });
    }
    Ok(out)
}
