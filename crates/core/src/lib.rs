//! Inspect, install and uninstall AppImages without ever executing them.

mod desktop;
mod discover;
mod elf;
mod inspect;
mod install;

pub use discover::{External, Scan, discover, is_older, trash_external};
pub use elf::Arch;
pub use inspect::{AppImage, Icon, IconKind, Payload, inspect};
pub use install::{Installed, Layout, Outcome, install, list, uninstall};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not an AppImage (no Linux executable header)")]
    NotAppImage(std::path::PathBuf),
    #[error("this AppImage is built for {app}, but this computer is {host}")]
    WrongArch { app: Arch, host: Arch },
    #[error("{0} already exists and was not installed by Runroost; move it away first")]
    Conflict(std::path::PathBuf),
    #[error("no app with id '{0}' was installed by Runroost")]
    NotInstalled(String),
    #[error("{0} is installed for all users, which Runroost cannot remove yet")]
    SystemApp(std::path::PathBuf),
    #[error("could not move {0} to the Trash: {1}")]
    Trash(std::path::PathBuf, String),
    #[error("could not find your home directory")]
    NoHome,
    #[error("{path}: {source}")]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn io_at(path: &std::path::Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.into(),
        source,
    }
}
