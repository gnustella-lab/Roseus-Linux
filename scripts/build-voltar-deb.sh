#!/usr/bin/env bash
# Compila o roseus-voltar (CLI e janela) e monta o .deb que entra na imagem.
#
#   ./scripts/build-voltar-deb.sh              # compila e grava em overlay/packages.chroot
#   ./scripts/build-voltar-deb.sh --skip-build # reaproveita os binarios ja compilados
#   ./scripts/build-voltar-deb.sh --check      # so valida o .deb existente
#
# Deterministico como os demais: SOURCE_DATE_EPOCH fixo, dono root. Os arquivos
# de integracao (apt, GRUB, polkit, systemd) saem de resources/voltar/data/tree.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SRC="${ROSEUS_VOLTAR_SRC:-$ROOT/resources/voltar}"
DEST="${BUILD_VOLTAR_DEST:-$ROOT/overlay/packages.chroot}"
VERSION="$(cat "$ROOT/VERSION")"
PKG=roseus-voltar
ARCH=amd64

EPOCH="${SOURCE_DATE_EPOCH:-1577836800}"
export SOURCE_DATE_EPOCH="$EPOCH"

TOOLCHAIN="${ROSEUS_VOLTAR_TOOLCHAIN:-}"

SKIP_BUILD=0
CHECK_ONLY=0
for arg in "$@"; do
	case "$arg" in
		--skip-build) SKIP_BUILD=1 ;;
		--check) CHECK_ONLY=1; SKIP_BUILD=1 ;;
		-h | --help)
			sed -n '2,9p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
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
	echo "erro: fonte do roseus-voltar nao encontrada em $SRC" >&2
	exit 1
fi
for f in "$SRC/data/control" "$SRC/data/postinst" "$SRC/data/postrm"; do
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
	echo "==> compilando o roseus-voltar (release, toolchain ${TOOLCHAIN:-padrao})"
	# CARGO_BUILD_JOBS=2: maquina de 2 nucleos; um job por nucleo logico
	# estoura a RAM antes de acelerar. --locked: Cargo.lock versionado.
	(
		cd "$SRC"
		CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} build --release --locked
		if [ "${GITHUB_ACTIONS:-}" = true ]; then
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --release --locked
		fi
	)
fi

BIN="$SRC/target/release/roseus-voltar"
if [ ! -x "$BIN" ]; then
	echo "erro: binario nao encontrado em $BIN" >&2
	echo "  rode sem --skip-build, ou aponte ROSEUS_VOLTAR_SRC para outra arvore." >&2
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
mkdir -p "$TREE/DEBIAN" "$TREE/usr/bin" "$TREE/usr/share/doc/$PKG"
cp -r "$SRC/data/tree/." "$TREE/"
install -m 0755 "$BIN" "$TREE/usr/bin/$PKG"
install -m 0755 "$SRC/target/release/$PKG-gui" "$TREE/usr/bin/$PKG-gui"
find "$TREE/etc" "$TREE/usr/lib" "$TREE/usr/share" -type f -exec chmod 0644 {} +
chmod 0755 "$TREE/etc/grub.d/41_roseus_voltar"
find "$TREE" -type d -exec chmod 0755 {} +

{
	cat <<EOF
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Priority: optional
Maintainer: Roseus Project <gnustella-lab@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$TREE" | cut -f1)
Homepage: https://roseus.stella404.tech/
EOF
	cat "$SRC/data/control"
} >"$TREE/DEBIAN/control"
install -m 0755 "$SRC/data/postinst" "$SRC/data/postrm" "$TREE/DEBIAN/"
(cd "$TREE" && find etc -type f | LC_ALL=C sort | sed 's|^|/|') >"$TREE/DEBIAN/conffiles"

# changelog + copyright, exigidos pelo lintian
cat >"$TREE/usr/share/doc/$PKG/changelog.Debian" <<EOF
$PKG ($VERSION) trixie; urgency=medium

  * Versao alinhada com a Roseus Linux $VERSION.

 -- Roseus Project <gnustella-lab@users.noreply.github.com>  Thu, 01 Jan 1970 00:00:00 +0000
EOF
gzip -9n "$TREE/usr/share/doc/$PKG/changelog.Debian"

cat >"$TREE/usr/share/doc/$PKG/copyright" <<'EOF2'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: roseus-voltar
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
