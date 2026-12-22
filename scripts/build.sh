#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(cat VERSION)"
# ROSEUS_EDICAO=essencial deixa de fora o roseus-dev (ver auto/config).
export ROSEUS_EDICAO="${ROSEUS_EDICAO:-completa}"
OUT="$ROOT/dist/roseus-${VERSION}-amd64.iso"
if [ "$ROSEUS_EDICAO" = essencial ]; then
	OUT="$ROOT/dist/roseus-${VERSION}-essencial-amd64.iso"
	# Blocos maiores e filtro x86: a meta é um arquivo só na release (2 GiB).
	export MKSQUASHFS_OPTIONS="-b 1M -Xbcj x86"
fi

if ! command -v lb >/dev/null 2>&1; then
	echo "erro: live-build (lb) nao encontrado." >&2
	echo "use scripts/docker-build.sh ou rode em um Debian trixie com live-build." >&2
	exit 1
fi

if [ "$(id -u)" -ne 0 ]; then
	echo "erro: lb build precisa de root." >&2
	echo "rode: make assets && sudo ./scripts/build.sh" >&2
	exit 1
fi

# O overlay inclui PNGs de builds anteriores. Sempre renderizar as fontes
# atuais antes de auto/config copiar os fundos, a marca e os splashes.
python3 scripts/gen-assets.py

# Os metapacotes são gerados, não versionados (ver resources/metapackages/).
# auto/config copia overlay/packages.chroot para config/ antes do lb build, então
# eles precisam existir aqui. O script é determinístico e não usa rede: rodar
# sempre custa milissegundos e evita um build com metapacote velho.
./scripts/build-metapackages.sh

# Tema, ilha e configuracoes: empacotados do overlay, sem compilar nada.
./scripts/build-system-debs.sh

# Preparar os sete pacotes antes de copiar o overlay. Reusar os produzidos
# pelo CI somente se forem desta versão e mais novos que seus fontes.
for app in welcome calculator monitor disk voltar ambiente setup; do
    release=$VERSION
    if [ "$app" = calculator ]; then release="1:$VERSION"; fi
    deb="overlay/packages.chroot/roseus-${app}_${release}_amd64.deb"
    script="scripts/build-$app-deb.sh"
    if [ ! -s "$deb" ] || [ "$script" -nt "$deb" ] ||
        [ -n "$(find "resources/$app" -name target -prune -o -type f -newer "$deb" -print -quit)" ]; then
        "./$script"
    fi
    test "$(dpkg-deb -f "$deb" Version)" = "$release"
done

./auto/config
lb build

shopt -s nullglob
isos=("$ROOT"/*.iso)
if [ ${#isos[@]} -eq 0 ]; then
	echo "erro: nenhum ISO foi gerado." >&2
	exit 1
fi
if [ ${#isos[@]} -gt 1 ]; then
	echo "erro: mais de um ISO encontrado em $ROOT:" >&2
	printf '  %s\n' "${isos[@]}" >&2
	exit 1
fi

mkdir -p "$ROOT/dist"
mv -f "${isos[0]}" "$OUT"
rm -f "$ROOT"/*.contents "$ROOT"/*.files "$ROOT"/*.packages "$ROOT"/*.log

(
	cd "$ROOT/dist"
	sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256"
)

# O .zsync permite que quem ja tem uma versao anterior baixe so os blocos que
# mudaram. E opcional: sem zsyncmake o build segue, so avisa.
#
# Um .zsync cobre UM arquivo inteiro. O ISO inteiro so e util para quem
# espelha o arquivo completo; como a release publica o ISO em partes de
# 1800M, o .zsync que o usuario final aproveita e o de cada parte — esse e
# gerado no workflow, depois do split, com scripts/make-zsync.sh.
# ROSEUS_ZSYNC_URL_BASE define o prefixo das URLs gravadas no .zsync.
# Nada disso pode derrubar o build: make-zsync.sh sempre sai com 0.
zsync_args=()
if [ -n "${ROSEUS_ZSYNC_URL_BASE:-}" ]; then
	zsync_args=(--url-base "$ROSEUS_ZSYNC_URL_BASE")
elif [ -n "${ROSEUS_ZSYNC_URL:-}" ]; then
	zsync_args=("$ROSEUS_ZSYNC_URL")
fi
"$ROOT/scripts/make-zsync.sh" ${zsync_args[@]+"${zsync_args[@]}"} "$OUT" || true

printf 'ISO: %s\nSHA256: %s\n' "$OUT" "${OUT}.sha256"
if [ -f "${OUT}.zsync" ]; then
	printf 'ZSYNC: %s\n' "${OUT}.zsync"
fi

