# Runroost

Install AppImages.

Building the window needs `libadwaita-1-dev` and `libgtk-4-dev`.

```sh
cargo run -p runroost-gtk
cargo run -p runroost-cli -- inspect Some.AppImage
cargo run -p runroost-cli -- install Some.AppImage
cargo run -p runroost-cli -- list
cargo run -p runroost-cli -- uninstall <id or path>
```

The Apps tab also lists AppImages installed some other way, found through menu
entries, `~/Applications` and `~/.local/bin`. Removing one moves it and its
menu entries to the Trash; its settings and data are kept. System-wide ones are
listed but cannot be removed yet.

Runroost reads an AppImage but never runs it. "Just me" installs go to
`~/Applications`, with a menu entry in `~/.local/share/applications`.

## Runroost's own AppImage

```sh
RUNTIME=/path/to/runtime-x86_64 packaging/appimage.sh
```

Opened from the AppImage, Runroost offers **Install Runroost**, which adds it to
the app menu. The AppImage uses the system's GTK 4 and libadwaita.
Use the Debian package on Ubuntu for dependency installation:

```sh
sudo apt install ./runroost_0.1.0_amd64.deb
```

## Releases

GitHub Actions builds the amd64 Debian package and x86-64 AppImage on Ubuntu
22.04, then checks both packages in disposable Ubuntu 22.04, 24.04, and 26.04
containers. Branch pushes, pull requests, and manual runs produce the
`runroost-linux-amd64` artifact, including SHA-256 checksums.

To prepare a public release, update the Cargo package versions and lockfile,
commit the changes, and push a version tag matching the GUI package version
(for example, `v0.1.0`). After all smoke tests pass, GitHub Actions creates a
draft release with generated notes and attaches the packages and checksums.
Review the draft and publish it in GitHub when ready.

To reproduce the build locally on Ubuntu 22.04, use Rust 1.98.0 and install
`build-essential pkg-config libadwaita-1-dev squashfs-tools desktop-file-utils curl ca-certificates`.
Run `packaging/release.sh` to write the downloads into `dist/`. The build
verifies the upstream AppImage runtime against a fixed SHA-256 digest. When
updating that runtime, review the upstream asset and update the digest in
the release script.

```sh
docker run --rm -v "$PWD/dist:/dist:ro" \
  -v "$PWD/packaging/test-release.sh:/test-release.sh:ro" \
  ubuntu:22.04 /bin/sh /test-release.sh
```

Use the same command with the 24.04 and 26.04 images for the other targets.
The smoke test installs and removes the Debian package and starts both
packaged GUI binaries under Xvfb. It exercises the AppImage through extraction
because FUSE mounts require extra privileges in Docker.

## Layout

- `crates/core`: inspect, install, uninstall, detect existing apps
- `crates/cli`: the `runroost` command
- `crates/gui`: the `runroost-gtk` window
- `data`: the desktop entry for Runroost itself

## Status

1. [x] CLI: single-user install and uninstall
2. [x] GTK4/libadwaita window with drag and drop and Browse (tested on X11,
   and install and launch on GNOME Wayland; picking a file in GNOME's chooser and
   dropping one on Wayland still need a test)
3. [ ] All-users installs through a polkit helper
4. [ ] Launch diagnostics and compatibility testing

Target systems: Ubuntu 24.04 and 26.04, with 22.04 as the proposed floor. The
window may only use widgets that exist in libadwaita 1.1.
[Hylki](https://github.com/hyprlab/hylki) is a reference for the GTK and Rust
approach. Runroost uses its own implementation.

The desktop application ID is `io.github.osspakistan.Runroost`.

## License

Runroost is licensed under the [MIT License](LICENSE). The AppImage embeds the
[upstream AppImage runtime](https://github.com/AppImage/type2-runtime).
Its [license and third-party notices](packaging/AppImage-runtime-LICENSE) are
included in the AppImage.
