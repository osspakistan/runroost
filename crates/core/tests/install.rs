use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use backhand::{FilesystemWriter, NodeHeader};
use runroost_core::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

/// A bare 64-byte ELF header followed by a squashfs image.
fn fake_appimage(dir: &Path, file: &str, machine: u16, version: &str) -> PathBuf {
    let mut fs = FilesystemWriter::default();
    let h = NodeHeader::new(0o755, 0, 0, 0);
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Demo App\nExec=AppRun %F\nIcon=demo\n\
         Categories=Utility;\nX-AppImage-Version={version}\n"
    );
    fs.push_file(Cursor::new(desktop.into_bytes()), "demo.desktop", h)
        .unwrap();
    fs.push_file(Cursor::new(PNG.to_vec()), "demo.png", h)
        .unwrap();
    fs.push_symlink("demo.png", ".DirIcon", h).unwrap();
    let mut image = Cursor::new(Vec::new());
    fs.write(&mut image).unwrap();

    let mut elf = [0u8; 64];
    elf[..8].copy_from_slice(b"\x7fELF\x02\x01\x01\0");
    elf[0x12..0x14].copy_from_slice(&machine.to_le_bytes());
    elf[0x28..0x30].copy_from_slice(&64u64.to_le_bytes()); // e_shoff
    let path = dir.join(file);
    let mut out = fs::File::create(&path).unwrap();
    out.write_all(&elf).unwrap();
    out.write_all(&image.into_inner()).unwrap();
    path
}

fn host_machine() -> u16 {
    if cfg!(target_arch = "aarch64") {
        0xb7
    } else {
        0x3e
    }
}

fn layout(root: &Path) -> Layout {
    Layout {
        apps: root.join("Applications"),
        entries: root.join("applications"),
        icons: root.join("icons"),
    }
}

#[test]
fn inspect_install_update_uninstall() {
    let tmp = tempfile::tempdir().unwrap();
    let layout = layout(tmp.path());
    let source = fake_appimage(tmp.path(), "demo.AppImage", host_machine(), "1.0");

    let app = inspect(&source).unwrap();
    assert_eq!(app.name, "Demo App");
    assert_eq!(app.version.as_deref(), Some("1.0"));
    assert_eq!(app.icon.as_ref().unwrap().data, PNG);

    let done = install(&app, &layout).unwrap();
    assert!(!done.replaced);
    assert_eq!(done.app.id, "demo-app");
    let mode = fs::metadata(&done.app.path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(
        fs::read(&done.app.path).unwrap(),
        fs::read(&source).unwrap()
    );

    let newer = fake_appimage(tmp.path(), "demo2.AppImage", host_machine(), "2.0");
    let done = install(&inspect(&newer).unwrap(), &layout).unwrap();
    assert!(done.replaced);
    assert_eq!(list(&layout).unwrap()[0].version.as_deref(), Some("2.0"));

    uninstall("demo-app", &layout).unwrap();
    assert!(list(&layout).unwrap().is_empty());
    for dir in [&layout.apps, &layout.entries, &layout.icons] {
        let left: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "mimeinfo.cache")
            .collect();
        assert!(left.is_empty(), "{left:?} left in {}", dir.display());
    }
    assert!(source.exists(), "the original file is left alone");
}

#[test]
fn refuses_to_overwrite_a_file_it_did_not_install() {
    let tmp = tempfile::tempdir().unwrap();
    let layout = layout(tmp.path());
    let source = fake_appimage(tmp.path(), "demo.AppImage", host_machine(), "1.0");
    fs::create_dir_all(&layout.apps).unwrap();
    fs::write(layout.apps.join("demo-app.AppImage"), "mine").unwrap();

    let result = install(&inspect(&source).unwrap(), &layout);
    assert!(matches!(result, Err(Error::Conflict(_))));
    assert_eq!(
        fs::read(layout.apps.join("demo-app.AppImage")).unwrap(),
        b"mine"
    );
}

#[test]
fn rejects_other_files_and_other_cpus() {
    let tmp = tempfile::tempdir().unwrap();
    let text = tmp.path().join("notes.AppImage");
    fs::write(&text, "hello").unwrap();
    assert!(matches!(inspect(&text), Err(Error::NotAppImage(_))));

    let foreign = fake_appimage(tmp.path(), "other.AppImage", 0xf3, "1.0");
    let result = install(&inspect(&foreign).unwrap(), &layout(tmp.path()));
    assert!(matches!(result, Err(Error::WrongArch { .. })));
}

#[test]
fn uninstall_rejects_ids_that_are_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let result = uninstall("../../etc/passwd", &layout(tmp.path()));
    assert!(matches!(result, Err(Error::NotInstalled(_))));
}
