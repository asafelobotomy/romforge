//! Signing in the emulators romforge starts, so every game played from
//! romforge counts. The keys were read from each emulator's source
//! (2026-12): where it keeps the user and the connect token, hardcore, its
//! unlock pop-ups and where they show, and its sounds.
//!
//! - RetroArch (`configuration.c`, `settings_def_cheevos_*.h`):
//!   `cheevos_enable`, `cheevos_username`, `cheevos_token` (with
//!   `cheevos_password` empty it signs in by token),
//!   `cheevos_hardcore_mode_enable`, `cheevos_visibility_unlock`,
//!   `cheevos_visibility_mastery`, `cheevos_unlock_sound_enable`,
//!   `cheevos_appearance_anchor` (0 to 5: top left, top centre, top right,
//!   bottom left, bottom centre, bottom right).
//! - DuckStation (`settings.cpp`, `achievements.cpp`): `[Cheevos]`
//!   `Enabled`, `Username`, `Token` (encrypted: [`super::token`]),
//!   `ChallengeMode`, `Notifications`, `SoundEffects`,
//!   `NotificationLocation` (`TopLeft` … `BottomRight`).
//! - PCSX2 2.x (`Pcsx2Config.cpp`, `Achievements.cpp`, `QtHost.cpp`):
//!   `PCSX2.ini` `[Achievements] Enabled`, `Username`, `ChallengeMode`,
//!   `Notifications`, `SoundEffects`, `NotificationPosition` (0 to 8, top
//!   left to bottom right in rows of three); the token in `inis/secrets.ini`
//!   `[Achievements] Token`.
//! - PPSSPP (`Config.cpp`, `RetroAchievements.cpp`, `NativeApp.cpp`):
//!   `ppsspp.ini` `[Achievements] AchievementsEnable`,
//!   `AchievementsUserName`, `AchievementsChallengeMode`,
//!   `AchievementsSoundEffects`, `AchievementsUnlockedPos` (0 bottom left,
//!   1 bottom centre, 2 bottom right, 3 top left, 4 top centre, 5 top
//!   right); the token alone in `PSP/SYSTEM/ppsspp_retroachievements.dat`.
//! - Dolphin (`AchievementSettings.cpp`): `Config/RetroAchievements.ini`
//!   `[Achievements] Enabled`, `Username`, `ApiToken`, `HardcoreEnabled`,
//!   `SoundFeedback`. Its pop-ups have no place to choose.
//! - Flycast (`option.cpp`): `emu.cfg` `[achievements] Enabled`,
//!   `UserName`, `Token`, `HardcoreMode`. Its pop-ups have no setting.
//!
//! The others romforge starts (mGBA, melonDS, Mednafen, Azahar, xemu,
//! RPCS3, Cemu, MAME, ScummVM, DOSBox) don't speak to RetroAchievements:
//! their games are tracked only through RetroArch.

use std::path::Path;

use super::{Position, Signin, token};
use crate::launch::{ConfigWrite, Format};

/// The emulators (settings names) that track achievements.
pub const TRACKING: &[&str] = &[
    "retroarch",
    "duckstation",
    "pcsx2",
    "ppsspp",
    "dolphin",
    "flycast",
];

/// Whether emulator `name` (its settings name) tracks achievements.
pub fn tracks(name: &str) -> bool {
    TRACKING.contains(&name)
}

impl Position {
    /// RetroArch's anchor, DuckStation's name, PCSX2's and PPSSPP's
    /// numbers.
    fn retroarch(self) -> u8 {
        self as u8
    }

    fn duckstation(self) -> &'static str {
        match self {
            Position::TopLeft => "TopLeft",
            Position::TopCenter => "TopCenter",
            Position::TopRight => "TopRight",
            Position::BottomLeft => "BottomLeft",
            Position::BottomCenter => "BottomCenter",
            Position::BottomRight => "BottomRight",
        }
    }

    fn pcsx2(self) -> u8 {
        match self {
            Position::TopLeft | Position::TopCenter | Position::TopRight => self as u8,
            _ => self as u8 + 3,
        }
    }

    fn ppsspp(self) -> u8 {
        (self as u8 + 3) % 6
    }
}

fn write(
    path: std::path::PathBuf,
    format: Format,
    keys: Vec<(&str, String)>,
    remove: &[&str],
) -> ConfigWrite {
    ConfigWrite {
        path,
        format,
        keys: keys.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        remove: remove.iter().map(|k| (*k).to_owned()).collect(),
    }
}

/// What `name` needs written in its config folder `dir` to sign in with
/// `s`, or, with `None`, to stop (signed out: the token goes). `machine`:
/// this machine's id, for DuckStation's token. Empty for an emulator that
/// doesn't track achievements.
pub fn writes(name: &str, dir: &Path, s: Option<&Signin>, machine: &[u8]) -> Vec<ConfigWrite> {
    let on = s.is_some();
    let o = s.map(|s| s.options.clone()).unwrap_or_default();
    let user = s.map_or(String::new(), |s| s.user.clone());
    let tok = s.map_or(String::new(), |s| s.token.clone());
    let b = |v: bool| v.to_string();
    let cap = |v: bool| if v { "True" } else { "False" }.to_owned();
    let pop = o.popups;
    match name {
        "retroarch" => vec![write(
            dir.join(crate::launch::files::RETROARCH),
            Format::RetroArch,
            vec![
                ("cheevos_enable", b(on)),
                ("cheevos_username", user),
                ("cheevos_token", tok),
                ("cheevos_password", String::new()),
                ("cheevos_hardcore_mode_enable", b(o.hardcore)),
                ("cheevos_visibility_unlock", b(pop)),
                ("cheevos_visibility_mastery", b(pop)),
                ("cheevos_unlock_sound_enable", b(o.sounds)),
                ("cheevos_appearance_anchor", o.position.retroarch().to_string()),
            ],
            &[],
        )],
        "duckstation" => {
            let mut keys = vec![
                ("[Cheevos]Enabled", b(on)),
                ("[Cheevos]ChallengeMode", b(o.hardcore)),
                ("[Cheevos]Notifications", b(pop)),
                ("[Cheevos]SoundEffects", b(o.sounds)),
                (
                    "[Cheevos]NotificationLocation",
                    o.position.duckstation().to_owned(),
                ),
            ];
            let mut remove: &[&str] = &["[Cheevos]Username", "[Cheevos]Token", "[Cheevos]LoginTimestamp"];
            if let Some(s) = s {
                keys.push(("[Cheevos]Username", user));
                keys.push(("[Cheevos]Token", token::duckstation(&s.token, &s.user, machine)));
                remove = &[];
            }
            vec![write(
                dir.join(crate::launch::files::DS),
                Format::Ini,
                keys,
                remove,
            )]
        }
        "pcsx2" => {
            let ini = dir.join(crate::launch::files::PCSX2);
            let secrets = ini.with_file_name("secrets.ini");
            vec![
                write(
                    ini,
                    Format::Ini,
                    vec![
                        ("[Achievements]Enabled", b(on)),
                        ("[Achievements]Username", user),
                        ("[Achievements]ChallengeMode", b(o.hardcore)),
                        ("[Achievements]Notifications", b(pop)),
                        ("[Achievements]SoundEffects", b(o.sounds)),
                        (
                            "[Achievements]NotificationPosition",
                            o.position.pcsx2().to_string(),
                        ),
                    ],
                    // An old PCSX2's token moves to secrets.ini by itself;
                    // romforge keeps it there only.
                    &["[Achievements]Token"],
                ),
                write(secrets, Format::Ini, vec![("[Achievements]Token", tok)], &[]),
            ]
        }
        "ppsspp" => {
            let ini = dir.join(crate::launch::files::PPSSPP);
            let secret = ini.with_file_name("ppsspp_retroachievements.dat");
            vec![
                write(
                    ini,
                    Format::Ini,
                    vec![
                        ("[Achievements]AchievementsEnable", cap(on)),
                        ("[Achievements]AchievementsUserName", user),
                        ("[Achievements]AchievementsChallengeMode", cap(o.hardcore)),
                        ("[Achievements]AchievementsSoundEffects", cap(o.sounds)),
                        (
                            "[Achievements]AchievementsUnlockedPos",
                            o.position.ppsspp().to_string(),
                        ),
                    ],
                    &[],
                ),
                write(secret, Format::Whole, vec![("token", tok)], &[]),
            ]
        }
        "dolphin" => vec![write(
            dir.join("Config/RetroAchievements.ini"),
            Format::Ini,
            vec![
                ("[Achievements]Enabled", cap(on)),
                ("[Achievements]Username", user),
                ("[Achievements]ApiToken", tok),
                ("[Achievements]HardcoreEnabled", cap(o.hardcore)),
                ("[Achievements]SoundFeedback", cap(o.sounds)),
            ],
            &[],
        )],
        "flycast" => {
            let yn = |v: bool| if v { "yes" } else { "no" }.to_owned();
            vec![write(
                dir.join(crate::launch::files::FLYCAST),
                Format::Ini,
                vec![
                    ("[achievements]Enabled", yn(on)),
                    ("[achievements]UserName", user),
                    ("[achievements]Token", tok),
                    ("[achievements]HardcoreMode", yn(o.hardcore)),
                ],
                &[],
            )]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
