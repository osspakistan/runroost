use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use runroost_core::{AppImage, External, Layout, Payload, Scan};

/// Install AppImages.
#[derive(Parser)]
#[command(name = "runroost", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show what an AppImage is, without running it
    Inspect { file: PathBuf },
    /// Install an AppImage for the current user
    Install { file: PathBuf },
    /// List installed AppImages, including ones Runroost did not install
    List,
    /// Remove an app, by the id or path shown in `list`
    Uninstall { app: String },
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("runroost: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> runroost_core::Result<()> {
    match command {
        Command::Inspect { file } => show(&runroost_core::inspect(&file)?),
        Command::Install { file } => {
            let app = runroost_core::inspect(&file)?;
            warn(&app);
            for other in external()?.iter().filter(|e| e.is_same_app(&app)) {
                eprintln!(
                    "note: {} is already installed at {}; this adds a second copy",
                    other.name,
                    other.path.display()
                );
            }
            let done = runroost_core::install(&app, &Layout::user()?)?;
            let verb = if done.replaced {
                "Updated"
            } else {
                "Installed"
            };
            println!("{verb} {} (id: {})", done.app.name, done.app.id);
            println!("  {}", done.app.path.display());
        }
        Command::List => {
            for app in runroost_core::list(&Layout::user()?)? {
                let version = app.version.as_deref().unwrap_or("-");
                println!("{}\t{version}\t{}", app.id, app.name);
            }
            for app in external()? {
                let version = app.version.as_deref().unwrap_or("-");
                let scope = if app.system { " (all users)" } else { "" };
                println!("{}\t{version}\t{}{scope}", app.path.display(), app.name);
            }
        }
        Command::Uninstall { app } if app.contains('/') => {
            let path = PathBuf::from(&app);
            let real = path.canonicalize().unwrap_or(path);
            let found = external()?
                .into_iter()
                .find(|e| e.path == real)
                .ok_or(runroost_core::Error::NotInstalled(app))?;
            runroost_core::trash_external(&found, &Scan::user()?)?;
            println!("Moved {} to the Trash:", found.name);
            for file in found.files() {
                println!("  {}", file.display());
            }
        }
        Command::Uninstall { app } => {
            let app = runroost_core::uninstall(&app, &Layout::user()?)?;
            println!("Removed {}", app.name);
        }
    }
    Ok(())
}

fn external() -> runroost_core::Result<Vec<External>> {
    runroost_core::discover(&Scan::user()?, &Layout::user()?)
}

fn show(app: &AppImage) {
    println!("Name:    {}", app.name);
    println!("Version: {}", app.version.as_deref().unwrap_or("unknown"));
    println!("CPU:     {}", app.arch);
    match &app.icon {
        Some(icon) => println!(
            "Icon:    {}, {} KiB",
            icon.kind.extension().to_uppercase(),
            icon.data.len().div_ceil(1024)
        ),
        None => println!("Icon:    none found"),
    }
    warn(app);
}

fn warn(app: &AppImage) {
    if app.payload == Payload::Unreadable {
        eprintln!(
            "note: could not read inside this AppImage, so its name comes from the file name \
             and it has no icon"
        );
    }
}
