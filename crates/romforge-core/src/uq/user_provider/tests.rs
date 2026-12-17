use super::*;

fn layout(root: &Path) -> Layout {
    Layout {
        data: root.join("data"),
        system_data: vec![root.join("usr/share")],
    }
}

fn fake_provider(root: &Path, body: &[u8]) -> Source {
    let p = root.join("src").join(BIN_NAME);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, body).unwrap();
    Source::plain(p)
}

/// An AppImage's kit in `root/AppDir`, and the AppImage file.
fn fake_kit(root: &Path, body: &[u8]) -> (PathBuf, PathBuf) {
    let appdir = root.join("AppDir");
    let kit = appdir.join(KIT);
    std::fs::create_dir_all(kit.join("lib")).unwrap();
    std::fs::write(kit.join(BIN_NAME), body).unwrap();
    std::fs::write(kit.join("lib").join(LOADER), b"loader").unwrap();
    std::fs::write(kit.join("lib/libudev.so.1"), b"udev").unwrap();
    let appimage = root.join("romforge-x86_64.AppImage");
    std::fs::write(&appimage, b"appimage").unwrap();
    (appdir, appimage)
}

#[test]
fn adds_three_files_and_removes_them_again() {
    let tmp = tempfile::tempdir().unwrap();
    let (l, src) = (layout(tmp.path()), fake_provider(tmp.path(), b"v1"));
    let st = status_in(&l, Some(&src));
    assert!(!st.added && !st.packaged && !st.stale);

    add_in(&l, &src).unwrap();
    let st = status_in(&l, Some(&src));
    assert!(st.added && !st.stale, "{st:?}");
    assert_eq!(std::fs::read(l.binary()).unwrap(), b"v1");
    let svc = std::fs::read_to_string(l.service_file()).unwrap();
    assert!(svc.starts_with(MARK), "{svc}");
    assert!(svc.contains(&format!("Exec={}\n", l.binary().display())), "{svc}");
    assert!(svc.contains("Name=org.romforge.Provider\n"));
    let prov = std::fs::read_to_string(l.provider_file()).unwrap();
    assert!(prov.contains("BusName=org.romforge.Provider\n") && prov.contains("Activatable=true\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(l.binary()).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }

    assert!(remove_in(&l).unwrap());
    assert!(!l.binary().exists() && !l.provider_file().exists() && !l.service_file().exists());
    assert!(
        !l.binary().parent().unwrap().exists(),
        "its empty folder goes too"
    );
    assert!(!remove_in(&l).unwrap(), "nothing left to remove");
}

#[test]
fn a_new_provider_is_copied_only_when_added() {
    let tmp = tempfile::tempdir().unwrap();
    let (l, src) = (layout(tmp.path()), fake_provider(tmp.path(), b"v1"));
    assert!(!refresh_in(&l, &src).unwrap(), "never adds on its own");
    assert!(!l.binary().exists());
    add_in(&l, &src).unwrap();
    assert!(!refresh_in(&l, &src).unwrap(), "same bytes: nothing to do");
    let src2 = fake_provider(tmp.path(), b"version two");
    assert!(status_in(&l, Some(&src2)).stale);
    assert!(refresh_in(&l, &src2).unwrap());
    assert_eq!(std::fs::read(l.binary()).unwrap(), b"version two");
}

#[test]
fn leaves_a_package_and_a_users_own_files_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let (l, src) = (layout(tmp.path()), fake_provider(tmp.path(), b"v1"));

    // A user's own file with that name is not romforge's to overwrite or remove.
    std::fs::create_dir_all(l.provider_file().parent().unwrap()).unwrap();
    std::fs::write(
        l.provider_file(),
        "[Launcher Provider]\nBusName=org.romforge.Provider\n",
    )
    .unwrap();
    assert!(add_in(&l, &src).unwrap_err().to_string().contains("yours"));
    assert!(!l.binary().exists(), "nothing written before the refusal");
    assert!(!remove_in(&l).unwrap());
    assert!(l.provider_file().is_file());
    std::fs::remove_file(l.provider_file()).unwrap();

    // A package's files mean there is nothing to add.
    let pkg = tmp.path().join("usr/share/uq/launcher/romforge.provider");
    std::fs::create_dir_all(pkg.parent().unwrap()).unwrap();
    std::fs::write(&pkg, "x").unwrap();
    assert!(status_in(&l, Some(&src)).packaged);
    assert!(add_in(&l, &src).unwrap_err().to_string().contains("package"));
}

#[test]
fn refuses_a_path_the_service_file_cannot_hold() {
    let tmp = tempfile::tempdir().unwrap();
    let src = fake_provider(tmp.path(), b"v1");
    let l = Layout {
        data: tmp.path().join("my data"),
        system_data: vec![],
    };
    assert!(add_in(&l, &src).unwrap_err().to_string().contains("space"));
    assert!(!l.data.exists(), "nothing written");
    assert!(add_in(&layout(tmp.path()), &Source::plain(tmp.path().join("missing"))).is_err());
}

#[test]
fn the_appimages_kit_is_found_before_a_provider_beside_the_program() {
    let tmp = tempfile::tempdir().unwrap();
    let plain = fake_provider(tmp.path(), b"beside");
    let (appdir, appimage) = fake_kit(tmp.path(), b"kit");
    let src = source_from(
        Some(appdir.clone()),
        Some(appimage.clone()),
        Some(plain.bin.clone()),
    )
    .unwrap();
    assert_eq!(src.bin, appdir.join(KIT).join(BIN_NAME));
    assert_eq!(src.lib, Some(appdir.join(KIT).join("lib")));
    assert_eq!(src.app, Some(appimage));
    // A kit without its loader is no kit; then the one beside the program.
    std::fs::remove_file(appdir.join(KIT).join("lib").join(LOADER)).unwrap();
    assert_eq!(
        source_from(Some(appdir), None, Some(plain.bin.clone())),
        Some(plain)
    );
    assert_eq!(source_from(None, None, Some(tmp.path().join("none"))), None);
}

#[test]
fn a_kit_runs_through_its_loader_and_follows_a_moved_appimage() {
    let tmp = tempfile::tempdir().unwrap();
    let l = layout(tmp.path());
    let (appdir, appimage) = fake_kit(tmp.path(), b"kit");
    let src = source_from(Some(appdir), Some(appimage.clone()), None).unwrap();
    add_in(&l, &src).unwrap();
    assert!(status_in(&l, Some(&src)).added && !status_in(&l, Some(&src)).stale);
    assert_eq!(std::fs::read(l.lib().join("libudev.so.1")).unwrap(), b"udev");
    let svc = std::fs::read_to_string(l.service_file()).unwrap();
    let want = format!(
        "Exec={} --library-path {} {} --app={}\n",
        l.lib().join(LOADER).display(),
        l.lib().display(),
        l.binary().display(),
        appimage.display()
    );
    assert!(svc.contains(&want), "{svc}");

    // The AppImage moved: the service file is rewritten at the next start.
    let moved = tmp.path().join("Apps/romforge.AppImage");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&appimage, &moved).unwrap();
    let src2 = Source {
        app: Some(moved.clone()),
        ..src.clone()
    };
    assert!(status_in(&l, Some(&src2)).stale);
    assert!(refresh_in(&l, &src2).unwrap());
    let svc = std::fs::read_to_string(l.service_file()).unwrap();
    assert!(svc.contains(&format!("--app={}\n", moved.display())), "{svc}");

    // An app path the line can't hold is left out, not refused.
    let spaced = Source {
        app: Some(tmp.path().join("my apps/r.AppImage")),
        ..src.clone()
    };
    add_in(&l, &spaced).unwrap();
    assert!(
        !std::fs::read_to_string(l.service_file())
            .unwrap()
            .contains("--app")
    );

    // Back to a plain provider: the kit's libraries go.
    let plain = fake_provider(tmp.path(), b"plain");
    add_in(&l, &plain).unwrap();
    assert!(!l.lib().exists());
    add_in(&l, &src).unwrap();
    assert!(remove_in(&l).unwrap());
    assert!(!l.lib().exists() && !l.binary().parent().unwrap().exists());
}
