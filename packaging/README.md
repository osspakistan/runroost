# Building and releasing Runroost

GitHub Actions builds the amd64 Debian package and x86-64 AppImage on Ubuntu
22.04, then checks both packages in disposable Ubuntu 22.04, 24.04, and 26.04
containers. Changes that only touch Markdown files or `docs/` do not start a build. Other
branch pushes, pull requests, and manual runs produce the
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

## Build just the AppImage

From the repository root, supply the [upstream AppImage runtime](https://github.com/AppImage/type2-runtime/releases) for your architecture.

```sh
RUNTIME=/path/to/runtime-x86_64 packaging/appimage.sh
```

## Desktop verification

The Docker tests cover package installation, removal, and startup under Xvfb.
File-picker selection and drag and drop have been checked on X11. GNOME Wayland
install and launch have been checked. Native file-picker selection and drag and
drop still need a Wayland test.

The GUI targets libadwaita 1.1 APIs. The desktop application ID is
`io.github.osspakistan.Runroost`. All-users installation through polkit and
launch diagnostics are future work.
