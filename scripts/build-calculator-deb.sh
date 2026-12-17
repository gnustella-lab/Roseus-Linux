#!/usr/bin/env bash
# Compila a Calculadora Roseus (launcher + UI de vidro + fallback GTK) e monta
# o .deb que entra na imagem.
#
#   ./scripts/build-calculator-deb.sh                       # grava em overlay/packages.chroot
#   BUILD_CALCULATOR_DEST=/tmp/out ./scripts/build-calculator-deb.sh
#   make calculator
#
# O pacote leva TRES binarios:
#   /usr/bin/roseus-calculator        launcher + CLI (std-only, 1.85)
#   /usr/bin/roseus-calculator-glass  UI de vidro rust-glass/wgpu (Rust 1.90)
#   /usr/bin/roseus-calculator-gtk    UI GTK4/libadwaita de fallback (1.85)
# e os symlinks gnome-calculator/gcalccmd -> roseus-calculator.
#
# Quem chama, e por que a ordem importa:
#   - CI: scripts/build-welcome-deb.sh (bloco final, guardado por
#     GITHUB_ACTIONS=true), dentro do passo "Gerar os .deb dos apps Rust" do
#     build-iso.yml. Esse passo roda antes de "Conferir o .deb do calculator",
#     que so valida o pacote — nao compila nada. Se a invocacao sair de la, o
#     CI volta a falhar por .deb ausente. O passo instala antes a toolchain
#     1.90.0 pinada em /opt/rust-1.90.0 e exporta
#     ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=/opt/rust-1.90.0/bin.
#   - Local: make calculator, ou scripts/build.sh (que compila o que estiver
#     velho/ausente antes do lb build). O build.sh tambem precisa do
#     ROSEUS_CALCULATOR_GLASS_TOOLCHAIN no ambiente caso o host nao tenha
#     cargo >= 1.90.
#   - Nunca a partir de make verify: verify e leve de proposito e nao compila
#     Rust neste host.
#
# Duas toolchains, de proposito:
#   - launcher, calc-core e a UI GTK (workspace resources/calculator/)
#     continuam no rustc 1.85.1 do trixie: gtk4 0.10.3, libadwaita 0.8.1,
#     rust-version = "1.85", Cargo.lock versionado, --locked.
#   - a UI de vidro (resources/calculator-glass/) usa rust-glass 0.4.0
#     vendorizado (vendor/rust-glass, tag v0.4.0), edition 2024, MSRV 1.90,
#     wgpu 30. O rustc do trixie nao compila edition 2024; por isso o script
#     procura a toolchain >= 1.90 em ROSEUS_CALCULATOR_GLASS_TOOLCHAIN
#     (diretorio com cargo/rustc, ex.: /opt/rust-1.90.0/bin) ou "+toolchain"
#     do rustup, ou aceita o cargo do PATH se ele ja' for >= 1.90. Falha com
#     mensagem explicando como instalar se nao achar.
#
# Por que a UI de vidro nao vive no mesmo workspace: o Cargo resolveria as
# crates do rust-glass para o workspace inteiro e o build GTK/launcher deixaria
# de compilar no rustc 1.85; alem disso o .deb precisa de um binario que
# compile nas duas pontas sem arrastar wgpu/winit para o fallback. Ver
# docs/RUST-MIGRATION.md.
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
gtk_app=roseus-calculator-gtk
glass_app=roseus-calculator-glass
id=org.roseus.Calculator
src=resources/calculator
glass_src=resources/calculator-glass
dest=${BUILD_CALCULATOR_DEST:-$root/overlay/packages.chroot}
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-1577836800}

for required in \
    "$src/Cargo.toml" \
    "$src/Cargo.lock" \
    "$src/crates/calc-core/Cargo.toml" \
    "$src/crates/calculator-launcher/Cargo.toml" \
    "$src/crates/calculator-gtk/Cargo.toml" \
    "$glass_src/Cargo.toml" \
    "$glass_src/Cargo.lock" \
    "$glass_src/vendor/rust-glass/Cargo.toml" \
    "$glass_src/vendor/UPSTREAM.md"; do
    if [ ! -s "$required" ]; then
        echo "erro: $required ausente ou vazio." >&2
        exit 1
    fi
done
if ! command -v cargo >/dev/null 2>&1; then
    echo "erro: cargo nao encontrado." >&2
    echo "  no CI a compilacao acontece no passo 'Gerar os .deb dos apps Rust';" >&2
    echo "  localmente instale cargo/rustc (trixie tem 1.85.1), build-essential," >&2
    echo "  pkg-config, libgtk-4-dev e libadwaita-1-dev." >&2
    exit 1
fi

# --- fase 1: launcher + calc-core + UI GTK (rustc 1.85 do trixie) -----------
python3 - "$src/Cargo.toml" "$version" <<'PY'
import sys, tomllib
manifest, version = sys.argv[1], open(sys.argv[2]).read().strip()
data = tomllib.load(open(manifest, "rb"))
got = data.get("workspace", {}).get("package", {}).get("version")
if got != version:
    sys.exit(f"erro: {manifest} declara versao {got!r}, VERSION e' {version!r}")
PY

# Reutiliza a compilacao GTK4 do Boas-vindas no runner (mesma arvore de
# gtk4/libadwaita e mesmas crates); fora do CI cada workspace usa seu target.
gtk_target="$root/$src/target"
if [ "${GITHUB_ACTIONS:-}" = true ]; then
    gtk_target="$root/resources/welcome/target"
fi
export CARGO_TARGET_DIR="$gtk_target"
echo "==> compilando launcher + UI GTK ($(cargo --version 2>/dev/null || echo cargo))"
cargo test --manifest-path "$src/Cargo.toml" --release --locked
cargo build --manifest-path "$src/Cargo.toml" --release --locked
launcher_bin="$CARGO_TARGET_DIR/release/$app"
gtk_bin="$CARGO_TARGET_DIR/release/$gtk_app"
for bin in "$launcher_bin" "$gtk_bin"; do
    if [ ! -x "$bin" ]; then
        echo "erro: binario nao encontrado em $bin" >&2
        exit 1
    fi
done

# --- fase 2: UI de vidro (Rust >= 1.90; rust-glass/wgpu) ---------------------
# Escolhe o cargo da UI de vidro: override explicito (diretorio com cargo ou
# "+toolchain" do rustup), senao o cargo do PATH se rustc >= 1.90, senao
# rustup com 1.90.0 instalado.
glass_cargo=()
glass_path_prefix=""
pick_glass_cargo() {
    local spec="${ROSEUS_CALCULATOR_GLASS_TOOLCHAIN:-}"
    if [ -n "$spec" ]; then
        if [ -x "$spec/cargo" ]; then
            # O cargo do tarball procura o rustc no PATH: o bin/ da toolchain
            # vai na frente para nao pegar o rustc 1.85 do sistema.
            glass_cargo=("$spec/cargo")
            glass_path_prefix="$spec:"
            return 0
        fi
        case "$spec" in
            +*)
                glass_cargo=(cargo "$spec")
                return 0
                ;;
            *)
                echo "erro: ROSEUS_CALCULATOR_GLASS_TOOLCHAIN deve ser um diretorio com cargo" >&2
                echo "  (ex.: /opt/rust-1.90.0/bin) ou +toolchain do rustup; recebido: $spec" >&2
                return 1
                ;;
        esac
    fi
    local ver
    ver="$(rustc --version 2>/dev/null | awk '{print $2}')"
    case "$ver" in
        1.9[0-9].*|1.[1-9][0-9][0-9].*|[2-9].*) glass_cargo=(cargo); return 0 ;;
    esac
    if command -v rustup >/dev/null 2>&1 && rustup toolchain list 2>/dev/null | grep -q '^1\.90\.0'; then
        glass_cargo=(cargo "+1.90.0")
        return 0
    fi
    echo "erro: a UI de vidro ($glass_src) exige Rust >= 1.90 (rust-glass 0.4.0," >&2
    echo "  edition 2024, wgpu 30) e o rustc do PATH e' ${ver:-desconhecido}." >&2
    echo "  Instale a toolchain 1.90 — o tarball oficial pinado em /opt/rust-1.90.0" >&2
    echo "  (o docker/Dockerfile e o CI ja' fazem isso) — e rode de novo com:" >&2
    echo "    ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=/opt/rust-1.90.0/bin $0" >&2
    echo "  ou via rustup: rustup toolchain install 1.90.0 e" >&2
    echo "    ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=+1.90.0 $0" >&2
    return 1
}
pick_glass_cargo
# A UI de vidro nao herda CARGO_TARGET_DIR do alvo GTK: sao arvores de crates
# diferentes (edition 2024/wgpu 30) e o target fica em resources/calculator-glass.
glass_target="$root/$glass_src/target"
echo "==> compilando a UI de vidro (${glass_cargo[*]})"
(
    cd "$glass_src"
    PATH="${glass_path_prefix}$PATH" CARGO_TARGET_DIR="$glass_target" \
        "${glass_cargo[@]}" test --release --locked
)
(
    cd "$glass_src"
    PATH="${glass_path_prefix}$PATH" CARGO_TARGET_DIR="$glass_target" \
        "${glass_cargo[@]}" build --release --locked
)
glass_bin="$glass_target/release/$glass_app"
if [ ! -x "$glass_bin" ]; then
    echo "erro: binario da UI de vidro nao encontrado em $glass_bin" >&2
    exit 1
fi

# --- contrato de CLI/versao dos binarios ------------------------------------
actual=$("$launcher_bin" --version | awk '{print $NF}')
if [ "$actual" != "$version" ]; then
    echo "Versão da calculadora: $actual, esperada: $version" >&2
    exit 1
fi
[ "$("$launcher_bin" --solve '2+3*4')" = 14 ]
# A UI de vidro tambem trata --solve sem tocar em GPU (vai para o mesmo
# calc-core), e o fallback GTK idem: o contrato de console nao depende da UI.
[ "$("$glass_bin" --solve '2+3*4')" = 14 ]
[ "$("$gtk_bin" --solve '2+3*4')" = 14 ]

stage=$(mktemp -d)
check=$(mktemp -d)
trap 'rm -rf "$stage" "$check"' EXIT
mkdir -p "$dest" "$stage/DEBIAN" "$stage/usr/share/$app" "$stage/usr/share/doc/$app/third-party/rust-glass"
install -Dm755 "$launcher_bin" "$stage/usr/bin/$app"
install -Dm755 "$glass_bin" "$stage/usr/bin/$glass_app"
install -Dm755 "$gtk_bin" "$stage/usr/bin/$gtk_app"
ln -s "$app" "$stage/usr/bin/gnome-calculator"
ln -s "$app" "$stage/usr/bin/gcalccmd"
install -Dm644 "$src/data/$id.desktop" "$stage/usr/share/applications/$id.desktop"
install -Dm644 resources/icons/src/pack/calculator.svg "$stage/usr/share/icons/hicolor/scalable/apps/$id.svg"
printf '%s\n' "$actual" >"$stage/usr/share/$app/version"

# Codigo vendorizado do rust-glass: licencas e nota de origem junto do pacote
# (MIT OR Apache-2.0; o upstream pede preservar os avisos de copyright).
install -Dm644 "$glass_src/vendor/rust-glass/LICENSE-MIT" \
    "$stage/usr/share/doc/$app/third-party/rust-glass/LICENSE-MIT"
install -Dm644 "$glass_src/vendor/rust-glass/LICENSE-APACHE" \
    "$stage/usr/share/doc/$app/third-party/rust-glass/LICENSE-APACHE"
cat >"$stage/usr/share/doc/$app/third-party/rust-glass/README" <<'EOF2'
rust-glass 0.4.0+roseus.1 (vendorizado)
Origem: https://github.com/MasterKPG/rust-glass
Tag: v0.4.0 (commit 92ca11a5902f4804cac4dda4d287b0f44c18914d)
Licenca: MIT OR Apache-2.0 (textos LICENSE-MIT e LICENSE-APACHE neste diretorio).
Mudancas locais: campos de Cargo.toml literais e o patch da tecla F1 (Key::F1);
detalhes em resources/calculator-glass/vendor/PATCHES.md no repositorio da distro.
EOF2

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
 FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
 DEALINGS IN THE SOFTWARE.

Files: vendor/rust-glass/*
Copyright: MasterKPG and rust-glass contributors
License: MIT or Apache-2.0
 A UI de vidro embute o rust-glass 0.4.0 vendorizado; os textos completos das
 duas licencas ficam em third-party/rust-glass/LICENSE-MIT e LICENSE-APACHE.
EOF2

cat >"$stage/DEBIAN/control" <<EOF
Package: $app
Version: 1:$version
Section: math
Priority: optional
Architecture: amd64
Maintainer: Roseus Project <gnustella-lab@users.noreply.github.com>
Depends: libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4), libvulkan1, mesa-vulkan-drivers
Conflicts: gnome-calculator
Replaces: gnome-calculator
Provides: gnome-calculator
Description: Calculadora científica Roseus
  Cálculos em Rust com histórico, memória e interface GTK4. A janela padrão
  usa vidro líquido (rust-glass/wgpu) quando há GPU Vulkan/DX12/Metal
  utilizável e cai automaticamente na janela GTK4 quando não há.
EOF
rm -f "$dest"/roseus-calculator_*.deb
deb="$dest/${app}_1:${version}_amd64.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb" >/dev/null

# --- validacao do artefato pronto, nao da arvore que o gerou --------------
# O passo "Conferir o .deb do calculator" do workflow repete estas checagens.
# Repetir aqui custa milissegundos e faz a falha aparecer no passo que
# compilou, em vez de num passo posterior que so olha o pacote.
got_pkg=$(dpkg-deb -f "$deb" Package)
got_ver=$(dpkg-deb -f "$deb" Version)
got_arch=$(dpkg-deb -f "$deb" Architecture)
if [ "$got_pkg" != "$app" ] || [ "$got_ver" != "1:$version" ] || [ "$got_arch" != amd64 ]; then
    echo "erro: $deb tem control inesperado ($got_pkg $got_ver $got_arch)." >&2
    exit 1
fi
dpkg-deb -x "$deb" "$check"
for bin in "$app" "$glass_app" "$gtk_app"; do
    if [ ! -x "$check/usr/bin/$bin" ]; then
        echo "erro: $deb nao tem usr/bin/$bin executavel." >&2
        exit 1
    fi
done
for link in gnome-calculator gcalccmd; do
    if [ "$(readlink "$check/usr/bin/$link" 2>/dev/null || true)" != "$app" ]; then
        echo "erro: $deb nao traz o symlink usr/bin/$link -> $app." >&2
        exit 1
    fi
done
marker="$check/usr/share/$app/version"
if [ ! -s "$marker" ]; then
    echo "erro: $deb nao tem usr/share/$app/version (a versao do app fica ilegivel)." >&2
    exit 1
fi
if [ "$(tr -d '[:space:]' < "$marker")" != "$version" ]; then
    echo "erro: o app dentro de $deb declara $(tr -d '[:space:]' < "$marker"), esperado $version." >&2
    exit 1
fi
for lic in LICENSE-MIT LICENSE-APACHE; do
    if [ ! -s "$check/usr/share/doc/$app/third-party/rust-glass/$lic" ]; then
        echo "erro: $deb nao traz a licenca $lic do rust-glass vendorizado." >&2
        exit 1
    fi
done
deps=$(dpkg-deb -f "$deb" Depends)
for dep in libvulkan1 mesa-vulkan-drivers; do
    case ", $deps," in
        *", $dep,"* | *", $dep "* | *", $dep,"*) ;;
        *)
            echo "erro: Depends de $deb nao inclui $dep ($deps)." >&2
            exit 1
            ;;
    esac
done

echo
echo "pacote pronto: $deb"
dpkg-deb -f "$deb" Package Version Architecture
sha256sum "$deb"
