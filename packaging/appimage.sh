#!/bin/sh
# Builds Runroost's own AppImage. It uses the system's GTK 4 and libadwaita,
# so build it on the oldest system it should run on.
#
# RUNTIME=/path/to/runtime-x86_64 packaging/appimage.sh
# The runtime comes from https://github.com/AppImage/type2-runtime/releases
set -eu
: "${RUNTIME:?set RUNTIME to an AppImage type 2 runtime file}"
root=$(cd "$(dirname "$0")/.." && pwd)
id=io.github.osspakistan.Runroost
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/crates/gui/Cargo.toml" | head -1)
out="$root/target/Runroost-$version-$(uname -m).AppImage"

cargo build --locked --manifest-path "$root/Cargo.toml" --release -p runroost-gtk

dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
install -Dm755 "$root/target/release/runroost-gtk" "$dir/AppDir/usr/bin/runroost-gtk"
install -Dm644 "$root/LICENSE" "$dir/AppDir/usr/share/doc/runroost/LICENSE"
install -Dm644 "$root/packaging/AppImage-runtime-LICENSE" "$dir/AppDir/usr/share/doc/runroost/AppImage-runtime-LICENSE"
ln -s usr/bin/runroost-gtk "$dir/AppDir/AppRun"
cp "$root/data/$id.desktop" "$root/data/$id.svg" "$dir/AppDir/"
echo "X-AppImage-Version=$version" >>"$dir/AppDir/$id.desktop"
ln -s "$id.svg" "$dir/AppDir/.DirIcon"

mksquashfs "$dir/AppDir" "$dir/payload" -processors 2 -root-owned -noappend -comp zstd -quiet -no-progress
cat "$RUNTIME" "$dir/payload" >"$out"
chmod 755 "$out"
echo "$out"
