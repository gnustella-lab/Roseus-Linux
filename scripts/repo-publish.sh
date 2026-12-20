#!/usr/bin/env bash
# Gera e assina o repositorio APT da Roseus Linux em docs/apt/, que o GitHub
# Pages publica em https://roseus.stella404.tech/apt.
#
# Requer (uma vez):
#   export GNUPGHOME="$HOME/.gnupg-roseus-archive"
#   export ROSEUS_SIGN_KEY=<fingerprint>
#
#   ./scripts/repo-publish.sh              # gera, assina e valida
#   ./scripts/repo-publish.sh --resign     # so renova a assinatura (Valid-Until)
#   REPREPRO=/caminho/reprepro ./scripts/repo-publish.sh
#
# --resign reconstroi o banco do reprepro a partir do indice ja publicado em
# docs/apt (os mesmos .deb, nas mesmas versoes) e reexporta. Nada muda no
# Packages; o Release sai com Valid-Until novo e assinatura nova. E o que o
# workflow apt-publish roda toda semana para o repositorio nao expirar.
#
# O que NAO e versionado: apt/db (reconstruivel a partir do pool/) e o
# docs/apt/ inteiro e versionado, porque e ele que o Pages serve.
set -euo pipefail

MODE=publish
case "${1:-}" in
	"") ;;
	--resign) MODE=resign ;;
	-h | --help)
		sed -n '2,20p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
		exit 0
		;;
	*)
		printf 'erro: argumento desconhecido: %s\n' "$1" >&2
		exit 2
		;;
esac

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

: "${ROSEUS_SIGN_KEY:?defina ROSEUS_SIGN_KEY com a fingerprint (veja o topo deste script)}"
: "${GNUPGHOME:?defina GNUPGHOME apontando para o chaveiro do repositorio}"
export GNUPGHOME LC_ALL=C

BASE="$ROOT/apt"
OUT="$ROOT/docs/apt"
REPREPRO="${REPREPRO:-reprepro}"

if ! command -v "$REPREPRO" >/dev/null 2>&1; then
	printf 'erro: %s nao encontrado.\n' "$REPREPRO" >&2
	printf '  Debian trixie: sudo apt install reprepro\n' >&2
	printf '  Ou aponte REPREPRO para um binario extraido.\n' >&2
	exit 1
fi

# O reprepro resolve o comando de SignWith: a partir do cwd do processo, que
# difere entre `includedeb` e `export`, e o parser dele NAO aceita espacos no
# caminho (este repositorio fica em "Area de trabalho"). Por isso o hook e
# exposto por um caminho sem espacos em /tmp, apontando para o real. O template
# versionado e apt/conf/distributions.in; o gerado em apt/conf/distributions
# (ignorado pelo git) recebe esse caminho.
HOOK_LINK="${TMPDIR:-/tmp}/roseus-sign-hook.sh"
cat >"$HOOK_LINK" <<EOF
#!/bin/sh
exec "$ROOT/apt/hooks/sign.sh" "\$@"
EOF
chmod 755 "$HOOK_LINK"
rm -rf "$BASE/conf/estoque"
sed "s|@ROSEUS_SIGN_HOOK@|$HOOK_LINK|" \
	"$BASE/conf/distributions.in" >"$BASE/conf/distributions"

shopt -s nullglob
if [ "$MODE" = resign ]; then
	# O banco (apt/db) nao e versionado. Reconstrui-lo a partir do indice
	# publicado garante que a reassinatura publica exatamente o que ja estava
	# publicado: mesmos arquivos, mesmas versoes.
	INDEX="$OUT/dists/roseus/main/binary-amd64/Packages"
	if [ ! -s "$INDEX" ]; then
		printf 'erro: %s ausente; nada para reassinar\n' "$INDEX" >&2
		exit 1
	fi
	rm -rf "$BASE/db"
	STAGE="$(mktemp -d)"
	debs=()
	while IFS= read -r rel; do
		if [ ! -f "$OUT/$rel" ]; then
			printf 'erro: o indice cita %s, que nao esta no pool\n' "$rel" >&2
			exit 1
		fi
		cp "$OUT/$rel" "$STAGE/"
		debs+=("$STAGE/$(basename "$rel")")
	done < <(awk '/^Filename: /{print $2}' "$INDEX")
	if [ ${#debs[@]} -eq 0 ]; then
		printf 'erro: o indice %s nao lista pacotes\n' "$INDEX" >&2
		exit 1
	fi
else
	# Publica todo o diretorio: roseus-desktop depende de roseus-calculator e
	# flectar-mail, entao um subconjunto deixaria a instalacao irresolvivel.
	debs=("$ROOT"/overlay/packages.chroot/*.deb)
	if [ ${#debs[@]} -eq 0 ]; then
		printf 'erro: nenhum .deb em overlay/packages.chroot\n' >&2
		exit 1
	fi
fi

mkdir -p "$BASE/db" "$OUT"

printf '==> publicando %d pacotes em %s\n' "${#debs[@]}" "$OUT"
for deb in "${debs[@]}"; do
	# includedeb e no-op quando o checksum ja esta no indice, entao rodar duas
	# vezes seguidas e seguro.
	# --keepunreferencedfiles: os .deb antigos ficam no pool/ para quem
	# precisar instalar uma versao especifica (politica de retencao da pagina).
	"$REPREPRO" -b "$BASE" --outdir "$OUT" --keepunreferencedfiles includedeb roseus "$deb"
done
if [ -n "${STAGE:-}" ]; then
	rm -rf "$STAGE"
fi

# O keyring publico, que o usuario baixa e aponta no signed-by do sources.list.
gpg --export "$ROSEUS_SIGN_KEY" >"$OUT/roseus-archive-keyring.gpg"

printf '\n==> verificando a arvore assinada\n'
gpg --verify "$OUT/dists/roseus/InRelease"
printf '\nRelease:  %s bytes\n' "$(stat -c%s "$OUT/dists/roseus/Release")"
printf 'InRelease: %s bytes\n' "$(stat -c%s "$OUT/dists/roseus/InRelease")"
printf 'by-hash:   %s arquivos\n' \
	"$(find "$OUT/dists/roseus" -path '*/by-hash/*' -type f | wc -l)"

printf '\n==> pacotes no indice\n'
"$REPREPRO" -b "$BASE" list roseus

printf '\n==> campos que o hook acrescentou\n'
grep -E '^(Acquire-By-Hash|Valid-Until|Suite|Codename):' "$OUT/dists/roseus/Release"

if command -v apt-get >/dev/null 2>&1; then
	printf '\n==> teste com o apt, em sandbox (sem root)\n'
	S="$(mktemp -d)"
	trap 'rm -rf "$S"' EXIT
	mkdir -p "$S/lists/partial" "$S/etc/trusted.gpg.d" "$S/etc/sources.list.d" \
		"$S/cache/archives/partial" "$S/etc/preferences.d"
	cp "$OUT/roseus-archive-keyring.gpg" "$S/etc/trusted.gpg.d/"
	# O formato deb do sources.list nao escapa espacos no caminho, e este
	# repositorio fica em "Area de trabalho". O apt aceita %20 no file:.
	OUT_URL="$(python3 -c 'import pathlib,sys; print(pathlib.Path(sys.argv[1]).as_uri().replace(" ", "%20"))' "$OUT" 2>/dev/null || printf 'file://%s' "$OUT")"
	printf 'deb [signed-by=%s] %s roseus main\n' \
		"$S/etc/trusted.gpg.d/roseus-archive-keyring.gpg" "$OUT_URL" >"$S/etc/sources.list"
	: >"$S/status"
	apt_opts=(
		-o "Dir::Etc::sourcelist=$S/etc/sources.list"
		-o "Dir::Etc::sourceparts=$S/etc/sources.list.d"
		-o "Dir::Etc::trusted=/dev/null"
		-o "Dir::Etc::trustedparts=$S/etc/trusted.gpg.d"
		-o "Dir::State=$S" -o "Dir::Cache=$S/cache"
		-o "Dir::State::status=$S/status"
		-o "APT::Sandbox::User=root" -o "Debug::NoLocking=1"
	)
	apt-get "${apt_opts[@]}" update
	apt-cache "${apt_opts[@]}" policy roseus-desktop roseus-dev roseus-installer |
		grep -E 'roseus-(desktop|dev|installer)|Candidato|Candidate'
fi

printf '\npronto. revise com: git status docs/apt | head\n'
