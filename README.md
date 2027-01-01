# Runroost

**Put your AppImages in the Linux app menu.**

Downloaded an AppImage? Drop it into Runroost, check the app’s details, and install it for your account. Open it from your app menu the next time you need it.

[Download Runroost for Linux](https://github.com/osspakistan/runroost/releases/latest)

<img src="docs/runroost-install.png" width="520" alt="Runroost's Install tab, with an AppImage drop area, a Browse button, and an option to install Runroost itself.">

## Why Runroost exists

An AppImage is a single file you can run on Linux. If it lives in Downloads, opening it again can mean finding the file and remembering which copy you used. Getting it into the app menu takes a few more steps.

Runroost is for Linux desktop users who download apps as AppImages and want to use them like the rest of their apps. It keeps the installed copy in `~/Applications`, makes it executable, and adds a menu entry with its icon when available. The **Apps** tab also finds existing AppImages in common locations, including `~/.local/bin` and entries in your app menu.

## Install Runroost

The x86-64 downloads passed package and startup checks on Ubuntu 22.04, 24.04, and 26.04.

### Ubuntu

Download the `.deb` from the [latest release](https://github.com/osspakistan/runroost/releases/latest) and open it with your package installer. You can also install it from the download directory with APT.

```sh
sudo apt install ./runroost_0.1.0_amd64.deb
```

### AppImage

Download the `.AppImage` from the [latest release](https://github.com/osspakistan/runroost/releases/latest), make it executable, and open it. Choose **Install Runroost** to add it to your app menu. This build uses your system’s GTK 4 and libadwaita.

## Install or remove an AppImage

1. Drop the file into Runroost or select it with **Browse**.
2. Review the preview. Runroost reads the file without launching it and shows the name, icon, and version when available.
3. Select **Install**, then launch the app from your desktop’s app menu.

Open **Apps** to see what’s installed. Runroost can remove its own installs. For AppImages set up another way, it shows which files will go to the Trash and keeps the app’s settings and data.

Runroost currently installs and removes apps for your account. System-wide AppImages appear in the list for reference.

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
