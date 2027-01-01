//! Putting an AppImage in place and taking it out again. Every path is derived
//! from the app id, so uninstall never trusts a path read from a file.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::desktop::{DesktopEntry, Entry};
use crate::{AppImage, Arch, Error, IconKind, Result, io_at};

const PREFIX: &str = "runroost-";

/// The directories one kind of install writes to.
#[derive(Debug, Clone)]
pub struct Layout {
    pub apps: PathBuf,
    pub entries: PathBuf,
    pub icons: PathBuf,
}

impl Layout {
    /// "Just me": `~/Applications` and the user's XDG data directory.
    pub fn user() -> Result<Layout> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(Error::NoHome)?;
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        Ok(Layout {
            apps: home.join("Applications"),
            entries: data.join("applications"),
            icons: data.join("runroost/icons"),
        })
    }

    fn app(&self, id: &str) -> PathBuf {
        self.apps.join(format!("{id}.AppImage"))
    }

    fn entry(&self, id: &str) -> PathBuf {
        self.entries.join(format!("{PREFIX}{id}.desktop"))
    }

    fn icon(&self, id: &str, kind: IconKind) -> PathBuf {
        self.icons.join(format!("{id}.{}", kind.extension()))
    }

    /// The install that installing `app` would replace.
    pub fn existing(&self, app: &AppImage) -> Option<Installed> {
        self.installed(&id_for(&app.name))
    }

    /// The entry for `id`, only if Runroost wrote it.
    fn installed(&self, id: &str) -> Option<Installed> {
        if !is_id(id) {
            return None;
        }
        let entry = DesktopEntry::parse(&fs::read_to_string(self.entry(id)).ok()?);
        (entry.get("X-Runroost-Id") == Some(id)).then(|| Installed {
            id: id.to_string(),
            name: entry.get("Name").unwrap_or(id).to_string(),
            version: entry.get("X-Runroost-Version").map(str::to_string),
            path: self.app(id),
            icon: [IconKind::Png, IconKind::Svg]
                .into_iter()
                .map(|kind| self.icon(id, kind))
                .find(|p| p.is_file()),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub path: PathBuf,
    pub icon: Option<PathBuf>,
}

#[derive(Debug)]
pub struct Outcome {
    pub app: Installed,
    /// An earlier install with the same id was overwritten.
    pub replaced: bool,
}

pub fn install(app: &AppImage, layout: &Layout) -> Result<Outcome> {
    let host = Arch::host();
    if !app.arch.runs_on(host) {
        return Err(Error::WrongArch {
            app: app.arch,
            host,
        });
    }
    let id = id_for(&app.name);
    let target = layout.app(&id);
    let replaced = layout.installed(&id).is_some();
    if !replaced {
        for path in [&target, &layout.entry(&id)] {
            if path.symlink_metadata().is_ok() {
                return Err(Error::Conflict(path.clone()));
            }
        }
    }

    for dir in [&layout.apps, &layout.entries, &layout.icons] {
        fs::create_dir_all(dir).map_err(io_at(dir))?;
    }

    let written = write_files(app, layout, &id);
    if written.is_err() && !replaced {
        remove_files(layout, &id).ok();
    }
    written?;
    refresh_menu(&layout.entries);

    let app = layout.installed(&id).ok_or(Error::NotInstalled(id))?;
    Ok(Outcome { app, replaced })
}

pub fn uninstall(id: &str, layout: &Layout) -> Result<Installed> {
    let app = layout
        .installed(id)
        .ok_or_else(|| Error::NotInstalled(id.into()))?;
    remove_files(layout, id)?;
    refresh_menu(&layout.entries);
    Ok(app)
}

pub fn list(layout: &Layout) -> Result<Vec<Installed>> {
    let entries = match fs::read_dir(&layout.entries) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_at(&layout.entries)(e)),
    };
    let mut apps: Vec<Installed> = entries
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            layout.installed(name.strip_prefix(PREFIX)?.strip_suffix(".desktop")?)
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    Ok(apps)
}

fn write_files(app: &AppImage, layout: &Layout, id: &str) -> Result<()> {
    let target = layout.app(id);
    let mut source = File::open(&app.path).map_err(io_at(&app.path))?;
    write_atomic(&target, 0o755, |out| io::copy(&mut source, out).map(drop))?;

    let icon = match &app.icon {
        Some(icon) => {
            let path = layout.icon(id, icon.kind);
            write_atomic(&path, 0o644, |out| out.write_all(&icon.data))?;
            Some(path)
        }
        None => None,
    };
    // A previous version may have shipped the other icon format.
    for kind in [IconKind::Png, IconKind::Svg] {
        let stale = layout.icon(id, kind);
        if Some(&stale) != icon.as_ref() {
            remove(&stale)?;
        }
    }

    let entry = Entry {
        id,
        name: &app.name,
        version: app.version.as_deref(),
        exec: &target,
        icon: icon.as_deref(),
        source: &app.desktop,
    }
    .render();
    write_atomic(&layout.entry(id), 0o644, |out| {
        out.write_all(entry.as_bytes())
    })
}

/// Writes beside `path` and renames over it, so a failure or a running copy of
/// the app never leaves a half-written file.
fn write_atomic(
    path: &Path,
    mode: u32,
    fill: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    let part = PathBuf::from(part);

    let result = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&part)
        .and_then(|mut file| {
            fill(&mut file)?;
            // The umask applies at creation; set the mode we meant.
            file.set_permissions(fs::Permissions::from_mode(mode))?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&part, path));
    if result.is_err() {
        fs::remove_file(&part).ok();
    }
    result.map_err(io_at(path))
}

fn remove_files(layout: &Layout, id: &str) -> Result<()> {
    remove(&layout.app(id))?;
    remove(&layout.icon(id, IconKind::Png))?;
    remove(&layout.icon(id, IconKind::Svg))?;
    // Last, so a partly failed removal can be retried.
    remove(&layout.entry(id))
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_at(path)(e)),
        _ => Ok(()),
    }
}

/// Updates the file-type associations. Best effort: menus notice new entries
/// without it.
pub(crate) fn refresh_menu(entries: &Path) {
    Command::new("update-desktop-database")
        .arg(entries)
        .output()
        .ok();
}

pub(crate) fn id_for(name: &str) -> String {
    let slug = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let slug: String = slug.chars().take(48).collect();
    if slug.is_empty() { "app".into() } else { slug }
}

fn is_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || c == '-')
}
