use std::path::PathBuf;

use super::*;
use crate::cleanup::{Item, Part};
use crate::firmware::{BiosNeed, EmulatorFirmware, FileState, State, SystemFirmware};

fn platform(system: &str) -> PlatformCount {
    PlatformCount {
        system: system.into(),
        name: system.into(),
        short: system.into(),
        manufacturer: String::new(),
        games: 2,
        verified: 1,
    }
}

fn emulator(installed: bool, profiled: bool, ready: bool, required: bool) -> EmulatorFirmware {
    EmulatorFirmware {
        name: "e".into(),
        label: "Emu".into(),
        installed,
        profiled,
        files: vec![FileState {
            name: "bios.bin".into(),
            place: PathBuf::from("/b/bios.bin"),
            required,
            hle: false,
            archive: false,
            regions: vec![],
            only_for: None,
            state: if ready { State::Accepted } else { State::Missing },
            missing: vec![],
        }],
        ready,
        regions: vec![],
    }
}

fn system(key: &'static str, emulators: Vec<EmulatorFirmware>) -> SystemFirmware {
    SystemFirmware {
        key,
        name: key,
        short: key.into(),
        emulators,
    }
}

#[test]
fn each_platform_has_its_bios_state() {
    let report = FirmwareReport {
        generated_at: String::new(),
        bios_dir: PathBuf::new(),
        systems: vec![
            system(
                "ready",
                vec![
                    emulator(false, true, false, true),
                    emulator(true, true, true, true),
                ],
            ),
            system("missing", vec![emulator(true, true, false, true)]),
            system("optional", vec![emulator(true, true, true, false)]),
            system("uninstalled", vec![emulator(false, true, false, true)]),
            system("unlisted", vec![emulator(true, false, true, true)]),
        ],
        needs: vec![BiosNeed {
            system: "missing",
            emulator: "Emu".into(),
        }],
    };
    let keys = ["ready", "missing", "optional", "uninstalled", "unlisted", "plain"];
    let platforms: Vec<PlatformCount> = keys.iter().map(|k| platform(k)).collect();
    let split = bios_split(&platforms, &report);
    let states: Vec<BiosState> = split.iter().map(|p| p.state).collect();
    assert_eq!(
        states,
        [
            BiosState::Ready,
            BiosState::Missing,
            BiosState::NotNeeded,
            BiosState::NoEmulator,
            BiosState::Unknown,
            BiosState::NotNeeded,
        ]
    );
    assert_eq!(
        split[0].emulator.as_deref(),
        Some("Emu"),
        "the first installed one"
    );
    assert_eq!(split[3].emulator, None);
}

fn item(format: Format, sizes: &[u64], existing: bool) -> Item {
    Item {
        row_id: "r".into(),
        title: "t".into(),
        system: "s".into(),
        format,
        target: PathBuf::new(),
        sidecar: None,
        parts: sizes
            .iter()
            .map(|&size| Part {
                name: "p".into(),
                path: PathBuf::new(),
                member: String::new(),
                size,
                sha1: String::new(),
            })
            .collect(),
        trash: vec![],
        kept: vec![],
        copies: vec![],
        sheet: None,
        existing,
        folder: None,
        code: None,
    }
}

#[test]
fn conversions_by_format() {
    let plan = CleanupPlan {
        items: vec![
            item(Format::ChdCd, &[100, 200], false),
            item(Format::Rvz, &[1000], false),
            item(Format::ChdCd, &[50], false),
            item(Format::ChdDvd, &[5000], true),
        ],
        skipped: vec![("Wii game".into(), "needs the Wii common key".into())],
        ..CleanupPlan::default()
    };
    let c = conversions(&plan);
    assert_eq!((c.games, c.bytes, c.skipped), (3, 1350, 1));
    assert_eq!(
        c.kinds[0],
        ConvertKind {
            format: Format::Rvz,
            games: 1,
            bytes: 1000
        },
        "largest first"
    );
    assert_eq!(
        c.kinds[1],
        ConvertKind {
            format: Format::ChdCd,
            games: 2,
            bytes: 350
        }
    );
    assert_eq!(c.kinds.len(), 2, "a game already in place is not counted");
}
