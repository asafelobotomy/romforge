//! Tauri shell over romforge-core. Every command is a call into the core.
//! Those that touch the database, files or the network run on a blocking
//! thread; the few left synchronous only read memory (`job_cancel`...).
//! Commands that only read use a second connection, so they go on while a
//! scan or download writes (SQLite's WAL); reads that wait on the network
//! open their own (`db::read_net`). [`ArtPool`]'s threads answer `art://`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod cheevos;
mod cleanup;
mod companion;
mod dashboard;
mod dats;
mod db;
mod emulators;
mod enrich;
mod firmware;
mod framegen;
mod home;
mod hotkeys;
mod jobs;
mod library;
mod manual;
mod marks;
mod music;
mod overlay;
mod patch;
mod play;
mod saves;
mod scan;
mod search;
mod settings;
mod start;
mod steam;
mod themes;
mod tray;
mod uq_osk;
mod uq_search;
mod uq_tokens;

use std::sync::{Arc, Mutex, RwLock};

use romforge_core::Library;

use crate::art::{ArtPool, ArtRoots, serve_art};
use crate::db::{Db, db_path};

fn main() {
    // A crash leaves a record that uQ lists on Settings › Problems.
    romforge_core::uq_diag::install_panic_hook("romforge");
    // lsfg-vk is for the games, never romforge's own windows.
    romforge_core::framegen::keep_out();
    // In a Flatpak, use the host's folders, shared with the AUR install.
    romforge_core::host::adopt_host_dirs();
    start::answer_version_or_help();
    // Steam's Game Mode (gamescope): GTK draws nothing on gamescope's own
    // Wayland socket, so the window goes on its Xwayland.
    romforge_core::gamescope::use_its_x11();
    let context = tauri::generate_context!();
    // `--overlay`: only the radial menu's overlay, for a game uQ's launcher
    // provider started (`companion.rs`); no library, no main window.
    if let Some(overlay) = companion::from_args(std::env::args().skip(1)) {
        companion::run(context, overlay);
        return;
    }
    let path = db_path();
    // A library that can't open is said in a dialog, then romforge ends
    // (`setup`); meanwhile empty ones in memory stand in.
    let opened = Library::open(&path).and_then(|w| Ok((w, Library::open(&path)?)));
    let (write, read, failed) = match opened {
        Ok((w, r)) => (w, r, None),
        Err(e) => {
            let stand_in = || Library::open_in_memory().expect("a library in memory");
            let why = format!("romforge couldn't open its library {}:\n\n{e}", path.display());
            eprintln!("romforge: [ROMFORGE-001] {why}");
            (stand_in(), stand_in(), Some(why))
        }
    };
    let db = Db {
        write: Arc::new(Mutex::new(write)),
        read: Arc::new(Mutex::new(read)),
        detached: Arc::new(RwLock::new(())),
    };
    let pool = ArtPool::new();
    let roots = {
        let lib = db.read.lock().unwrap_or_else(|e| e.into_inner());
        themes::set_dir(&lib);
        music::set_dir(lib.settings().ok().and_then(|s| s.music_dir));
        // The unpack cache's copies Settings says go (its own thread).
        if let Ok(keep) = lib.settings().map(|s| s.unpack_cache_keep()) {
            std::thread::spawn(move || {
                let root = romforge_core::cleanup::cache_root();
                if let Err(e) = romforge_core::cleanup::sweep_cache_in(&root, keep) {
                    eprintln!("romforge: [ROMFORGE-009] unpack cache: {e}");
                }
            });
        }
        ArtRoots(Arc::new(RwLock::new(ArtRoots::of(&lib))))
    };
    tauri::Builder::default()
        // First: a second start (the menu, a desktop launcher, while romforge
        // sits in the tray) brings this window forward and exits, instead of
        // a second library writer and a second tray icon.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            tray::show_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("art", {
            let (roots, pool) = (roots.clone(), pool.clone());
            move |_ctx, request, responder| {
                let roots = roots.0.read().unwrap_or_else(|e| e.into_inner()).clone();
                let path = request.uri().path().to_owned();
                let query = request.uri().query().map(str::to_owned);
                pool.run(move || responder.respond(serve_art(&roots, &path, query.as_deref())));
            }
        })
        .register_asynchronous_uri_scheme_protocol("theme", {
            let pool = pool.clone();
            move |_ctx, request, responder| {
                let path = request.uri().path().to_owned();
                pool.run(move || responder.respond(themes::serve(&path)));
            }
        })
        .register_asynchronous_uri_scheme_protocol("music", move |_ctx, request, responder| {
            pool.run(move || responder.respond(music::serve(&request)));
        })
        // Closing romforge while a game plays asks first, then stops the game
        // (it saves) and keeps its play time; closing the main window quits
        // romforge whole (the hidden hotkey ring would keep it running).
        .on_window_event(|window, event| {
            use tauri::Manager;
            if window.label() != "main" {
                return;
            }
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } if play::game_running(window.app_handle()) => {
                    api.prevent_close();
                    play::ask_to_quit(window.app_handle());
                }
                tauri::WindowEvent::Destroyed => window.app_handle().exit(0),
                _ => {}
            }
        })
        .manage(db)
        .manage(roots)
        .manage(play::Now::default())
        .manage(jobs::Jobs::default())
        .manage(hotkeys::Watcher::default())
        .manage(companion::Companion::default())
        .manage(start::start_options(std::env::args().skip(1)))
        // Game pads, heard even while an emulator has the focus: "pad"
        // events for the page (no pads, or no access: the app works without).
        .setup(move |app| {
            if let Some(why) = failed {
                use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                let handle = app.handle().clone();
                app.dialog()
                    .message(why)
                    .title("romforge")
                    .kind(MessageDialogKind::Error)
                    .show(move |_| handle.exit(1));
                return Ok(());
            }
            // uQ's theme, when romforge runs on uQ.
            uq_tokens::watch(app.handle());
            // An added uQ search follows a new romforge (a new AppImage
            // carries a new provider); it never adds on its own.
            std::thread::spawn(|| {
                if let Err(e) = romforge_core::uq::user_provider::refresh() {
                    eprintln!("romforge: [ROMFORGE-007] uQ search: {e}");
                }
            });
            let handle = app.handle().clone();
            let listening = romforge_core::controller::listen(move |e| {
                // Raw buttons, the stick and time are for the hotkeys; the
                // page gets the actions and pads coming and going.
                use romforge_core::controller::PadEvent;
                match e {
                    PadEvent::Button { .. } | PadEvent::Stick { .. } | PadEvent::Tick => {
                        hotkeys::pad(&handle, &e)
                    }
                    // A pad going lets go of what it held, then the page hears.
                    PadEvent::Disconnected { .. } => {
                        hotkeys::pad(&handle, &e);
                        let _ = tauri::Emitter::emit(&handle, "pad", &e);
                    }
                    _ => {
                        let _ = tauri::Emitter::emit(&handle, "pad", &e);
                    }
                }
            });
            if let Err(e) = listening {
                eprintln!("romforge: [ROMFORGE-003] {e}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            uq_tokens::uq_tokens,
            uq_osk::uq_osk_state,
            uq_osk::uq_osk_show,
            library::summary,
            library::dat_games,
            dats::download_dats,
            dats::has_dats,
            dats::recognised_systems,
            dats::recognise_folder,
            dats::unused_dat_systems,
            dats::remove_dats_of,
            dats::import_dat_files,
            dats::nointro_status,
            dats::disc_extras,
            dats::apply_disc_extras,
            dats::mame_dat,
            dats::extdb_list,
            dats::extdb_download,
            dats::extdb_remove,
            cleanup::organize_plan,
            cleanup::organize_apply,
            cleanup::organize_undo,
            cleanup::organize_batches,
            cleanup::cleanup_plan,
            cleanup::cleanup_apply,
            cleanup::cleanup_undo,
            cleanup::cleanup_batches,
            cleanup::trash_contents,
            dashboard::dashboard,
            dashboard::news_feeds,
            dashboard::set_news_feeds,
            dashboard::news,
            dashboard::dashboard_layout,
            dashboard::set_dashboard_layout,
            cleanup::empty_trash,
            cleanup::scummvm_cached,
            cleanup::scummvm_unpack,
            patch::patch_plan,
            patch::patch_apply,
            patch::patches_beside,
            enrich::art_choices,
            enrich::choose_art,
            scan::scan_folder,
            scan::scan_preview,
            enrich::platform_icons,
            enrich::platform_logo,
            scan::can_refresh,
            cleanup::convert_plan,
            cleanup::convert_apply,
            home::home_info,
            home::home_create,
            home::home_move,
            enrich::enrich,
            play::launch,
            manual::guides,
            manual::add_guide,
            manual::guide_offers,
            manual::download_guide,
            manual::remove_guide,
            manual::set_guide_place,
            manual::manual_info,
            manual::manual_lookup,
            manual::add_manual,
            manual::download_manual,
            manual::manual_offers,
            manual::download_manual_offer,
            manual::remove_manual,
            manual::set_manual_page,
            manual::manual_marks,
            manual::add_manual_mark,
            manual::edit_manual_mark,
            manual::remove_manual_mark,
            manual::manual_ocr,
            manual::save_manual_ocr,
            manual::manual_ocr_texts,
            manual::ocr_languages,
            manual::ocr_download,
            play::stop_game,
            play::now_playing,
            library::library_view,
            library::game_detail,
            scan::refresh,
            emulators::get_emulator_settings,
            firmware::firmware_report,
            firmware::firmware_needs,
            firmware::firmware_found,
            firmware::firmware_in_library,
            firmware::firmware_download,
            firmware::firmware_import_plan,
            firmware::firmware_import,
            firmware::firmware_undo,
            firmware::install_ps3_firmware,
            cheevos::cheevos_overview,
            cheevos::cheevos_sign_in,
            cheevos::cheevos_sign_out,
            cheevos::cheevos_set_options,
            cheevos::cheevos_sync,
            cheevos::cheevos_game,
            cheevos::cheevos_recent,
            cheevos::cheevos_picture,
            cheevos::cheevos_for_game,
            cheevos::cheevos_refresh_guides,
            cheevos::cheevos_guide_page,
            cheevos::cheevos_guide_picture,
            cheevos::cheevos_save_guide,
            emulators::install_cia,
            emulators::save_emulator_settings,
            emulators::user_emulators,
            emulators::add_emulator,
            emulators::remove_emulator,
            emulators::import_emulator_setup,
            emulators::undo_emulator_setup,
            emulators::raw_settings,
            emulators::edit_raw_settings,
            emulators::undo_raw_settings,
            emulators::mame_write_defaults,
            emulators::game_settings,
            emulators::set_game_settings,
            framegen::framegen_view,
            framegen::set_framegen,
            framegen::install_framegen,
            emulators::move_data_plan,
            emulators::install_appimage,
            emulators::install_plan,
            emulators::emulator_catalog,
            emulators::emulator_versions,
            emulators::install_all,
            emulators::move_data,
            emulators::undo_move_data,
            emulators::gather_saves_plan,
            emulators::gather_saves,
            emulators::undo_gather_saves,
            emulators::backup_saves,
            emulators::save_backups,
            saves::saves_page,
            saves::game_saves,
            saves::merge_states_plan,
            saves::merge_states,
            saves::undo_merge_states,
            saves::console_saves,
            saves::save_edit_plan,
            saves::save_edit,
            saves::undo_save_edit,
            saves::export_save,
            emulators::restore_save,
            emulators::undo_restore_save,
            emulators::emulator_cores,
            emulators::download_core,
            emulators::download_all_cores,
            emulators::remove_core,
            emulators::install_emulator,
            settings::get_settings,
            settings::save_settings,
            settings::threats,
            settings::threat_action,
            settings::set_fs_details,
            settings::set_fs_bookshelf,
            settings::settings_info,
            settings::reset_preview,
            settings::reset_romforge,
            dats::scummvm_list,
            dats::scummvm_name,
            search::search_queue,
            search::search_accept,
            search::search_auto,
            search::search_find,
            search::search_preview,
            search::search_apply,
            search::search_fetch,
            jobs::job_cancel,
            tray::tuck_away,
            hotkeys::hotkeys_view,
            companion::overlay_emulator,
            themes::themes_view,
            themes::theme_set,
            themes::theme_stamp,
            themes::themes_folder,
            themes::themes_available,
            marks::marks,
            marks::set_favourite,
            marks::game_emulator,
            marks::set_game_emulator,
            marks::platform_emulators,
            marks::set_platform_emulator,
            marks::play_choice,
            marks::always_run,
            marks::set_always_run,
            music::music_tracks,
            steam::steam_status,
            steam::steam_plan,
            steam::steam_add,
            steam::steam_remove,
            uq_search::uq_search_status,
            uq_search::uq_search_add,
            uq_search::uq_search_remove,
            themes::theme_install,
            themes::theme_remove,
            themes::theme_preview,
            start::start_options_now,
            start::quit,
            search::forget_identity,
            library::all_systems
        ])
        .run(context)
        .expect("error while running romforge");
}
