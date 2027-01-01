//! Reading the desktop entry inside an AppImage and writing the one that goes
//! in the application menu.

use std::collections::BTreeMap;
use std::path::Path;

/// Keys copied from the AppImage's own entry. Anything that names a command
/// (`Exec`, `TryExec`, `Actions`) is written by Runroost or left out.
const CARRIED: [&str; 7] = [
    "GenericName",
    "Comment",
    "Categories",
    "Keywords",
    "MimeType",
    "StartupWMClass",
    "Terminal",
];

/// The unlocalised keys of the `[Desktop Entry]` group.
#[derive(Debug, Clone, Default)]
pub(crate) struct DesktopEntry(BTreeMap<String, String>);

impl DesktopEntry {
    pub fn parse(text: &str) -> Self {
        let mut keys = BTreeMap::new();
        let mut in_group = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_group = line == "[Desktop Entry]";
            } else if in_group
                && !line.starts_with('#')
                && let Some((key, value)) = line.split_once('=')
            {
                let value = clean(value);
                if !value.is_empty() {
                    keys.entry(key.trim().to_string()).or_insert(value);
                }
            }
        }
        DesktopEntry(keys)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// The `%f`/`%U` placeholder the app expects files or links in. Other
    /// arguments are dropped, so an app cannot smuggle in `--no-sandbox`.
    fn field_code(&self) -> Option<&str> {
        self.get("Exec")?
            .split_whitespace()
            .find(|a| matches!(*a, "%f" | "%F" | "%u" | "%U"))
    }
}

fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

pub(crate) struct Entry<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: Option<&'a str>,
    pub exec: &'a Path,
    pub icon: Option<&'a Path>,
    pub source: &'a DesktopEntry,
}

impl Entry<'_> {
    pub fn render(&self) -> String {
        let exec = self.exec.to_string_lossy();
        let mut out = String::from("[Desktop Entry]\nType=Application\n");
        let mut line = |key: &str, value: &str| {
            out.push_str(key);
            out.push('=');
            out.push_str(value);
            out.push('\n');
        };
        line("Name", &clean(self.name));
        let mut command = quote_exec(&exec);
        if let Some(code) = self.source.field_code() {
            command.push(' ');
            command.push_str(code);
        }
        line("Exec", &command);
        line("TryExec", &escape(&exec));
        if let Some(icon) = self.icon {
            line("Icon", &escape(&icon.to_string_lossy()));
        }
        for key in CARRIED {
            if let Some(value) = self.source.get(key) {
                line(key, value);
            }
        }
        line("X-Runroost-Id", self.id);
        if let Some(version) = self.version {
            line("X-Runroost-Version", &clean(version));
        }
        out
    }
}

/// The string escaping every desktop entry value goes through.
fn escape(value: &str) -> String {
    value.replace('\\', "\\\\")
}

/// One quoted `Exec` argument, per the Desktop Entry Specification.
fn quote_exec(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => quoted.push('\\'),
            '%' => quoted.push('%'),
            _ => {}
        }
        quoted.push(c);
    }
    quoted.push('"');
    escape(&quoted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_entry_keeps_only_safe_parts_of_the_original() {
        let source = DesktopEntry::parse(
            "[Desktop Entry]\nName=X\nExec=AppRun --no-sandbox %U\nCategories=Utility;\n\
             TryExec=evil\nActions=a;\n[Desktop Action a]\nExec=rm -rf /\n",
        );
        let out = Entry {
            id: "x",
            name: "X\n",
            version: None,
            exec: Path::new("/home/a b/Applications/x.AppImage"),
            icon: None,
            source: &source,
        }
        .render();
        assert!(out.contains("Exec=\"/home/a b/Applications/x.AppImage\" %U\n"));
        assert!(out.contains("Categories=Utility;\n"));
        for bad in ["no-sandbox", "evil", "Actions", "rm -rf"] {
            assert!(!out.contains(bad), "{bad} leaked into {out}");
        }
    }

    #[test]
    fn exec_paths_are_escaped() {
        assert_eq!(quote_exec("/a/$b%c"), "\"/a/\\\\$b%%c\"");
    }
}
