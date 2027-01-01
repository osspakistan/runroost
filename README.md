# Runroost

**Install AppImages like normal apps.**

Runroost is a small Linux desktop app that takes a downloaded `.AppImage`, puts it in your app menu, and lets you remove it again. It is built with Rust, GTK 4 and libadwaita.

**[Download the latest release](https://github.com/osspakistan/runroost/releases/latest)** · [Screenshots](docs/screenshots/README.md) · [Building and releasing](packaging/README.md) · [MIT License](LICENSE)

| Light mode | Dark mode |
| --- | --- |
| <img src="docs/screenshots/preview-light.png" width="340" alt="Runroost previews an AppImage in light mode"> | <img src="docs/screenshots/preview-dark.png" width="340" alt="The same AppImage preview in dark mode"> |

## Contents

- [Why Runroost](#why-runroost)
- [Features](#features)
- [Install](#install)
- [Usage](#usage)
- [What Runroost changes on your system](#what-runroost-changes-on-your-system)
- [Safety](#safety)
- [Tech stack](#tech-stack)
- [Architecture](#architecture)
- [Development](#development)
- [Limitations and roadmap](#limitations-and-roadmap)

## Why Runroost

An AppImage is one file that holds a whole app. Nothing installs it, so:

- it does not show up in your app menu,
- you have to make it executable yourself,
- it stays wherever you downloaded it, next to older versions,
- removing it means finding the file and any menu entry by hand.

Runroost does those steps for you. It is for people who use a Linux desktop, get some of their apps as AppImages, and want them to behave like the rest.

## Features

**Install**

- Drag a file onto the window, pick it with **Browse**, or open it from your file manager.
- See the name, icon and version before installing, when the AppImage provides them.
- Install for your account. No administrator password is needed.
- **Update** replaces a copy Runroost installed. **Downgrade** tells you the file is older.
- If the app is already installed some other way, Runroost shows where, and the button reads **Install Anyway**.

**Manage**

- The **Apps** tab lists AppImages installed by Runroost and by other means.
- Other installs are found through menu entries, `~/Applications` and `~/.local/bin`.
- Uninstall what Runroost installed, or move other installs to the Trash after reviewing the files.
- System-wide AppImages are listed as **All users** and left alone.

**Install Runroost from itself**

- Open Runroost's own AppImage and choose **Install Runroost** to add it to your app menu.

| Apps in light mode | Apps in dark mode |
| --- | --- |
| <img src="docs/screenshots/apps-light.png" width="340" alt="The Apps tab in light mode"> | <img src="docs/screenshots/apps-dark.png" width="340" alt="The Apps tab in dark mode"> |

## Install

Runroost is released for x86-64. Packages are built on Ubuntu 22.04 and checked on Ubuntu 22.04, 24.04 and 26.04. Other distributions are not yet tested.

| Package | Includes | Best for |
| --- | --- | --- |
| `.deb` | Window and `runroost` command | Ubuntu and Debian-based systems |
| `.AppImage` | Window only | Trying it without an administrator password |

### Debian package

Download the `.deb` from the [latest release](https://github.com/osspakistan/runroost/releases/latest), then run this in the download folder:

```sh
sudo apt install ./runroost_0.1.0_amd64.deb
```

To remove it: `sudo apt remove runroost`.

### AppImage

```sh
chmod +x Runroost-0.1.0-x86_64.AppImage
./Runroost-0.1.0-x86_64.AppImage
```

Then choose **Install Runroost**. The AppImage is small because it uses your system's GTK 4 and libadwaita instead of bundling them.

### Verify a download

Each release includes `SHA256SUMS`:

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

## Usage

### Window

1. Open Runroost.
2. Drop an `.AppImage` on it, or choose **Browse**.
3. Check the preview and choose **Install**.
4. Find the app in your app menu.

To remove an app, open **Apps** and select the trash button.

### Command line

Installed by the `.deb`:

```sh
runroost inspect Some.AppImage     # show name, version, CPU and icon
runroost install Some.AppImage     # install for your account
runroost list                      # every installed AppImage Runroost can find
runroost uninstall some-app        # an app Runroost installed, by id
runroost uninstall /path/to/Other.AppImage   # any other, moved to the Trash
```

Neither form asks for confirmation. Uninstalling by id deletes what Runroost installed; uninstalling by path moves the files to the Trash.

## What Runroost changes on your system

Installing an app writes three files:

| File | Location |
| --- | --- |
| The app | `~/Applications/<id>.AppImage` |
| Menu entry | `~/.local/share/applications/runroost-<id>.desktop` |
| Icon | `~/.local/share/runroost/icons/<id>.png` or `.svg` |

The menu and icon locations follow `XDG_DATA_HOME` when it is set. Your original download stays where it was. Uninstalling removes those three files and keeps the app's own settings and data.

## Safety

- **Runroost never runs an AppImage** to inspect or install it. It reads the file.
- **Launch commands are written by Runroost.** From the AppImage's menu entry it keeps descriptive fields such as categories and file types. It keeps only the file or link placeholder from the launch command, so extra flags like `--no-sandbox` are not carried over.
- **It does not overwrite files it did not create.**
- **It refuses apps built for a different CPU.**
- **Removal is reversible for apps it did not install.** They go to the Trash, after a confirmation in the window.

Runroost does not check whether an app is trustworthy. Only install AppImages from sources you trust.

## Tech stack

| Part | Technology |
| --- | --- |
| Language | Rust, 2024 edition |
| Window toolkit | GTK 4 (`gtk4-rs` 0.11) and libadwaita (`libadwaita-rs` 0.9) |
| UI framework | Relm4 0.11 |
| Reading AppImages | Own ELF header reader, [`backhand`](https://crates.io/crates/backhand) 0.25 for SquashFS (gzip, xz, zstd) |
| Trash | [`trash`](https://crates.io/crates/trash) 5 |
| Command line | [`clap`](https://crates.io/crates/clap) 4 |
| Errors | [`thiserror`](https://crates.io/crates/thiserror) 2 |
| Packaging | `dpkg-deb`, `mksquashfs`, [AppImage type 2 runtime](https://github.com/AppImage/type2-runtime) |
| CI and releases | GitHub Actions, Docker smoke tests |

[Hylki](https://github.com/hyprlab/hylki) was the reference for building a libadwaita app in Rust. No code is copied from it.

## Architecture

The window and the command line share one core library, so both behave the same way.

```mermaid
flowchart LR
    GUI["runroost-gtk<br/>(window)"] --> Core
    CLI["runroost<br/>(command line)"] --> Core
    Core["runroost-core"] --> Inspect["Inspect<br/>ELF + SquashFS"]
    Core --> Install["Install and<br/>uninstall"]
    Core --> Discover["Find other<br/>installs"]
```

```text
crates/
  core/   inspect, install, uninstall, find existing apps
  cli/    the runroost command
  gui/    the runroost-gtk window
data/     Runroost's menu entry and icon
packaging/  AppImage, Debian package and release scripts
docs/     screenshots
```

## Development

You need Rust (CI uses 1.98.0) and the GTK 4 and libadwaita development packages. On Ubuntu:

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
git clone https://github.com/osspakistan/runroost
cd runroost
```

```sh
cargo run -p runroost-gtk                      # the window
cargo run -p runroost-cli -- --help            # the command line
cargo test --locked --workspace                # tests
cargo clippy --all-targets -- -D warnings      # lint
```

The window only uses APIs available on Ubuntu 22.04. Keep it that way when adding widgets.

**Builds and releases.** Code changes build both packages and run the smoke tests. Documentation-only changes do not build. A `v*` tag creates a draft release. Details are in [Building and releasing](packaging/README.md).

## Limitations and roadmap

**Current limitations**

- Installing and removing for all users is not supported.
- Some AppImages (DwarFS or the old type 1 format) install without their own name, version or icon.
- Autostart entries are not removed on uninstall.
- Runroost does not warn you if an app is still running when you remove it.
- Drag and drop and the native file chooser have been tested on X11, not yet on Wayland.
- Accessibility tools may report the Apps list twice.

**Planned**

1. All-users installs through a narrowly scoped polkit helper.
2. Launch diagnostics that explain why an app fails to start, with safe fixes.
3. Testing on more distributions.

## License

[MIT](LICENSE). The AppImage includes the [runtime's license and third-party notices](packaging/AppImage-runtime-LICENSE).
