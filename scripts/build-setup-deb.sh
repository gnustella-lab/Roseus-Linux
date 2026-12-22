#!/usr/bin/env bash
# Compila o workspace do instalador Roseus e monta o .deb que entra na imagem.
#
# O fonte vive em resources/setup/ (workspace Cargo com os seis crates do
# instalador). O pacote roseus-setup leva a UI, o motor, o .desktop, o icone,
# o marcador de versao e a licenca.
#
#   ./scripts/build-setup-deb.sh              # compila e grava em overlay/packages.chroot
#   ./scripts/build-setup-deb.sh --skip-build # reaproveita os binarios ja compilados
#   ./scripts/build-setup-deb.sh --check      # so valida o .deb existente
#
# Variaveis uteis:
#   ROSEUS_SETUP_SRC         arvore do workspace (padrao resources/setup)
#   ROSEUS_SETUP_TARGET_DIR  define CARGO_TARGET_DIR (padrao resources/setup/target)
#   BUILD_SETUP_DEST         diretorio de saida (padrao overlay/packages.chroot)
#   ROSEUS_SETUP_TOOLCHAIN   toolchain opcional do rustup (ex.: +1.85.1)
#   GITHUB_ACTIONS=true      roda tambem cargo test --release
#
# O .deb e deterministico: SOURCE_DATE_EPOCH fixo, dono root, mtime fixo em
# todas as entradas e gzip -n no changelog — mesmo criterio de
# build-disk-deb.sh e build-welcome-deb.sh. Com os mesmos binarios, duas
# execucoes produzem hashes identicos.
#
# Toolchain: o rustc do trixie e 1.85.1 e o workspace declara
# rust-version = "1.85". Use --locked quando Cargo.lock estiver versionado;
# sem lock (primeira Onda 0), o build roda sem --locked e o CI registra o lock.
#
# Dependencias de build no host (trixie tem todas em main):
#   cargo rustc build-essential pkg-config libgtk-4-dev libadwaita-1-dev
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SRC="${ROSEUS_SETUP_SRC:-$ROOT/resources/setup}"
DEST="${BUILD_SETUP_DEST:-$ROOT/overlay/packages.chroot}"
VERSION="$(cat "$ROOT/VERSION")"
PKG=roseus-setup
ARCH=amd64

EPOCH="${SOURCE_DATE_EPOCH:-1577836800}"
export SOURCE_DATE_EPOCH="$EPOCH"

TOOLCHAIN="${ROSEUS_SETUP_TOOLCHAIN:-}"

usage() {
	awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "${BASH_SOURCE[0]}"
}

SKIP_BUILD=0
CHECK_ONLY=0
for arg in "$@"; do
	case "$arg" in
		--skip-build) SKIP_BUILD=1 ;;
		--check) CHECK_ONLY=1; SKIP_BUILD=1 ;;
		-h | --help)
			usage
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
	echo "erro: fonte do roseus-setup nao encontrada em $SRC" >&2
	exit 1
fi
for f in "$SRC/data/install-roseus.desktop" "$SRC/data/roseus-setup.svg"; do
	if [ ! -s "$f" ]; then
		echo "erro: $f ausente ou vazio." >&2
		exit 1
	fi
done

LOCK_FLAG=()
if [ -f "$SRC/Cargo.lock" ]; then
	LOCK_FLAG=(--locked)
else
	echo "==> Cargo.lock ausente em $SRC; compilando sem --locked"
fi

if [ -n "${ROSEUS_SETUP_TARGET_DIR:-}" ]; then
	case "$ROSEUS_SETUP_TARGET_DIR" in
		/*) export CARGO_TARGET_DIR="$ROSEUS_SETUP_TARGET_DIR" ;;
		*) export CARGO_TARGET_DIR="$ROOT/$ROSEUS_SETUP_TARGET_DIR" ;;
	esac
fi
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
	case "$CARGO_TARGET_DIR" in
		/*) ;;
		*) export CARGO_TARGET_DIR="$ROOT/$CARGO_TARGET_DIR" ;;
	esac
	TARGET_DIR="$CARGO_TARGET_DIR"
else
	TARGET_DIR="$SRC/target"
fi

if [ "$SKIP_BUILD" -eq 0 ]; then
	if ! command -v cargo >/dev/null 2>&1; then
		echo "erro: cargo nao encontrado. Instale cargo/rustc (trixie tem 1.85.1)." >&2
		exit 1
	fi
	echo "==> compilando o workspace do roseus-setup (release, toolchain ${TOOLCHAIN:-padrao})"
	(
		cd "$SRC"
		CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} build --workspace \
			--manifest-path "$SRC/Cargo.toml" --release ${LOCK_FLAG[@]+"${LOCK_FLAG[@]}"}
		if [ "${GITHUB_ACTIONS:-}" = true ]; then
			CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
				cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --workspace \
				--manifest-path "$SRC/Cargo.toml" --release ${LOCK_FLAG[@]+"${LOCK_FLAG[@]}"}
		fi
	)
fi

ENGINE_BIN="$TARGET_DIR/release/roseus-setup-engine"
UI_BIN="$TARGET_DIR/release/roseus-setup"
for bin in "$ENGINE_BIN" "$UI_BIN"; do
	if [ ! -x "$bin" ]; then
		echo "erro: binario nao encontrado em $bin" >&2
		echo "  rode sem --skip-build, ou aponte ROSEUS_SETUP_TARGET_DIR para a arvore certa." >&2
		exit 1
	fi
	bin_version="$("$bin" --version | awk '{print $NF}')"
	if [ "$bin_version" != "$VERSION" ]; then
		echo "erro: $(basename "$bin") declara $bin_version, esperado $VERSION; rode sem --skip-build" >&2
		exit 1
	fi
done

echo "==> montando o .deb $PKG $VERSION"
STAGE="$(mktemp -d)"
trap 'chmod -R u+w "$STAGE" 2>/dev/null || true; rm -rf "$STAGE"' EXIT

TREE="$STAGE/$PKG"
mkdir -p "$TREE/DEBIAN" \
	"$TREE/usr/bin" \
	"$TREE/usr/libexec" \
	"$TREE/usr/share/applications" \
	"$TREE/usr/share/icons/hicolor/scalable/apps" \
	"$TREE/usr/share/roseus-setup" \
	"$TREE/usr/share/doc/$PKG"

install -m 0755 "$UI_BIN" "$TREE/usr/bin/roseus-setup"
install -m 0755 "$ENGINE_BIN" "$TREE/usr/libexec/roseus-setup-engine"
install -m 0644 "$SRC/data/install-roseus.desktop" \
	"$TREE/usr/share/applications/install-roseus.desktop"
install -m 0644 "$SRC/data/roseus-setup.svg" \
	"$TREE/usr/share/icons/hicolor/scalable/apps/roseus-setup.svg"
printf '%s\n' "$VERSION" >"$TREE/usr/share/roseus-setup/version"
chmod 0644 "$TREE/usr/share/roseus-setup/version"

cat >"$TREE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Section: admin
Priority: optional
Maintainer: Roseus Project <gnustella-lab@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$TREE" | cut -f1)
Depends: libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4), pkexec, parted, gdisk, fdisk, dosfstools, e2fsprogs, xfsprogs, btrfs-progs, f2fs-tools, ntfs-3g, cryptsetup, lvm2, mdadm, squashfs-tools, rsync, util-linux, grub-common, grub2-common, grub-pc-bin, grub-efi-amd64-bin, efibootmgr, os-prober
Homepage: https://roseus.stella404.tech/
Description: Instalador da Roseus Linux
 Instalador offline da Roseus Linux com interface GTK4/libadwaita e motor
 privilegiado em Rust. Copia o sistema live para o disco escolhido e configura
 particoes, criptografia, LVM, boot, contas, idioma e teclado sem depender de
 rede.
 .
 A interface roda sem privilegios e chama o motor via pkexec; o plano e a
 senha seguem por stdio, sem aparecer em argv, ambiente ou arquivo temporario.
EOF

cat >"$TREE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
	if command -v update-desktop-database >/dev/null 2>&1; then
		update-desktop-database -q /usr/share/applications || true
	fi
	if command -v gtk-update-icon-cache >/dev/null 2>&1; then
		gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
	fi
fi
exit 0
EOF
chmod 0755 "$TREE/DEBIAN/postinst"

cat >"$TREE/usr/share/doc/$PKG/copyright" <<'EOF2'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: roseus-setup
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

{
	echo "$PKG ($VERSION) trixie; urgency=medium"
	echo
	echo "  * Instalador proprio da Roseus Linux (interface e motor)."
	echo
	printf ' -- Roseus Project <gnustella-lab@users.noreply.github.com>  %s\n' \
		"$(date -u -R -d "@$EPOCH")"
} | gzip -9n >"$TREE/usr/share/doc/$PKG/changelog.Debian.gz"

chmod 0644 "$TREE/DEBIAN/control" "$TREE/usr/share/doc/$PKG/copyright" \
	"$TREE/usr/share/doc/$PKG/changelog.Debian.gz"

find "$TREE" -exec touch -h -d "@$EPOCH" {} +

mkdir -p "$DEST"
rm -f "$DEST/${PKG}_"*.deb
dpkg-deb --root-owner-group -Zgzip --build "$TREE" "$DEB" >/dev/null

# --- validacao do artefato pronto, nao da arvore que o gerou --------------
got_pkg="$(dpkg-deb -f "$DEB" Package)"
got_ver="$(dpkg-deb -f "$DEB" Version)"
got_arch="$(dpkg-deb -f "$DEB" Architecture)"
if [ "$got_pkg" != "$PKG" ] || [ "$got_ver" != "$VERSION" ] || [ "$got_arch" != "$ARCH" ]; then
	echo "erro: $DEB tem control inesperado ($got_pkg $got_ver $got_arch)." >&2
	exit 1
fi

CHECK="$STAGE/check"
dpkg-deb -x "$DEB" "$CHECK"
for path in \
	usr/bin/roseus-setup \
	usr/libexec/roseus-setup-engine \
	usr/share/applications/install-roseus.desktop \
	usr/share/icons/hicolor/scalable/apps/roseus-setup.svg \
	usr/share/roseus-setup/version; do
	if [ ! -f "$CHECK/$path" ]; then
		echo "erro: $DEB nao contem /$path." >&2
		exit 1
	fi
done
if [ ! -x "$CHECK/usr/bin/roseus-setup" ] || [ ! -x "$CHECK/usr/libexec/roseus-setup-engine" ]; then
	echo "erro: $DEB nao tem os dois binarios executaveis." >&2
	exit 1
fi
if [ "$(tr -d '[:space:]' <"$CHECK/usr/share/roseus-setup/version")" != "$VERSION" ]; then
	echo "erro: marcador de versao dentro de $DEB nao e $VERSION." >&2
	exit 1
fi
for key in 'Exec=roseus-setup' 'Icon=roseus-setup'; do
	if ! grep -qxF "$key" "$CHECK/usr/share/applications/install-roseus.desktop"; then
		echo "erro: .desktop dentro de $DEB sem '$key'." >&2
		exit 1
	fi
done

echo
echo "pacote pronto: $DEB"
dpkg-deb -f "$DEB" Package Version Architecture Installed-Size
sha256sum "$DEB"
