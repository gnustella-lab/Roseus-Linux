#!/usr/bin/env bash
# Compila o roseus-calculator e monta o .deb que entra na imagem.
#
#   ./scripts/build-calculator-deb.sh                       # grava em overlay/packages.chroot
#   BUILD_CALCULATOR_DEST=/tmp/out ./scripts/build-calculator-deb.sh
#   make calculator
#
# Quem chama, e por que a ordem importa:
#   - CI: scripts/build-welcome-deb.sh (bloco final, guardado por
#     GITHUB_ACTIONS=true), dentro do passo "Gerar os .deb dos apps Rust" do
#     build-iso.yml. Esse passo roda antes de "Conferir o .deb do calculator",
#     que so valida o pacote — nao compila nada. Se a invocacao sair de la, o
#     CI volta a falhar por .deb ausente.
#   - Local: make calculator, ou scripts/build.sh (que compila o que estiver
#     velho/ausente antes do lb build).
#   Nunca a partir de make verify: verify e leve de proposito e nao compila
#   Rust neste host.
#
# Toolchain: o do trixie basta. resources/calculator/Cargo.toml declara
# rust-version = "1.85" e usa exatamente as crates do Boas-vindas (gtk4 0.10.3,
# libadwaita 0.8.1, glib 0.21.5 — conferido em resources/calculator/Cargo.lock),
# que ja compilam no runner com o rustc 1.85.1 do trixie. Nao ha rustup nem
# toolchain 1.92 aqui: o comentario antigo do workflow que pedia 1.92 descrevia
# a calculadora morando em outro repositorio, o que nao e mais o caso. Se o MSRV
# subir acima do rustc do runner, o build falha NESTE passo, onde a mensagem
# aponta para a causa, e nao na checagem final do .deb.
#
# Determinismo: SOURCE_DATE_EPOCH fixo e --root-owner-group, mesmo criterio de
# build-welcome-deb.sh. O .deb leva o marcador usr/share/roseus-calculator/version
# porque o app compila com strip = true e a string de env!("CARGO_PKG_VERSION")
# nao sobrevive dentro do ELF — a checagem do workflow le esse arquivo.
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

if [ ! -f "$src/Cargo.toml" ]; then
    echo "erro: fonte da calculadora nao encontrado em $src" >&2
    exit 1
fi
if ! command -v cargo >/dev/null 2>&1; then
    echo "erro: cargo nao encontrado." >&2
    echo "  no CI a compilacao acontece no passo 'Gerar os .deb dos apps Rust';" >&2
    echo "  localmente instale cargo/rustc (trixie tem 1.85.1), build-essential," >&2
    echo "  pkg-config, libgtk-4-dev e libadwaita-1-dev." >&2
    exit 1
fi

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
check=$(mktemp -d)
trap 'rm -rf "$stage" "$check"' EXIT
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
deb="$dest/${app}_1:${version}_amd64.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb" >/dev/null

# --- validacao do artefato pronto, nao da arvore que o gerou --------------
# O passo "Conferir o .deb do calculator" do workflow repete estas checagens.
# Repetir aqui custa milissegundos e faz a falha aparecer no passo que compilou,
# em vez de num passo posterior que so olha o pacote.
got_pkg=$(dpkg-deb -f "$deb" Package)
got_ver=$(dpkg-deb -f "$deb" Version)
got_arch=$(dpkg-deb -f "$deb" Architecture)
if [ "$got_pkg" != "$app" ] || [ "$got_ver" != "1:$version" ] || [ "$got_arch" != amd64 ]; then
    echo "erro: $deb tem control inesperado ($got_pkg $got_ver $got_arch)." >&2
    exit 1
fi
dpkg-deb -x "$deb" "$check"
if [ ! -x "$check/usr/bin/$app" ]; then
    echo "erro: $deb nao tem usr/bin/$app executavel." >&2
    exit 1
fi
marker="$check/usr/share/$app/version"
if [ ! -s "$marker" ]; then
    echo "erro: $deb nao tem usr/share/$app/version (a versao do app fica ilegivel)." >&2
    exit 1
fi
if [ "$(tr -d '[:space:]' < "$marker")" != "$version" ]; then
    echo "erro: o app dentro de $deb declara $(tr -d '[:space:]' < "$marker"), esperado $version." >&2
    exit 1
fi

echo
echo "pacote pronto: $deb"
dpkg-deb -f "$deb" Package Version Architecture
sha256sum "$deb"
