#!/bin/sh
# Run as root in a disposable Ubuntu container with dist mounted at /dist.
set -eu
export DEBIAN_FRONTEND=noninteractive
cd /dist
sha256sum -c SHA256SUMS
deb=$(awk '$2 ~ /\.deb$/ {print $2}' SHA256SUMS)
image=$(awk '$2 ~ /\.AppImage$/ {print $2}' SHA256SUMS)
apt-get update
apt-get install -y --no-install-recommends xvfb xauth dbus-x11 xdotool "./$deb"
runroost --help
export HOME=$(mktemp -d)
cd "$HOME"
runroost inspect "/dist/$image"
runroost install "/dist/$image"
runroost list | grep -i runroost
runroost uninstall runroost
test ! -e "$HOME/Applications/runroost.AppImage"
install -m755 "/dist/$image" "$HOME/$image"
export APPIMAGE_EXTRACT_AND_RUN=1
# A GTK window must become visible before the smoke test can pass.
for executable in /usr/bin/runroost-gtk "$HOME/$image"; do
    timeout 30s xvfb-run -a dbus-run-session -- sh -eu -c '
        "$1" &
        pid=$!
        trap "kill $pid 2>/dev/null || true; wait $pid 2>/dev/null || true" EXIT
        xdotool search --sync --onlyvisible --name "^Runroost$"
    ' sh "$executable"
done
apt-get remove -y runroost
test ! -e /usr/bin/runroost-gtk
