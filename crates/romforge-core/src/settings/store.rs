use super::*;

pub fn load(conn: &Connection) -> Result<Settings, Error> {
    let get = |k: &str| row::get(conn, k);
    Ok(Settings {
        source_dir: get(key::SOURCE_DIR)?.map(PathBuf::from),
        library_dir: get(key::LIBRARY_DIR)?.map(PathBuf::from),
        keep_originals: get(key::KEEP_ORIGINALS)?.as_deref() == Some("1"),
        in_place: get(key::IN_PLACE)?.as_deref() == Some("1"),
        staging_dir: get(key::STAGING_DIR)?.map(PathBuf::from),
        bios_leave_in_place: get(key::BIOS_LEAVE_IN_PLACE)?.as_deref() != Some("0"),
        keys: Keys {
            screenscraper_dev_id: get(key::SCREENSCRAPER_DEV_ID)?,
            screenscraper_dev_password: get(key::SCREENSCRAPER_DEV_PASSWORD)?,
            screenscraper_user: get(key::SCREENSCRAPER_USER)?,
            screenscraper_password: get(key::SCREENSCRAPER_PASSWORD)?,
            steamgriddb_key: get(key::STEAMGRIDDB_KEY)?,
            igdb_client_id: get(key::IGDB_CLIENT_ID)?,
            igdb_client_secret: get(key::IGDB_CLIENT_SECRET)?,
        },
        show_empty_media: get(key::SHOW_EMPTY_MEDIA)?.as_deref() == Some("1"),
        video_snaps: get(key::VIDEO_SNAPS)?.as_deref() == Some("1"),
        // Absent means on (the default); only "0" turns flags off.
        region_flags: get(key::REGION_FLAGS)?.as_deref() != Some("0"),
        scan_downloads: get(key::SCAN_DOWNLOADS)?.as_deref() == Some("1"),
        scan_imports: get(key::SCAN_IMPORTS)?.unwrap_or_else(default_scan_imports),
        show_missing_versions: get(key::SHOW_MISSING_VERSIONS)?.as_deref() == Some("1"),
        auto_identify: get(key::AUTO_IDENTIFY)?.as_deref() == Some("1"),
        arcade_first: get(key::ARCADE_FIRST)?.unwrap_or_default(),
        platform_icons: get(key::PLATFORM_ICONS)?.unwrap_or_default(),
        language: get(key::LANGUAGE)?.unwrap_or_default(),
        threads: get(key::THREADS)?.and_then(|v| v.parse().ok()).unwrap_or(0),
        list_age_days: get(key::LIST_AGE_DAYS)?
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(default_list_age),
        save_copies: get(key::SAVE_COPIES)?
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(crate::saves::backup::default_keep),
        while_playing: get(key::WHILE_PLAYING)?.unwrap_or_else(default_while_playing),
        start_fullscreen: get(key::START_FULLSCREEN)?.as_deref() == Some("1"),
        attract_minutes: get(key::ATTRACT_MINUTES)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        screensaver_minutes: get(key::SCREENSAVER_MINUTES)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        music_dir: get(key::MUSIC_DIR)?.map(PathBuf::from),
        music_volume: get(key::MUSIC_VOLUME)?
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(default_volume),
        music_shuffle: get(key::MUSIC_SHUFFLE)?.as_deref() != Some("0"),
        fs_details: details::load(conn)?,
        fs_bookshelf: bookshelf::load(conn)?,
        unpack_cache: get(key::UNPACK_CACHE)?.unwrap_or_else(default_unpack_cache),
        unpack_cache_days: get(key::UNPACK_CACHE_DAYS)?
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(default_list_age),
        regions: get(key::REGIONS)?
            .map(|v| {
                v.split(',')
                    .map(|r| r.trim().to_owned())
                    .filter(|r| !r.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// Validate and store. Returns what was stored (absolute paths).
pub fn save(conn: &mut Connection, s: &Settings) -> Result<Settings, Error> {
    save_in(conn, s, false)
}

/// [`save`] for a library with a RomForge folder (`home`) or without:
/// imported games go to that folder, so "keep originals" needs no Library
/// folder there.
pub fn save_in(conn: &mut Connection, s: &Settings, home: bool) -> Result<Settings, Error> {
    let stored = load(conn)?;
    let s = if home && s.keep_originals {
        Settings {
            keep_originals: false,
            ..s.clone()
        }
        .validated_beside(Some(&stored))
        .map(|v| Settings {
            keep_originals: true,
            ..v
        })?
    } else {
        s.validated_beside(Some(&stored))?
    };
    let tx = conn.transaction()?;
    {
        let mut put = tx.prepare(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )?;
        let mut del = tx.prepare("DELETE FROM settings WHERE key = ?1")?;
        let path = |p: &Option<PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned());
        for (key, value) in [
            (key::SOURCE_DIR, path(&s.source_dir)),
            (key::LIBRARY_DIR, path(&s.library_dir)),
            (key::STAGING_DIR, path(&s.staging_dir)),
            (key::KEEP_ORIGINALS, flag(s.keep_originals)),
            (key::IN_PLACE, flag(s.in_place)),
            (key::BIOS_LEAVE_IN_PLACE, flag(s.bios_leave_in_place)),
            (key::SHOW_EMPTY_MEDIA, flag(s.show_empty_media)),
            (key::VIDEO_SNAPS, flag(s.video_snaps)),
            (key::REGION_FLAGS, flag(s.region_flags)),
            (key::SCAN_DOWNLOADS, flag(s.scan_downloads)),
            (key::SCAN_IMPORTS, Some(s.scan_imports.clone())),
            (key::SHOW_MISSING_VERSIONS, flag(s.show_missing_versions)),
            (key::AUTO_IDENTIFY, flag(s.auto_identify)),
            (
                key::ARCADE_FIRST,
                Some(s.arcade_first.clone()).filter(|k| !k.is_empty()),
            ),
            (key::REGIONS, Some(s.regions.join(", ")).filter(|r| !r.is_empty())),
            (key::LANGUAGE, Some(s.language.clone()).filter(|l| !l.is_empty())),
            (
                key::THREADS,
                Some(s.threads).filter(|&n| n > 0).map(|n| n.to_string()),
            ),
            (key::LIST_AGE_DAYS, Some(s.list_age_days.to_string())),
            (key::SAVE_COPIES, Some(s.save_copies.to_string())),
            (key::WHILE_PLAYING, Some(s.while_playing.clone())),
            (key::START_FULLSCREEN, flag(s.start_fullscreen)),
            (key::ATTRACT_MINUTES, Some(s.attract_minutes.to_string())),
            (key::SCREENSAVER_MINUTES, Some(s.screensaver_minutes.to_string())),
            (key::MUSIC_DIR, path(&s.music_dir)),
            (key::MUSIC_VOLUME, Some(s.music_volume.min(100).to_string())),
            (key::MUSIC_SHUFFLE, flag(s.music_shuffle)),
            (key::UNPACK_CACHE, Some(s.unpack_cache.clone())),
            (key::UNPACK_CACHE_DAYS, Some(s.unpack_cache_days.to_string())),
            (key::FS_DETAILS, Some(details::row_value(&s.fs_details))),
            (
                key::FS_BOOKSHELF,
                serde_json::to_string(&s.fs_bookshelf.cleaned()).ok(),
            ),
            (
                key::PLATFORM_ICONS,
                Some(s.platform_icons.clone()).filter(|t| !t.is_empty()),
            ),
            // The logo picker is gone (2026-10-19): its old value goes.
            (key::LOGO, None),
        ]
        .into_iter()
        .chain(s.keys.fields())
        {
            match value {
                Some(v) => put.execute(params![key, v])?,
                None => del.execute([key])?,
            };
        }
    }
    tx.commit()?;
    Ok(s)
}

/// How a yes/no setting is kept.
fn flag(on: bool) -> Option<String> {
    Some(if on { "1" } else { "0" }.to_owned())
}
