#!/usr/bin/env bash
# Compila o roseus-monitor e monta o .deb que entra na imagem.
#
# Substitui o gnome-system-monitor no metapacote roseus-desktop. O fonte vive
# em resources/monitor/ (este repositorio): a distro reconstroi o proprio app a
# partir do que esta versionado.
#
#   ./scripts/build-monitor-deb.sh              # compila e grava em overlay/packages.chroot
#   ./scripts/build-monitor-deb.sh --skip-build # reaproveita o binario ja compilado
#   ./scripts/build-monitor-deb.sh --check      # so valida o .deb existente
#
# O .deb e deterministico: SOURCE_DATE_EPOCH fixo, dono root, mtime fixo —
# mesmo criterio de build-welcome-deb.sh. Duas execucoes com o mesmo binario
# produzem hashes identicos.
#
# O icone vem de resources/icons/src/org.roseus.Monitor.svg (o mesmo que o
# gerador de icones escreve no tema Roseus) e entra no hicolor do pacote, para
# o menu achar o icone mesmo sem o icon theme da distro instalado.
#
# Toolchain: o rustc do trixie e 1.85.1 e o Cargo.toml declara
# rust-version = "1.85"; gtk4 0.10.3 e libadwaita 0.8.1 compilam nessa versao.
#
# Dependencias de build no host (trixie tem todas em main):
#   cargo rustc build-essential pkg-config libgtk-4-dev libadwaita-1-dev
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SRC="${ROSEUS_MONITOR_SRC:-$ROOT/resources/monitor}"
DEST="${BUILD_MONITOR_DEST:-$ROOT/overlay/packages.chroot}"
VERSION="$(cat "$ROOT/VERSION")"
PKG=roseus-monitor
ARCH=amd64

EPOCH="${SOURCE_DATE_EPOCH:-1577836800}"
export SOURCE_DATE_EPOCH="$EPOCH"

TOOLCHAIN="${ROSEUS_MONITOR_TOOLCHAIN:-}"

SKIP_BUILD=0
CHECK_ONLY=0
for arg in "$@"; do
	case "$arg" in
		--skip-build) SKIP_BUILD=1 ;;
		--check) CHECK_ONLY=1; SKIP_BUILD=1 ;;
		-h | --help)
			sed -n '2,24p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
			exit 0
			;;
		*)
			echo "erro: argumento desconhecido: $arg" >&2
			exit 1
			;;
	esac
done

DEB="$DEST/${PKG}_${VERSION}_${ARCH}.deb"
if [ "$CHECK_ONLY" -eq 1 ]; then
	if [ -s "$DEB" ]; then
		echo "ok $DEB"
		dpkg-deb -f "$DEB" Package Version Architecture Depends
		exit 0
	fi
	echo "FALHA $DEB (ausente)" >&2
	exit 1
fi

if [ ! -f "$SRC/Cargo.toml" ]; then
	echo "erro: fonte do roseus-monitor nao encontrada em $SRC" >&2
	exit 1
fi
# O icone NAO vive junto do fonte do app: e' um dos icones proprios da distro,
# desenhado por resources/icons/generate.py e versionado em src/.
ICON_SRC="$ROOT/resources/icons/src/org.roseus.Monitor.svg"
for f in "$SRC/data/org.roseus.Monitor.desktop" "$ICON_SRC"; do
	if [ ! -s "$f" ]; then
		echo "erro: $f ausente ou vazio." >&2
		exit 1
	fi
done

if [ "$SKIP_BUILD" -eq 0 ]; then
	if ! command -v cargo >/dev/null 2>&1; then
		echo "erro: cargo nao encontrado. Instale cargo/rustc (trixie tem 1.85.1)." >&2
		exit 1
	fi
	# Os testes rodam ANTES do build e derrubam o pacote se falharem: um .deb
	# que entra na imagem nao pode sair de uma arvore com teste vermelho, e o
	# custo e' pequeno (os testes usam as mesmas crates que o build ja compila).
	# --locked: Cargo.lock versionado, igual ao build.
	echo "==> testando o roseus-monitor (toolchain ${TOOLCHAIN:-padrao})"
	(
		cd "$SRC"
		CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --locked
	)
	echo "==> compilando o roseus-monitor (release, toolchain ${TOOLCHAIN:-padrao})"
	# CARGO_BUILD_JOBS=2: maquina de 2 nucleos; um job por nucleo logico
	# estoura a RAM antes de acelerar. --locked: Cargo.lock versionado.
	(
		cd "$SRC"
		CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} build --release --locked
	)
fi

BIN="$SRC/target/release/roseus-monitor"
if [ ! -x "$BIN" ]; then
	echo "erro: binario nao encontrado em $BIN" >&2
	echo "  rode sem --skip-build, ou aponte ROSEUS_MONITOR_SRC para outra arvore." >&2
	exit 1
fi

bin_version="$("$BIN" --version | awk '{print $NF}')"
if [ "$bin_version" != "$VERSION" ]; then
	echo "erro: $BIN declara $bin_version, esperado $VERSION; rode sem --skip-build" >&2
	exit 1
fi

echo "==> montando o .deb $PKG $VERSION"
STAGE="$(mktemp -d)"
trap 'chmod -R u+w "$STAGE" 2>/dev/null || true; rm -rf "$STAGE"' EXIT

TREE="$STAGE/$PKG"
mkdir -p "$TREE/DEBIAN" \
	"$TREE/usr/bin" \
	"$TREE/usr/share/applications" \
	"$TREE/usr/share/icons/hicolor/scalable/apps" \
	"$TREE/usr/share/doc/$PKG"

install -m 0755 "$BIN" "$TREE/usr/bin/$PKG"
install -m 0644 "$SRC/data/org.roseus.Monitor.desktop" \
	"$TREE/usr/share/applications/org.roseus.Monitor.desktop"
install -m 0644 "$ICON_SRC" \
	"$TREE/usr/share/icons/hicolor/scalable/apps/org.roseus.Monitor.svg"

cat >"$TREE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Section: gnome
Priority: optional
Maintainer: Roseus Project <gnustella-lab@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$TREE" | cut -f1)
Depends: libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4)
Conflicts: gnome-system-monitor
Replaces: gnome-system-monitor
Homepage: https://roseus.stella404.tech/
Description: Monitor do Sistema da Roseus Linux
 Monitor de recursos escrito em Rust com GTK4/libadwaita. Mostra uso de CPU,
 memoria e swap, ocupacao dos discos e os processos que mais consomem CPU no
 momento, atualizando a cada segundo.
 .
 Substitui o gnome-system-monitor no metapacote roseus-desktop. A leitura de
 /proc vem da crate sysinfo, que trata as diferencas entre kernels; o app nao
 reimplementa o parser.
EOF

# O desktop-file-utils ja tem trigger dpkg para /usr/share/applications; o
# icone em hicolor NAO tem trigger equivalente, entao o cache e' atualizado aqui
# (mesma decisao de build-welcome-deb.sh).
cat >"$TREE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
	if command -v gtk-update-icon-cache >/dev/null 2>&1; then
		gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
	fi
	if command -v update-desktop-database >/dev/null 2>&1; then
		update-desktop-database -q /usr/share/applications || true
	fi
fi
exit 0
EOF
chmod 0755 "$TREE/DEBIAN/postinst"

# changelog + copyright, exigidos pelo lintian
cat >"$TREE/usr/share/doc/$PKG/changelog.Debian" <<EOF
$PKG ($VERSION) trixie; urgency=medium

  * Versao alinhada com a Roseus Linux $VERSION.

 -- Roseus Project <gnustella-lab@users.noreply.github.com>  Thu, 01 Jan 1970 00:00:00 +0000
EOF
gzip -9n "$TREE/usr/share/doc/$PKG/changelog.Debian"

cat >"$TREE/usr/share/doc/$PKG/copyright" <<'EOF2'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: roseus-monitor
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

mkdir -p "$DEST"
rm -f "$DEST/${PKG}_"*.deb
dpkg-deb --root-owner-group -Zxz --build "$TREE" "$DEB" >/dev/null

echo
echo "pacote pronto: $DEB"
dpkg-deb -f "$DEB" Package Version Architecture Installed-Size
sha256sum "$DEB"
