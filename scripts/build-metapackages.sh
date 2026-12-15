#!/usr/bin/env bash
# Gera os metapacotes da Roseus Linux a partir de resources/metapackages/ e
# deposita os .deb em overlay/packages.chroot/, de onde o live-build os instala
# no chroot pelo repositório local (origin config/packages.chroot, pin 1001).
#
# Nada aqui é binário opaco commitado: os .deb são reconstruídos byte a byte
# iguais a cada execução (mtime fixo, dono root, xz determinístico), e o campo
# Depends vem das listas em resources/metapackages/<pacote>/packages.
#
#   ./scripts/build-metapackages.sh              # grava em overlay/packages.chroot
#   ./scripts/build-metapackages.sh --check      # só valida, não grava
#   ./scripts/build-metapackages.sh -o /tmp/out  # grava em outro diretório
#   ./scripts/build-metapackages.sh --verify-index ~/indices-trixie
#   ./scripts/build-metapackages.sh --audit-lists  # compara com as package-lists
#
# --verify-index aponta para um diretório com os arquivos Packages (ou
# Packages.gz) do trixie. Sem ele, o script valida a estrutura dos pacotes mas
# não prova que os nomes existem no Debian; com ele, falha se algum nome de
# Depends/Recommends não estiver no índice.
#
# --audit-lists confere que resources/metapackages/ cobre exatamente o conteúdo
# de overlay/package-lists/{00,10,20}-*.list.chroot. É a rede de segurança da
# migração 0.2.0: se alguém adicionar um pacote numa lista e esquecer do
# metapacote (ou o contrário), o script aponta a diferença e sai com erro. As
# listas 30-firmware e 40-apps ficam fora: não têm metapacote por decisão do
# roadmap.
#
# O script não usa rede, não usa sudo e não toca em overlay/package-lists/.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SRC="$ROOT/resources/metapackages"
DEST="$ROOT/overlay/packages.chroot"
CHECK_ONLY=0
INDEX_DIR=""
AUDIT_LISTS=0

# Data fixa para os arquivos dentro do .deb e para os membros do arquivo ar.
# Sem isso o dpkg-deb grava o mtime da hora do build e dois builds do mesmo
# conteúdo geram hashes diferentes. 2020-01-01T00:00:00Z é o epoch usado por
# padrão em builds reprodutíveis. Exportada porque o dpkg-deb só a respeita
# quando está no ambiente.
EPOCH="${SOURCE_DATE_EPOCH:-1577836800}"
export SOURCE_DATE_EPOCH="$EPOCH"

PACKAGES=(roseus-desktop roseus-dev roseus-installer)
MAINTAINER="Roseus Project <gnustella-lab@users.noreply.github.com>"
HOMEPAGE="https://roseus.stella404.tech/"

usage() {
	# Só o bloco de comentário do topo: para na primeira linha sem '#'.
	awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "${BASH_SOURCE[0]}"
}

while [ $# -gt 0 ]; do
	case "$1" in
		-o | --out)
			DEST="${2:?--out exige um diretório}"
			shift 2
			;;
		--check)
			CHECK_ONLY=1
			shift
			;;
		--verify-index)
			INDEX_DIR="${2:?--verify-index exige um diretório}"
			shift 2
			;;
		--audit-lists)
			AUDIT_LISTS=1
			shift
			;;
		-h | --help)
			usage
			exit 0
			;;
		*)
			echo "erro: opção desconhecida: $1" >&2
			usage >&2
			exit 1
			;;
	esac
done

VERSION="$(cat VERSION)"
if ! dpkg --validate-version "$VERSION" 2>/dev/null; then
	echo "erro: VERSION ('$VERSION') não é uma versão Debian válida." >&2
	exit 1
fi

if ! command -v dpkg-deb >/dev/null 2>&1; then
	echo "erro: dpkg-deb não encontrado no PATH." >&2
	exit 1
fi

# Lê um arquivo de nomes e grava os nomes válidos em $2, um por linha.
# '#' inicia comentário; linhas em branco são ignoradas. Recusa qualquer coisa
# que não seja nome puro de pacote — um "(>= 1.2)" ou ":amd64" viraria lixo no
# control e o erro só apareceria no apt do chroot.
#
# Escreve em arquivo em vez de imprimir em stdout de propósito: o chamador
# precisa de `mapfile`, e `mapfile -t a < <(read_names f)` perde o exit status
# da substituição de processo — um nome inválido passaria batido.
read_names() {
	local file="$1" out="$2" line
	: >"$out"
	[ -f "$file" ] || return 0
	while IFS= read -r line || [ -n "$line" ]; do
		line="${line%%#*}"
		line="$(printf '%s' "$line" | tr -d '\r' | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')"
		[ -n "$line" ] || continue
		if ! printf '%s' "$line" | grep -qE '^[a-z0-9][a-z0-9+.-]*$'; then
			echo "erro: $file: entrada inválida '$line' (use só o nome do pacote)" >&2
			return 1
		fi
		printf '%s\n' "$line" >>"$out"
	done <"$file"
}

# Dobra um campo longo em linhas de no máximo ~78 colunas, quebrando depois da
# vírgula. A vírgula FICA no fim da linha anterior: o dpkg junta as linhas de
# continuação sem inserir separador, então quebrar antes dela geraria
# "pkg1 pkg2" e um Depends inválido.
wrap_field() {
	local field="$1"
	shift
	local out="$field: " col=$(( ${#field} + 2 )) first=1 item
	for item in "$@"; do
		if [ "$first" -eq 1 ]; then
			out+="$item"
			col=$(( col + ${#item} ))
			first=0
		elif [ $(( col + 2 + ${#item} )) -gt 78 ]; then
			out+=","$'\n'" $item"
			col=$(( 1 + ${#item} ))
		else
			out+=", $item"
			col=$(( col + 2 + ${#item} ))
		fi
	done
	printf '%s\n' "$out"
}

# Monta, uma vez, a lista de nomes que o chroot consegue resolver: o índice do
# trixie mais os .deb locais de packages.chroot (o live-build os publica como
# repositório file: com pin 1001, então o apt os vê junto com o Debian).
# Grava em arquivo e compara com grep -F, sem pipe: com pipefail, o grep -q
# fecha o pipe e o printf leva SIGPIPE, o que vira falso negativo.
build_available() {
	local index_dir="$1" out="$2"
	local -a files=()
	local f

	# Aceita tanto um diretório com Packages/Packages.gz soltos quanto a
	# árvore de um espelho (dists/<suite>/<comp>/binary-amd64/Packages*).
	for f in "$index_dir/Packages" "$index_dir/Packages.gz"; do
		[ -f "$f" ] && files+=("$f")
	done
	shopt -s nullglob
	files+=("$index_dir"/*/binary-amd64/Packages "$index_dir"/*/binary-amd64/Packages.gz)
	files+=("$index_dir"/*.Packages "$index_dir"/*.Packages.gz)
	shopt -u nullglob

	if [ ${#files[@]} -eq 0 ]; then
		echo "erro: --verify-index $index_dir não tem nenhum arquivo Packages." >&2
		exit 1
	fi

	: >"$out"
	for f in "${files[@]}"; do
		case "$f" in
			*.gz) gzip -dc "$f" ;;
			*) cat "$f" ;;
		esac
	done | awk '/^Package: /{print $2}' | sort -u >"$out"

	# Os .deb do próprio projeto contam como disponíveis quando vão para a
	# imagem pelo mesmo repositório local.
	for deb in "$ROOT"/overlay/packages.chroot/*_all.deb \
		"$ROOT"/overlay/packages.chroot/*_amd64.deb; do
		[ -f "$deb" ] || continue
		dpkg-deb -f "$deb" Package >>"$out"
	done
	sort -u -o "$out" "$out"
}

check_index() {
	local pkg="$1" available="$2"
	shift 2
	local name missing=0
	for name in "$@"; do
		if ! grep -qxF -- "$name" "$available"; then
			echo "erro: $pkg: '$name' não existe no índice do trixie nem em packages.chroot." >&2
			missing=1
		fi
	done
	[ "$missing" -eq 0 ] || exit 1
}

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

# Compara o conteúdo dos metapacotes com as package-lists. A migração 0.2.0 só
# está correta se as duas fontes descrevem o mesmo conjunto: o metapacote é o
# que o apt enxerga, a lista é o que o live-build instala. Divergência aqui
# significa que a imagem e o sistema instalado saem diferentes.
#
# Mapeamento esperado:
#   00-roseus-desktop  -> Depends de roseus-desktop  + roseus-calculator/flectar-mail
#   10-roseus-dev      -> Depends de roseus-dev
#   20-roseus-live     -> Depends + Recommends de roseus-installer
# As listas 30-firmware e 40-apps continuam fora dos metapacotes.
audit_lists() {
	local fail=0
	local -a pairs=(
		"00-roseus-desktop:roseus-desktop"
		"10-roseus-dev:roseus-dev"
		"20-roseus-live:roseus-installer"
	)
	local pair list_name pkg list_file tmp_list tmp_deb
	for pair in "${pairs[@]}"; do
		list_name="${pair%%:*}"
		pkg="${pair##*:}"
		list_file="$ROOT/overlay/package-lists/${list_name}.list.chroot"
		if [ ! -f "$list_file" ]; then
			echo "erro: $list_file não existe." >&2
			fail=1
			continue
		fi
		tmp_list="$STAGE/audit-${pkg}.list"
		tmp_deb="$STAGE/${pkg}_${VERSION}_all.deb"
		sed 's/#.*//' "$list_file" | tr -d ' \r' | grep -v '^$' | sort -u >"$tmp_list"

		# Lista já migrada: contém só o nome do metapacote. Aí não há o que
		# comparar — o metapacote virou a fonte da verdade e a lista só o
		# referencia. O audit existe para o período de transição e para pegar
		# alguém que edite uma lista sem tocar no metapacote.
		if [ "$(wc -l <"$tmp_list")" -eq 1 ] && [ "$(cat "$tmp_list")" = "$pkg" ]; then
			echo "    ok  $list_name já migrada (só '$pkg')"
			continue
		fi
		# Lê o .deb recém-gerado em $STAGE, não o de $DEST: assim o audit
		# descreve o que este script acabou de produzir.
		{
			dpkg-deb -f "$tmp_deb" Depends 2>/dev/null | tr -d '\n'
			echo
			dpkg-deb -f "$tmp_deb" Recommends 2>/dev/null | tr -d '\n'
		} | tr ',' '\n' | sed 's/^[[:space:]]*//; s/[[:space:]]*$//' | grep -v '^$' | sort -u >"$STAGE/audit-${pkg}.deb.txt"
		# Os apps fora do Debian entram em roseus-desktop por desenho.
		if [ "$pkg" = "roseus-desktop" ]; then
				printf '%s\n' roseus-calculator flectar-mail roseus-welcome >>"$tmp_list"
				sort -u -o "$tmp_list" "$tmp_list"
			fi
		if ! diff -u --label "lista ${list_name}" --label "Depends $pkg" \
			"$tmp_list" "$STAGE/audit-${pkg}.deb.txt" >"$STAGE/audit-${pkg}.diff"; then
			echo "erro: $pkg divergiu de $list_name:" >&2
			cat "$STAGE/audit-${pkg}.diff" >&2
			fail=1
		else
			echo "    ok  $pkg == $list_name ($(wc -l <"$tmp_list") nomes)"
		fi
	done
	[ "$fail" -eq 0 ] || exit 1
}

AVAILABLE="$STAGE/available.txt"
if [ -n "$INDEX_DIR" ]; then
	build_available "$INDEX_DIR" "$AVAILABLE"
	echo "    índice: $INDEX_DIR ($(wc -l <"$AVAILABLE") nomes disponíveis)"
fi

[ "$CHECK_ONLY" -eq 1 ] || mkdir -p "$DEST"

echo "==> metapacotes Roseus $VERSION"
echo "    origem: $SRC"
[ "$CHECK_ONLY" -eq 1 ] && echo "    modo: --check (nada será gravado)" || echo "    destino: $DEST"

for pkg in "${PACKAGES[@]}"; do
	dir="$SRC/$pkg"
	tree="$STAGE/$pkg"

	if [ ! -f "$dir/packages" ]; then
		echo "erro: $dir/packages não existe." >&2
		exit 1
	fi

	read_names "$dir/packages" "$STAGE/$pkg.deps" || exit 1
	read_names "$dir/recommends" "$STAGE/$pkg.recs" || exit 1
	mapfile -t deps <"$STAGE/$pkg.deps"
	mapfile -t recs <"$STAGE/$pkg.recs"

	if [ ${#deps[@]} -eq 0 ]; then
		echo "erro: $pkg não tem nenhum pacote em Depends." >&2
		exit 1
	fi

	# Um nome repetido no mesmo campo é erro de edição, não escolha.
	for field in deps recs; do
		dup="$(sort "$STAGE/$pkg.$field" | uniq -d)"
		if [ -n "$dup" ]; then
			echo "erro: $pkg: nome repetido em $field: $dup" >&2
			exit 1
		fi
	done

	if [ -n "$INDEX_DIR" ]; then
		check_index "$pkg/Depends" "$AVAILABLE" "${deps[@]}"
		if [ ${#recs[@]} -gt 0 ]; then
			check_index "$pkg/Recommends" "$AVAILABLE" "${recs[@]}"
		fi
	fi

	mkdir -p "$tree/DEBIAN" "$tree/usr/share/doc/$pkg"

	summary=""
	case "$pkg" in
		roseus-desktop)
			summary="Roseus Linux - ambiente desktop Cinnamon e aplicativos base"
			body="Instala o ambiente grafico da Roseus Linux: Cinnamon, LightDM com o
greeter da distro, sessao Xorg, rede, audio (PipeWire), impressao, fontes,
firewall, Timeshift e os utilitarios de disco.
.
Inclui os dois aplicativos que a distro empacota fora do Debian:
roseus-calculator (calculadora em Rust, substitui o gnome-calculator) e
flectar-mail (cliente de email nativo, substitui o Thunderbird).
.
Este pacote nao instala o instalador nem a toolchain de desenvolvimento; use
roseus-installer e roseus-dev para isso."
			;;
		roseus-dev)
			summary="Roseus Linux - toolchain de desenvolvimento e virtualizacao"
			body="Toolchain completa da Roseus Linux: compiladores (gcc, clang, rustc,
golang, JDK), interpretadores, editores, utilitarios de terminal, containers
(docker, podman, buildah, skopeo), virtualizacao (QEMU, libvirt, virt-manager)
e diagnostico de rede.
.
Instalavel em cima de um Debian trixie comum: nada aqui depende da sessao
live."
			;;
		roseus-installer)
			summary="Roseus Linux - ferramentas de instalacao, disco e boot"
			body="Ferramentas que a Roseus Linux usa para instalar e para dar boot:
particionamento (parted, gdisk, dosfstools, mtools), sistemas de arquivos
(e2fsprogs, xfsprogs, btrfs-progs, f2fs-tools), criptografia (cryptsetup,
LVM, mdadm), initramfs, kernel e GRUB (BIOS e UEFI, com shim para Secure
Boot).
.
O instalador roseus-setup e o suporte a live (live-boot, live-config, live-tools) vem por
Recommends. O motor do instalador remove esses pacotes do sistema
instalado e, se estivessem em Depends, o apt removeria este metapacote junto e
o autoremove seguinte purgaria kernel e GRUB. Como o build usa
--apt-recommends true, a imagem live os recebe igual."
			;;
	esac

	{
		echo "Package: $pkg"
		echo "Version: $VERSION"
		echo "Architecture: all"
		echo "Section: metapackages"
		echo "Priority: optional"
		echo "Maintainer: $MAINTAINER"
		wrap_field Depends "${deps[@]}"
		if [ ${#recs[@]} -gt 0 ]; then
			wrap_field Recommends "${recs[@]}"
		fi
		echo "Homepage: $HOMEPAGE"
		# Description por último: a política manda campos de uma linha antes do
		# campo multilinha, e o dpkg-deb preserva a ordem do control.
		echo "Description: $summary"
		printf '%s\n' "$body" | sed 's/^/ /'
	} >"$tree/DEBIAN/control"

	# Installed-Size vem antes de Description: o dpkg-deb -f lê por linha de
	# controle e um campo depois do corpo multilinha continua válido, mas fica
	# fora de ordem e confunde quem lê o control.
	installed_size="$(du -sk --exclude=DEBIAN "$tree" | cut -f1)"
	control_tmp="$STAGE/$pkg.control"
	awk -v size="$installed_size" '
		/^Description: / && !done { print "Installed-Size: " size; done = 1 }
		{ print }
	' "$tree/DEBIAN/control" >"$control_tmp"
	mv -f "$control_tmp" "$tree/DEBIAN/control"

	# copyright obrigatório pela política; o projeto é MIT.
	{
		echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
		echo "Upstream-Name: roseus-linux"
		echo "Source: $HOMEPAGE"
		echo
		echo "Files: *"
		echo "Copyright: 2026 gnustella-lab"
		echo "License: MIT"
		echo " Permission is hereby granted, free of charge, to any person obtaining a"
		echo " copy of this software and associated documentation files (the \"Software\"),"
		echo " to deal in the Software without restriction, including without limitation"
		echo " the rights to use, copy, modify, merge, publish, distribute, sublicense,"
		echo " and/or sell copies of the Software, and to permit persons to whom the"
		echo " Software is furnished to do so, subject to the following conditions:"
		echo " ."
		echo " The above copyright notice and this permission notice shall be included in"
		echo " all copies or substantial portions of the Software."
		echo " ."
		echo " THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR"
		echo " IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,"
		echo " FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL"
		echo " THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER"
		echo " LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING"
		echo " FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER"
		echo " DEALINGS IN THE SOFTWARE."
	} >"$tree/usr/share/doc/$pkg/copyright"

	# changelog.Debian.gz: uma entrada por versão, com data fixa. O gzip -n
	# omite nome e mtime do cabeçalho, senão o arquivo muda a cada execução.
	{
		echo "$pkg ($VERSION) trixie; urgency=medium"
		echo
		echo "  * Metapacote gerado por scripts/build-metapackages.sh."
		echo "  * Depends derivado de resources/metapackages/$pkg/packages."
		echo
		printf ' -- %s  %s\n' "$MAINTAINER" "$(date -u -R -d "@$EPOCH")"
	} | gzip -9n >"$tree/usr/share/doc/$pkg/changelog.Debian.gz"

	chmod 0644 "$tree/DEBIAN/control" "$tree/usr/share/doc/$pkg/copyright" \
		"$tree/usr/share/doc/$pkg/changelog.Debian.gz"
	chmod 0755 "$tree/DEBIAN" "$tree/usr" "$tree/usr/share" "$tree/usr/share/doc" "$tree/usr/share/doc/$pkg"

	# mtime fixo em tudo que entra no .deb; sem isso o hash muda por execução.
	find "$tree" -exec touch -h -d "@$EPOCH" {} +

	deb="$STAGE/${pkg}_${VERSION}_all.deb"
	dpkg-deb --root-owner-group -Zxz --build "$tree" "$deb" >/dev/null

	# --- validação do artefato pronto, não da árvore que o gerou -----------
	got_pkg="$(dpkg-deb -f "$deb" Package)"
	got_ver="$(dpkg-deb -f "$deb" Version)"
	got_arch="$(dpkg-deb -f "$deb" Architecture)"
	if [ "$got_pkg" != "$pkg" ] || [ "$got_ver" != "$VERSION" ] || [ "$got_arch" != "all" ]; then
		echo "erro: $deb tem control inesperado ($got_pkg $got_ver $got_arch)." >&2
		exit 1
	fi

	# Compara o Depends lido de volta do .deb com a lista de entrada. É o que
	# pega erro de dobra de linha: se a quebra comer uma vírgula, o dpkg junta
	# dois nomes e a comparação falha.
	got_deps="$(dpkg-deb -f "$deb" Depends | tr -d '\n' | sed 's/, /,/g; s/,/\n/g' | sed 's/^ *//; s/ *$//')"
	want_deps="$(printf '%s\n' "${deps[@]}")"
	if [ "$got_deps" != "$want_deps" ]; then
		echo "erro: $pkg: Depends do .deb não bate com $dir/packages" >&2
		diff <(printf '%s\n' "$want_deps") <(printf '%s\n' "$got_deps") >&2 || true
		exit 1
	fi

	if [ ${#recs[@]} -gt 0 ]; then
		got_recs="$(dpkg-deb -f "$deb" Recommends | tr -d '\n' | sed 's/, /,/g; s/,/\n/g' | sed 's/^ *//; s/ *$//')"
		want_recs="$(printf '%s\n' "${recs[@]}")"
		if [ "$got_recs" != "$want_recs" ]; then
			echo "erro: $pkg: Recommends do .deb não bate com $dir/recommends" >&2
			exit 1
		fi
	fi

	echo "    ok  ${pkg}_${VERSION}_all.deb  (Depends: ${#deps[@]}, Recommends: ${#recs[@]})"

	if [ "$CHECK_ONLY" -eq 0 ]; then
		# Remove versões antigas do mesmo metapacote: o live-build publica
		# todos os .deb de packages.chroot como um repositório único e duas
		# versões do mesmo pacote deixam o apt escolher a maior.
		rm -f "$DEST/${pkg}"_*.deb
		cp -f "$deb" "$DEST/${pkg}_${VERSION}_all.deb"
	fi
done

if [ "$AUDIT_LISTS" -eq 1 ]; then
	echo
	echo "==> conferindo contra overlay/package-lists/"
	audit_lists
fi

if [ "$CHECK_ONLY" -eq 0 ]; then
	echo
	echo "pacotes prontos em $DEST:"
	ls -1 "$DEST"/roseus-{desktop,dev,installer}_*.deb
	echo
	echo "sha256:"
	(cd "$DEST" && sha256sum roseus-{desktop,dev,installer}_*.deb)
fi
