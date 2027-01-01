#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/gui/Cargo.toml)
test "$(dpkg --print-architecture)" = amd64
if [ "${GITHUB_REF_TYPE:-}" = tag ]; then
    test "${GITHUB_REF_NAME}" = "v$version"
fi

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
curl -fsSL --retry 3 --retry-all-errors --connect-timeout 15 --max-time 120 https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$work/runtime"
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $work/runtime" | sha256sum -c -
cargo test --locked --release --workspace
cargo build --locked --release -p runroost-cli
RUNTIME="$work/runtime" packaging/appimage.sh

id=io.github.osspakistan.Runroost
pkg="$work/deb"
install -Dm755 target/release/runroost "$pkg/usr/bin/runroost"
install -Dm755 target/release/runroost-gtk "$pkg/usr/bin/runroost-gtk"
install -Dm644 "data/$id.desktop" "$pkg/usr/share/applications/$id.desktop"
install -Dm644 "data/$id.svg" "$pkg/usr/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 LICENSE "$pkg/usr/share/doc/runroost/copyright"
desktop-file-validate "$pkg/usr/share/applications/$id.desktop"
mkdir -p "$pkg/DEBIAN" dist
cat > "$pkg/DEBIAN/control" <<CONTROL
Package: runroost
Version: $version
Architecture: amd64
Maintainer: OSS Pakistan
Section: utils
Priority: optional
Depends: libc6 (>= 2.34), libgcc-s1, libgtk-4-1 (>= 4.6), libadwaita-1-0, desktop-file-utils
Description: Install and manage AppImages
 Runroost previews AppImages and integrates them into the desktop menu.
CONTROL
dpkg-deb --root-owner-group --build "$pkg" "dist/runroost_${version}_amd64.deb"
cp "target/Runroost-$version-x86_64.AppImage" dist/
(cd dist && sha256sum "runroost_${version}_amd64.deb" "Runroost-$version-x86_64.AppImage" > SHA256SUMS)
