# Runroost

**Install AppImages and find them in your app menu.**

Runroost is a desktop installer for Linux users who download their apps as AppImages. Drop a file onto the window to preview it, then install it for your account.

[Download Runroost](https://github.com/osspakistan/runroost/releases/latest)

| Light mode | Dark mode |
| --- | --- |
| <img src="docs/screenshots/preview-light.png" width="340" alt="Runroost previews an AppImage in light mode"> | <img src="docs/screenshots/preview-dark.png" width="340" alt="The same AppImage preview in dark mode"> |

## Why we built Runroost

You can run an AppImage right from Downloads. A week later, opening that app again might mean digging through old downloads or working out which file is the newest. Runroost gives the AppImage a home in `~/Applications` and adds a launcher to your app menu.

## Install and manage AppImages

- **Preview the file.** Drop it into Runroost or select **Browse**. Check the name, icon, and version when available. Runroost reads the file without launching it.
- **Install it for your account.** Select **Install**. Runroost copies the file, makes the copy executable, and adds it to your app menu.
- **Find and remove installed apps.** The **Apps** tab includes AppImages found in common locations and menu entries. When removing an app set up outside Runroost, you can review the files before they move to Trash. Its settings and data stay in place.

| Apps in light mode | Apps in dark mode |
| --- | --- |
| <img src="docs/screenshots/apps-light.png" width="340" alt="The Apps tab in light mode, listing apps by how they were installed"> | <img src="docs/screenshots/apps-dark.png" width="340" alt="The same Apps tab in dark mode"> |

See the [desktop testing gallery](docs/screenshots/README.md) for drag and drop, the file picker, duplicate detection, removal, and Runroost’s self-install flow.

System-wide AppImages appear in **Apps** for reference. This release manages installations for your account.

## Install Runroost

The x86-64 release passed install, removal, and startup checks on Ubuntu 22.04, 24.04, and 26.04.

### Ubuntu

Download the `.deb` from the [latest release](https://github.com/osspakistan/runroost/releases/latest) and open it with your package installer. You can also install it from the download directory with APT.

```sh
sudo apt install ./runroost_0.1.0_amd64.deb
```

### AppImage

Download the `.AppImage` from the [latest release](https://github.com/osspakistan/runroost/releases/latest), make it executable, and open it. Choose **Install Runroost** to add it to your app menu. This build uses your system’s GTK 4 and libadwaita.

## Build from source

Install the GTK 4 and libadwaita development packages. On Ubuntu, these are `libgtk-4-dev` and `libadwaita-1-dev`.

```sh
cargo run -p runroost-gtk
cargo test --locked --workspace
```

If you prefer the terminal, use `cargo run -p runroost-cli -- --help` for the inspect, install, list, and uninstall commands. The Debian package installs the CLI as `runroost`.

See [Building and releasing Runroost](packaging/README.md) for packaging, Docker smoke tests, and the release workflow.

## License

Runroost is available under the [MIT License](LICENSE). The AppImage includes the [upstream runtime’s license and third-party notices](packaging/AppImage-runtime-LICENSE).
