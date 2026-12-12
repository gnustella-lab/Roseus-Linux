#!/usr/bin/env bash
# A calculadora usa a mesma pilha GTK do Boas-vindas no Debian 13.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
version=$(cat VERSION)
app=roseus-calculator
id=org.roseus.Calculator
src=resources/calculator
dest=${BUILD_CALCULATOR_DEST:-$root/overlay/packages.chroot}
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-1577836800}
# Reutiliza a compilação GTK4 do Boas-vindas no runner.
if [ "${GITHUB_ACTIONS:-}" = true ]; then
    export CARGO_TARGET_DIR="$root/resources/welcome/target"
fi
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/$src/target}
cargo test --manifest-path "$src/Cargo.toml" --release --locked
cargo build --manifest-path "$src/Cargo.toml" --release --locked
bin="$CARGO_TARGET_DIR/release/$app"
actual=$("$bin" --version | awk '{print $NF}')
if [ "$actual" != "$version" ]; then
    echo "Versão da calculadora: $actual, esperada: $version" >&2
    exit 1
fi
[ "$("$bin" --solve '2+3*4')" = 14 ]
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$dest" "$stage/DEBIAN" "$stage/usr/share/$app" "$stage/usr/share/doc/$app"
install -Dm755 "$bin" "$stage/usr/bin/$app"
ln -s "$app" "$stage/usr/bin/gnome-calculator"
ln -s "$app" "$stage/usr/bin/gcalccmd"
install -Dm644 "$src/data/$id.desktop" "$stage/usr/share/applications/$id.desktop"
install -Dm644 resources/icons/src/pack/calculator.svg "$stage/usr/share/icons/hicolor/scalable/apps/$id.svg"
printf '%s\n' "$actual" >"$stage/usr/share/$app/version"
cat >"$stage/usr/share/doc/$app/copyright" <<'EOF2'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: roseus-calculator
Source: https://github.com/gnustella-lab/Roseus-Linux

Files: *
Copyright: 2026 gnustella-lab
License: MIT
 Permission is hereby granted, free of charge, to any person obtaining a
 copy of this software and associated documentation files (the "Software"),
 to deal in the Software without restriction, including without limitation
 the rights to use, copy, modify, merge, publish, distribute, sublicense,
 and/or sell copies of the Software, and to permit persons to whom the
 Software is furnished to do so, subject to the following conditions:
 .
 The above copyright notice and this permission notice shall be included in
 all copies or substantial portions of the Software.
 .
 THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
 THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
 DEALINGS IN THE SOFTWARE.
EOF2

cat >"$stage/DEBIAN/control" <<EOF
Package: $app
Version: 1:$version
Section: math
Priority: optional
Architecture: amd64
Maintainer: Roseus Project <gnustella-lab@users.noreply.github.com>
Depends: libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4)
Conflicts: gnome-calculator
Replaces: gnome-calculator
Provides: gnome-calculator
Description: Calculadora científica Roseus
 Cálculos em Rust com histórico, memória e interface GTK4.
EOF
rm -f "$dest"/roseus-calculator_*.deb
dpkg-deb --root-owner-group --build "$stage" "$dest/${app}_1:${version}_amd64.deb"
