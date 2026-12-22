#!/usr/bin/env bash
# Monta roseus-theme, roseus-island e roseus-settings a partir do overlay, e o
# roseus-archive-keyring a partir das chaves em resources/system.
#
#   ./scripts/build-system-debs.sh           # grava em overlay/packages.chroot
#   ./scripts/build-system-debs.sh -o DIR    # grava em outro diretorio
#
# A fonte e overlay/includes.chroot; ver resources/system/README.md. Nada e
# compilado. Os .deb sao deterministicos (SOURCE_DATE_EPOCH, dono root, mtime
# fixo), como os demais pacotes do projeto.
#
# Dependencias: dpkg-deb, python3 e rsvg-convert (librsvg2-bin), usado pela
# camada final dos icones.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SRC="$ROOT/resources/system"
OVERLAY="$ROOT/overlay/includes.chroot"
DEST="$ROOT/overlay/packages.chroot"
PACKAGES=(roseus-archive-keyring roseus-theme roseus-island roseus-settings)
VERSION="$(cat VERSION)"
CODENAME="$(cat CODENAME)"
MAINTAINER="Roseus Project <gnustella-lab@users.noreply.github.com>"
HOMEPAGE="https://roseus.stella404.tech/"
EPOCH="${SOURCE_DATE_EPOCH:-1577836800}"
export SOURCE_DATE_EPOCH="$EPOCH"

while [ $# -gt 0 ]; do
	case "$1" in
		-o | --out)
			DEST="${2:?--out exige um diretorio}"
			shift 2
			;;
		-h | --help)
			sed -n '2,13p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
			exit 0
			;;
		*)
			echo "erro: argumento desconhecido: $1" >&2
			exit 1
			;;
	esac
done

for tool in dpkg-deb python3 rsvg-convert; do
	if ! command -v "$tool" >/dev/null 2>&1; then
		echo "erro: $tool nao encontrado (rsvg-convert vem do librsvg2-bin)." >&2
		exit 1
	fi
done

STAGE="$(mktemp -d)"
trap 'rm -rf "${STAGE:?}"' EXIT
mkdir -p "$DEST"

for pkg in "${PACKAGES[@]}"; do
	tree="$STAGE/$pkg"
	mkdir -p "$tree/DEBIAN" "$tree/usr/share/doc/$pkg"

	while IFS= read -r path; do
		[ -n "$path" ] || continue
		if [ ! -e "$OVERLAY/$path" ]; then
			echo "erro: $pkg: $OVERLAY/$path nao existe" >&2
			exit 1
		fi
		mkdir -p "$tree/$(dirname "$path")"
		cp -a "$OVERLAY/$path" "$tree/$path"
	done <"$SRC/$pkg/files"

	case "$pkg" in
		roseus-theme)
			# Ultima camada sobre Mint-Y e Fluent, so na copia empacotada.
			python3 resources/icons/launchers.py "$tree/usr/share/icons/Roseus"
			;;
		roseus-archive-keyring)
			mkdir -p "$tree/usr/share/keyrings"
			for key in roseus helium; do
				cp "$SRC/$pkg/$key.asc" "$tree/usr/share/keyrings/$key-archive-keyring.asc"
			done
			;;
		roseus-settings)
			mkdir -p "$tree/usr/lib"
			sed -e "s/@VERSION@/$VERSION/g" -e "s/@CODENAME@/$CODENAME/g" \
				"$SRC/$pkg/os-release.in" >"$tree/usr/lib/os-release"
			;;
	esac

	{
		echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
		echo "Upstream-Name: $pkg"
		echo "Source: https://github.com/gnustella-lab/Roseus-Linux"
		echo
		echo "Files: *"
		echo "Copyright: 2026 gnustella-lab"
		echo "License: MIT"
		sed 's/^$/./; s/^/ /' LICENSE
	} >"$tree/usr/share/doc/$pkg/copyright"
	{
		echo "$pkg ($VERSION) trixie; urgency=medium"
		echo
		echo "  * Versao alinhada com a Roseus Linux $VERSION."
		echo
		printf ' -- %s  %s\n' "$MAINTAINER" "$(date -u -R -d "@$EPOCH")"
	} | gzip -9n >"$tree/usr/share/doc/$pkg/changelog.Debian.gz"

	# Modos normalizados: o umask de quem clonou nao pode ir para o pacote.
	find "$tree" -type d -exec chmod 0755 {} +
	find "$tree" -type f -exec chmod 0644 {} +
	if [ -d "$tree/usr/lib/roseus" ]; then
		chmod 0755 "$tree"/usr/lib/roseus/*
	fi

	{
		echo "Package: $pkg"
		echo "Version: $VERSION"
		echo "Architecture: all"
		echo "Priority: optional"
		echo "Maintainer: $MAINTAINER"
		echo "Homepage: $HOMEPAGE"
		echo "Installed-Size: $(du -sk --exclude=DEBIAN "$tree" | cut -f1)"
		cat "$SRC/$pkg/control"
	} >"$tree/DEBIAN/control"

	if [ -d "$tree/etc" ]; then
		(cd "$tree" && find etc -type f -printf '/%p\n' | LC_ALL=C sort) >"$tree/DEBIAN/conffiles"
	fi
	if [ -f "$SRC/$pkg/triggers" ]; then
		cp "$SRC/$pkg/triggers" "$tree/DEBIAN/triggers"
	fi
	for script in preinst postinst prerm postrm; do
		[ -f "$SRC/$pkg/$script" ] || continue
		python3 - "$SRC/$pkg" "$script" "$tree/DEBIAN/$script" <<'PY'
import sys
from pathlib import Path

source, script, target = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
legacy = source / 'legacy.md5'
text = (source / script).read_text()
if legacy.is_file():
    text = text.replace('@LEGACY@', legacy.read_text().strip())
target.write_text(text)
PY
		sh -n "$tree/DEBIAN/$script"
		chmod 0755 "$tree/DEBIAN/$script"
	done
	(cd "$tree" && find . -path ./DEBIAN -prune -o -type f -printf '%P\0' |
		LC_ALL=C sort -z | xargs -0 md5sum) >"$tree/DEBIAN/md5sums"
	find "$tree/DEBIAN" -type f ! -perm -u+x -exec chmod 0644 {} +
	find "$tree" -exec touch -h -d "@$EPOCH" {} +

	# Uma versao antiga ao lado da nova confundiria o repositorio local do
	# live-build.
	rm -f "${DEST:?}/${pkg:?}"_*.deb
	dpkg-deb --root-owner-group -Zxz --build "$tree" "$DEST/${pkg}_${VERSION}_all.deb" >/dev/null
	printf 'ok    %s (%s arquivos)\n' "$DEST/${pkg}_${VERSION}_all.deb" \
		"$(wc -l <"$tree/DEBIAN/md5sums")"
done
