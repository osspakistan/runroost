//! Reading name, version and icon out of an AppImage. The file is only ever
//! read; nothing in it is run.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use backhand::{FilesystemReader, InnerNode, SquashfsFileReader};

use crate::desktop::DesktopEntry;
use crate::{Arch, Error, Result, elf, io_at};

const MAX_DESKTOP_BYTES: u64 = 64 * 1024;
const MAX_ICON_BYTES: u64 = 8 * 1024 * 1024;
const MAX_SYMLINK_HOPS: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Png,
    Svg,
}

impl IconKind {
    pub fn extension(self) -> &'static str {
        match self {
            IconKind::Png => "png",
            IconKind::Svg => "svg",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Icon {
    pub kind: IconKind,
    pub data: Vec<u8>,
}

/// Whether the filesystem image inside the AppImage could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payload {
    Squashfs,
    /// DwarFS, the old ISO 9660 format, or a damaged image. The app can still
    /// be installed, without its own name, version or icon.
    Unreadable,
}

#[derive(Debug, Clone)]
pub struct AppImage {
    pub path: PathBuf,
    pub name: String,
    pub version: Option<String>,
    pub icon: Option<Icon>,
    pub arch: Arch,
    pub payload: Payload,
    pub(crate) desktop: DesktopEntry,
}

pub fn inspect(path: &Path) -> Result<AppImage> {
    let mut file = File::open(path).map_err(io_at(path))?;
    if !file.metadata().map_err(io_at(path))?.is_file() {
        return Err(Error::NotAppImage(path.into()));
    }
    let header = elf::read_header(&mut file)
        .map_err(io_at(path))?
        .ok_or_else(|| Error::NotAppImage(path.into()))?;

    let mut app = AppImage {
        path: path.into(),
        name: name_from_file(path),
        version: None,
        icon: None,
        arch: header.arch,
        payload: Payload::Unreadable,
        desktop: DesktopEntry::default(),
    };

    let mut magic = [0u8; 4];
    let is_squashfs = file.seek(SeekFrom::Start(header.payload_offset)).is_ok()
        && file.read_exact(&mut magic).is_ok()
        && &magic == b"hsqs";
    if !is_squashfs {
        return Ok(app);
    }
    let Ok(fs) =
        FilesystemReader::from_reader_with_offset(BufReader::new(file), header.payload_offset)
    else {
        return Ok(app);
    };
    let image = Image::new(&fs);
    app.payload = Payload::Squashfs;

    if let Some(entry) = image.desktop_entry() {
        if let Some(name) = entry.get("Name") {
            app.name = name.to_string();
        }
        app.version = entry.get("X-AppImage-Version").map(str::to_string);
        app.desktop = entry;
    }
    app.icon = image.icon(app.desktop.get("Icon"));
    Ok(app)
}

/// "Foo-Bar-1.2.3-x86_64.AppImage" becomes "Foo Bar".
fn name_from_file(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let words: Vec<&str> = stem
        .split(['-', '_', ' '])
        .take_while(|w| {
            let lower = w.to_ascii_lowercase();
            !(w.starts_with(|c: char| c.is_ascii_digit())
                || matches!(
                    lower.as_str(),
                    "x86" | "x64" | "linux" | "amd64" | "arm64" | "aarch64"
                ))
        })
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        stem.into_owned()
    } else {
        words.join(" ")
    }
}

struct Image<'a, 'b> {
    fs: &'a FilesystemReader<'b>,
    nodes: HashMap<&'a Path, &'a InnerNode<SquashfsFileReader>>,
}

impl<'a, 'b> Image<'a, 'b> {
    fn new(fs: &'a FilesystemReader<'b>) -> Self {
        let nodes = fs
            .files()
            .map(|n| (n.fullpath.as_path(), &n.inner))
            .collect();
        Image { fs, nodes }
    }

    /// Contents of a regular file, following symlinks that stay in the image.
    fn read(&self, path: &Path, limit: u64) -> Option<Vec<u8>> {
        let mut path = normalize(path);
        for _ in 0..MAX_SYMLINK_HOPS {
            match self.nodes.get(path.as_path())? {
                InnerNode::Symlink(link) => {
                    let parent = path.parent().unwrap_or(Path::new("/"));
                    path = normalize(&parent.join(&link.link));
                }
                InnerNode::File(file) => {
                    if file.file_len() as u64 > limit {
                        return None;
                    }
                    let mut data = Vec::new();
                    self.fs
                        .file(file)
                        .reader()
                        .take(limit)
                        .read_to_end(&mut data)
                        .ok()?;
                    return Some(data);
                }
                _ => return None,
            }
        }
        None
    }

    /// The `.desktop` file at the top of the image.
    fn desktop_entry(&self) -> Option<DesktopEntry> {
        let mut found: Vec<&Path> = self
            .nodes
            .keys()
            .copied()
            .filter(|p| p.parent() == Some(Path::new("/")))
            .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
            .collect();
        found.sort();
        let data = self.read(found.first()?, MAX_DESKTOP_BYTES)?;
        Some(DesktopEntry::parse(&String::from_utf8_lossy(&data)))
    }

    fn icon(&self, name: Option<&str>) -> Option<Icon> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        // A plain name only: `Icon=` is untrusted.
        if let Some(name) = name.filter(|n| !n.contains('/')) {
            let hicolor = Path::new("/usr/share/icons/hicolor");
            candidates.push(hicolor.join(format!("scalable/apps/{name}.svg")));
            for size in [512, 256, 192, 128, 96, 64, 48] {
                candidates.push(hicolor.join(format!("{size}x{size}/apps/{name}.png")));
            }
            candidates.push(format!("/{name}.svg").into());
            candidates.push(format!("/{name}.png").into());
        }
        candidates.push("/.DirIcon".into());

        candidates.iter().find_map(|path| {
            let data = self.read(path, MAX_ICON_BYTES)?;
            let kind = sniff(&data)?;
            Some(Icon { kind, data })
        })
    }
}

fn sniff(data: &[u8]) -> Option<IconKind> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(IconKind::Png)
    } else if data[..data.len().min(1024)]
        .windows(4)
        .any(|w| w == b"<svg")
    {
        Some(IconKind::Svg)
    } else {
        None
    }
}

/// Resolves `.` and `..` with the image root as the ceiling.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::from("/");
    for part in path.components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::ParentDir => {
                out.pop();
            }
            Component::RootDir => out = PathBuf::from("/"),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_falls_back_to_a_tidied_file_name() {
        let name = |s| name_from_file(Path::new(s));
        assert_eq!(name("/x/T3-Code-x86_64.AppImage"), "T3 Code");
        assert_eq!(name("alma-0.4.3030-linux-x86_64.AppImage"), "alma");
        assert_eq!(name("2048.AppImage"), "2048");
    }

    #[test]
    fn symlinks_cannot_climb_out_of_the_image() {
        assert_eq!(
            normalize(Path::new("/a/../../../etc/passwd")),
            Path::new("/etc/passwd")
        );
    }
}
