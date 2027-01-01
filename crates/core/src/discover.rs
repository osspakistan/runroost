//! Finding AppImages that something other than Runroost installed: by hand, by
//! another tool, or by the app itself. They can be removed to the Trash.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::desktop::DesktopEntry;
use crate::install::{id_for, refresh_menu};
use crate::{AppImage, Error, Layout, Result, inspect, list};

/// Launcher scripts are small; anything bigger is not read.
const MAX_SCRIPT_BYTES: u64 = 64 * 1024;

/// Where to look.
#[derive(Debug, Clone)]
pub struct Scan {
    pub home: PathBuf,
    pub user_entries: PathBuf,
    pub system_entries: Vec<PathBuf>,
    /// Folders people keep installed AppImages in. Downloads is not one.
    pub folders: Vec<PathBuf>,
}

impl Scan {
    pub fn user() -> Result<Scan> {
        let layout = Layout::user()?;
        let home = layout.apps.parent().ok_or(Error::NoHome)?.to_path_buf();
        Ok(Scan {
            user_entries: layout.entries,
            system_entries: vec![
                "/usr/local/share/applications".into(),
                "/usr/share/applications".into(),
            ],
            folders: vec![layout.apps, home.join(".local/bin")],
            home,
        })
    }
}

#[derive(Debug, Clone)]
pub struct External {
    /// The name in the application menu, else the one inside the AppImage.
    pub name: String,
    pub version: Option<String>,
    /// The AppImage itself, with symlinks resolved.
    pub path: PathBuf,
    /// Symlinks to it in the scanned folders.
    pub links: Vec<PathBuf>,
    /// The user's menu entries that start it.
    pub entries: Vec<PathBuf>,
    /// An icon file path or theme icon name, from the menu entry.
    pub icon: Option<String>,
    /// Installed for all users, or outside the home folder: not removable.
    pub system: bool,
    /// The name inside the AppImage, which may differ from the menu's.
    product: String,
}

impl External {
    /// Everything removing this app moves to the Trash.
    pub fn files(&self) -> impl Iterator<Item = &PathBuf> {
        // The AppImage first: if it cannot be moved, nothing else changes.
        std::iter::once(&self.path)
            .chain(&self.links)
            .chain(&self.entries)
    }

    /// Whether `app` looks like another copy or version of this one.
    pub fn is_same_app(&self, app: &AppImage) -> bool {
        let id = id_for(&app.name);
        id_for(&self.name) == id || id_for(&self.product) == id
    }
}

#[derive(Default)]
struct Found {
    links: BTreeSet<PathBuf>,
    entries: BTreeSet<PathBuf>,
    /// Name and icon, and whether they came from an entry that points straight
    /// at the AppImage rather than through a script.
    label: Option<(bool, String, Option<String>)>,
    system: bool,
}

pub fn discover(scan: &Scan, layout: &Layout) -> Result<Vec<External>> {
    let managed: BTreeSet<PathBuf> = list(layout)?
        .into_iter()
        .filter_map(|app| app.path.canonicalize().ok())
        .collect();
    let home = scan
        .home
        .canonicalize()
        .unwrap_or_else(|_| scan.home.clone());
    let mut found: BTreeMap<PathBuf, Found> = BTreeMap::new();

    for folder in &scan.folders {
        for path in files_in(folder) {
            if let Some(target) = appimage_at(&path) {
                let app = found.entry(target).or_default();
                if path.is_symlink() {
                    app.links.insert(path);
                }
            }
        }
    }

    let user = std::iter::once((&scan.user_entries, false));
    let system = scan.system_entries.iter().map(|d| (d, true));
    // Scripts can name an AppImage kept anywhere, so entries that point
    // straight at one are read first.
    let mut scripts = Vec::new();
    for (folder, is_system) in user.chain(system) {
        for path in files_in(folder) {
            if path.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let entry = DesktopEntry::parse(&text);
            if entry.get("X-Runroost-Id").is_some() {
                continue;
            }
            let Some(program) = entry.get("Exec").and_then(program_of) else {
                continue;
            };
            match appimage_at(&program) {
                Some(target) => {
                    let app = found.entry(target).or_default();
                    add_entry(app, &entry, path, is_system, true);
                }
                None => scripts.push((program, entry, path, is_system)),
            }
        }
    }
    for (program, entry, path, is_system) in scripts {
        let Some(script) = read_script(&program) else {
            continue;
        };
        for (target, app) in &mut found {
            let target = target.to_string_lossy();
            // Quoted or followed by a space: `x.AppImage` must not match
            // `x.AppImage.old`.
            if ['\'', '"', ' ', '\n']
                .iter()
                .any(|end| script.contains(&format!("{target}{end}")))
            {
                add_entry(app, &entry, path.clone(), is_system, false);
            }
        }
    }

    let mut apps: Vec<External> = found
        .into_iter()
        .filter(|(path, _)| !managed.contains(path))
        .map(|(path, found)| {
            let inside = inspect(&path).ok();
            let product = inside.as_ref().map(|a| a.name.clone()).unwrap_or_default();
            let (name, icon) = match found.label {
                Some((_, name, icon)) => (name, icon),
                None => (product.clone(), None),
            };
            External {
                name,
                version: inside.and_then(|a| a.version),
                system: found.system || !path.starts_with(&home),
                links: found.links.into_iter().collect(),
                entries: found.entries.into_iter().collect(),
                icon,
                product,
                path,
            }
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    Ok(apps)
}

/// Moves an app Runroost did not install to the Trash, so it can be restored.
/// Its settings and data are left alone.
pub fn trash_external(app: &External, scan: &Scan) -> Result<()> {
    remove_external(app, |path| {
        trash::delete(path).map_err(|e| Error::Trash(path.into(), e.to_string()))
    })?;
    refresh_menu(&scan.user_entries);
    Ok(())
}

fn remove_external(app: &External, mut remove: impl FnMut(&Path) -> Result<()>) -> Result<()> {
    if app.system {
        return Err(Error::SystemApp(app.path.clone()));
    }
    app.files().try_for_each(|path| remove(path))
}

fn add_entry(app: &mut Found, entry: &DesktopEntry, path: PathBuf, system: bool, direct: bool) {
    if system {
        app.system = true;
    } else {
        app.entries.insert(path);
    }
    if app.label.as_ref().is_none_or(|l| direct && !l.0)
        && let Some(name) = entry.get("Name")
    {
        app.label = Some((direct, name.into(), entry.get("Icon").map(str::to_string)));
    }
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    files.sort();
    files
}

/// The real file behind `path`, when it is an AppImage by name.
fn appimage_at(path: &Path) -> Option<PathBuf> {
    let real = path.canonicalize().ok()?;
    let named = real
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("appimage"));
    (path.is_absolute() && named && real.is_file()).then_some(real)
}

fn read_script(path: &Path) -> Option<String> {
    if !path.is_absolute() || !path.is_file() {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_SCRIPT_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    text.starts_with("#!").then_some(text)
}

/// The program an `Exec` line starts, looking past `env` and its variables.
fn program_of(exec: &str) -> Option<PathBuf> {
    let exec = exec.replace("\\\\", "\\");
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' => word.extend(chars.next()),
            ' ' if !quoted => words.push(std::mem::take(&mut word)),
            c => word.push(c),
        }
    }
    words.push(word);
    words
        .into_iter()
        .find(|w| !(w.is_empty() || w == "env" || w == "/usr/bin/env" || is_assignment(w)))
        .map(PathBuf::from)
}

fn is_assignment(word: &str) -> bool {
    !word.starts_with('/') && word.contains('=')
}

/// Whether version `a` is earlier than `b`, comparing the numbers in order.
pub fn is_older(a: &str, b: &str) -> bool {
    let numbers = |v: &str| -> Vec<u64> {
        v.split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    numbers(a) < numbers(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn entry(dir: &Path, file: &str, name: &str, exec: &str) -> PathBuf {
        let path = dir.join(file);
        let text = format!("[Desktop Entry]\nName={name}\nExec={exec}\n");
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn finds_apps_with_their_helper_entries_and_removes_only_those() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap().join("home");
        let scan = Scan {
            user_entries: home.join("entries"),
            system_entries: vec![home.join("system")],
            folders: vec![home.join("Applications")],
            home: home.clone(),
        };
        for dir in ["entries", "system", "Applications", "bin"] {
            fs::create_dir_all(home.join(dir)).unwrap();
        }
        let app = home.join("Applications/Foo.AppImage");
        let shared = home.join("Applications/Shared.AppImage");
        fs::write(&app, "x").unwrap();
        fs::write(&shared, "x").unwrap();
        symlink(&app, home.join("bin/foo-link")).unwrap();
        fs::write(
            home.join("bin/open-url"),
            format!("#!/bin/sh\napp='{}'\n", app.display()),
        )
        .unwrap();
        let bin = |n: &str| home.join("bin").join(n).display().to_string();
        let direct = entry(
            &scan.user_entries,
            "foo.desktop",
            "Foo",
            &format!("env A=1 \"{}\" %U", app.display()),
        );
        let link = entry(&scan.user_entries, "l.desktop", "Foo URL", &bin("foo-link"));
        let script = entry(&scan.user_entries, "a.desktop", "Foo URL", &bin("open-url"));
        entry(&scan.user_entries, "other.desktop", "Foo", "/usr/bin/true");
        entry(
            &scan.system_entries[0],
            "s.desktop",
            "Shared",
            &shared.display().to_string(),
        );
        let layout = Layout {
            apps: home.join("Applications"),
            entries: scan.user_entries.clone(),
            icons: home.join("icons"),
        };

        let apps = discover(&scan, &layout).unwrap();
        assert_eq!(apps.len(), 2);
        let foo = &apps[0];
        assert_eq!((foo.name.as_str(), foo.system), ("Foo", false));
        let mut removed = Vec::new();
        remove_external(foo, |p| {
            removed.push(p.to_path_buf());
            Ok(())
        })
        .unwrap();
        removed.sort();
        let mut expected = vec![app, direct, link, script];
        expected.sort();
        assert_eq!(removed, expected);

        assert!(apps[1].system);
        let result = remove_external(&apps[1], |_| panic!("system apps stay"));
        assert!(matches!(result, Err(Error::SystemApp(_))));
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(is_older("0.49.0", "0.50.0"));
        assert!(is_older("1.9", "1.10"));
        assert!(!is_older("1.4.306", "1.4.302"));
    }
}
