#!/usr/bin/env bash
# Compila o roseus-welcome e monta o .deb que entra na imagem.
#
# O app e Rust + GTK4 + libadwaita. O fonte vive em resources/welcome/ (este
# repositorio, nao um submodulo): a distro precisa poder reconstruir o proprio
# app a partir do que esta versionado.
#
#   ./scripts/build-welcome-deb.sh              # compila e grava em overlay/packages.chroot
#   ./scripts/build-welcome-deb.sh --skip-build # reaproveita o binario ja compilado
#   ./scripts/build-welcome-deb.sh --check      # so valida o .deb existente
#   ./scripts/build-welcome-deb.sh -o /tmp/out  # grava em outro diretorio
#   ROSEUS_WELCOME_SRC=/caminho ./scripts/build-welcome-deb.sh
#
# O .deb e deterministico: SOURCE_DATE_EPOCH fixo, dono root, mtime fixo em
# todas as entradas, tar comprimido com gzip e gzip -n no changelog — mesmo
# criterio de scripts/build-metapackages.sh. Duas execucoes seguidas com o
# mesmo binario produzem hashes identicos.
#
# Toolchain: o rustc do trixie e 1.85.1 e o Cargo.toml declara
# rust-version = "1.85"; gtk4 0.10.3 e libadwaita 0.8.1 compilam nessa versao.
# O host pode ter um rustc mais novo (1.100): o script fixa +1.85.1 para o
# binario sair igual ao do CI. Sobrescreva com ROSEUS_WELCOME_TOOLCHAIN=+1.100
# (ou vazio) se quiser o rustc padrao.
#
# Dependencias de build no host (Debian trixie tem todas em main):
#   cargo rustc build-essential pkg-config libgtk-4-dev libadwaita-1-dev
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SRC="${ROSEUS_WELCOME_SRC:-$ROOT/resources/welcome}"
DEST="$ROOT/overlay/packages.chroot"
VERSION="$(cat "$ROOT/VERSION")"
PKG=roseus-welcome
ARCH=amd64

# Data fixa para as entradas do .deb. 2020-01-01T00:00:00Z e o epoch padrao
# de builds reproduziveis; o dpkg-deb o respeita quando esta no ambiente.
EPOCH="${SOURCE_DATE_EPOCH:-1577836800}"
export SOURCE_DATE_EPOCH="$EPOCH"

# Toolchain: por padrao usamos o cargo do sistema, sem `+toolchain`. No trixie
# ele e o rustc 1.85.1 do apt, que NAO e rustup e por isso nao aceita
# `cargo +1.85.1` (falha com "Cargo does not handle +toolchain directives").
# Quem tem rustup e quer fixar a versao exporta ROSEUS_WELCOME_TOOLCHAIN.
TOOLCHAIN="${ROSEUS_WELCOME_TOOLCHAIN:-}"

SKIP_BUILD=0
CHECK_ONLY=0
for arg in "$@"; do
	case "$arg" in
		--skip-build) SKIP_BUILD=1 ;;
		--check) CHECK_ONLY=1; SKIP_BUILD=1 ;;
		-o | --out)
			echo "erro: use BUILD_WELCOME_DEST=/caminho para trocar o destino." >&2
			exit 1
			;;
		-h | --help)
			sed -n '2,26p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
			exit 0
			;;
		*)
			echo "erro: opcao desconhecida: $arg" >&2
			exit 1
			;;
	esac
done

DEB="$DEST/${PKG}_${VERSION}_${ARCH}.deb"

if [ "$CHECK_ONLY" -eq 1 ]; then
	if [ -f "$DEB" ]; then
		echo "ok    $DEB"
		dpkg-deb -f "$DEB" Package Version Architecture Depends
		exit 0
	fi
	echo "FALHA $DEB (ausente)" >&2
	exit 1
fi

if [ ! -f "$SRC/Cargo.toml" ]; then
	echo "erro: fonte do roseus-welcome nao encontrada em $SRC" >&2
	exit 1
fi
for f in "$SRC/data/org.roseus.Welcome.desktop" "$SRC/data/org.roseus.Welcome.svg" \
	"$SRC/data/roseus-welcome-autostart.desktop"; do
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
	echo "==> compilando o roseus-welcome (release, toolchain ${TOOLCHAIN:-padrao})"
	# CARGO_BUILD_JOBS=2: a maquina de build tem 2 nucleos; deixar o cargo
	# abrir um job por nucleo logico estoura a RAM antes de acelerar.
	# --locked: Cargo.lock versionado, entao a resolucao de crates nao muda
	# entre maquinas e o binario sai igual.
	(
		cd "$SRC"
		CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} build --release --locked
		if [ "${GITHUB_ACTIONS:-}" = true ]; then
			cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --release --locked
		fi
	)
fi

BIN="$SRC/target/release/roseus-welcome"
if [ ! -x "$BIN" ]; then
	echo "erro: binario nao encontrado em $BIN" >&2
	echo "  rode sem --skip-build, ou aponte ROSEUS_WELCOME_SRC para outra arvore." >&2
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
	"$TREE/etc/xdg/autostart" \
	"$TREE/usr/share/doc/$PKG"

install -m 0755 "$BIN" "$TREE/usr/bin/$PKG"
install -m 0644 "$SRC/data/org.roseus.Welcome.desktop" \
	"$TREE/usr/share/applications/org.roseus.Welcome.desktop"
install -m 0644 "$SRC/data/org.roseus.Welcome.svg" \
	"$TREE/usr/share/icons/hicolor/scalable/apps/org.roseus.Welcome.svg"
# O autostart e da SESSAO LIVE. O motor do instalador (cleanup.rs) remove este
# arquivo no sistema instalado, para a janela nao reaparecer a cada login. Ele
# viaja no pacote (e nao no overlay) porque assim o .deb instalado por `apt
# install roseus-welcome` num sistema qualquer tambem se comporta como o live.
install -m 0644 "$SRC/data/roseus-welcome-autostart.desktop" \
	"$TREE/etc/xdg/autostart/$PKG.desktop"

# Icone da distro para quem nao tem o icon theme Roseus instalado: o app usa
# "roseus-logo" e cai no hicolor quando o tema nao esta la.
if [ -f "$ROOT/overlay/includes.chroot/usr/share/icons/hicolor/256x256/apps/roseus.png" ]; then
	mkdir -p "$TREE/usr/share/icons/hicolor/256x256/apps"
	install -m 0644 "$ROOT/overlay/includes.chroot/usr/share/icons/hicolor/256x256/apps/roseus.png" \
		"$TREE/usr/share/icons/hicolor/256x256/apps/roseus.png"
fi

cat >"$TREE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Section: gnome
Priority: optional
Maintainer: Roseus Project <gnustella-lab@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$TREE" | cut -f1)
Depends: libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4)
Recommends: gnome-software, pkexec | policykit-1, pciutils
Suggests: dkms, fwupd
Homepage: https://roseus.stella404.tech/
Description: Boas-vindas à Roseus Linux
 Aplicativo de boas-vindas da Roseus Linux. Mostra a versao da distro (lida
 de /usr/lib/os-release), o estado dos drivers de video e rede da maquina,
 os atalhos do Cinnamon e os links do projeto, com um botao que abre o
 instalador.
 .
 O diagnostico de drivers e somente leitura: lspci -k, dkms status e
 fwupdmgr get-devices rodam como o usuario, sem sudo e sem pkexec. Nada e
 instalado e nenhuma senha e pedida ao abrir a janela.
 .
 Inclui autostart em /etc/xdg/autostart para a sessao ao vivo. No sistema
 instalado o instalador roseus-setup remove esse arquivo, entao a janela nao reaparece.
EOF

# postinst/prerm: o cache de icones e de aplicativos precisa ser atualizado
# quando o pacote entra ou sai. O desktop-file-utils ja tem trigger dpkg para
# /usr/share/applications, mas o icone em hicolor NAO tem trigger equivalente,
# entao aqui e o lugar certo (um hook de build seria redundante).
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

cat >"$TREE/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
# remove_on_upgrade: numa atualizacao o postinst seguinte regenera o cache,
# entao nao ha o que fazer aqui.
if [ "$1" = remove ] || [ "$1" = purge ]; then
	:
fi
exit 0
EOF

chmod 0755 "$TREE/DEBIAN/postinst" "$TREE/DEBIAN/prerm"

cat >"$TREE/usr/share/doc/$PKG/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: roseus-welcome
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
EOF

# changelog.Debian.gz com data fixa e gzip -n: o cabecalho nao guarda nome nem
# mtime, senao o arquivo mudaria a cada execucao.
{
	echo "$PKG ($VERSION) trixie; urgency=medium"
	echo
	echo "  * Aplicativo de boas-vindas da Roseus Linux."
	echo "  * Paginas Inicio, Drivers, Aplicativos, Atalhos e Sobre."
	echo "  * Deteccao de drivers somente leitura (lspci -k, dkms, fwupd)."
	echo "  * Autostart da sessao live; o instalador roseus-setup remove no sistema instalado."
	echo
	printf ' -- Roseus Project <gnustella-lab@users.noreply.github.com>  %s\n' \
		"$(date -u -R -d "@$EPOCH")"
} | gzip -9n >"$TREE/usr/share/doc/$PKG/changelog.Debian.gz"

chmod 0644 "$TREE/DEBIAN/control" "$TREE/usr/share/doc/$PKG/copyright" \
	"$TREE/usr/share/doc/$PKG/changelog.Debian.gz"

# mtime fixo em tudo que entra no .deb: sem isso o hash muda por execucao,
# mesmo com o conteudo identico.
find "$TREE" -exec touch -h -d "@$EPOCH" {} +

mkdir -p "$DEST"
rm -f "$DEST/${PKG}"_*.deb

# --root-owner-group: os arquivos tem de pertencer a root/root no .deb, e o
# build roda como usuario comum. -Zgzip porque o pacote e pequeno e o gzip
# com mtime zerado (via SOURCE_DATE_EPOCH) e o formato mais previsivel.
dpkg-deb --root-owner-group -Zgzip --build "$TREE" "$DEB" >/dev/null

# --- validacao do artefato pronto, nao da arvore que o gerou --------------
got_pkg="$(dpkg-deb -f "$DEB" Package)"
got_ver="$(dpkg-deb -f "$DEB" Version)"
got_arch="$(dpkg-deb -f "$DEB" Architecture)"
if [ "$got_pkg" != "$PKG" ] || [ "$got_ver" != "$VERSION" ] || [ "$got_arch" != "$ARCH" ]; then
	echo "erro: $DEB tem control inesperado ($got_pkg $got_ver $got_arch)." >&2
	exit 1
fi

# O autostart precisa de OnlyShowIn=X-Cinnamon e do Exec certo: se sair sem
# eles, a janela abre em qualquer sessao ou nao abre nunca.
for key in 'OnlyShowIn=X-Cinnamon;' 'X-GNOME-Autostart-enabled=true' 'Exec=roseus-welcome'; do
	if ! grep -qxF "$key" "$TREE/etc/xdg/autostart/$PKG.desktop"; then
		echo "erro: autostart sem '$key'." >&2
		exit 1
	fi
done

echo
echo "pacote pronto em $DEST:"
ls -1 "$DEST/${PKG}"_*.deb
echo
echo "sha256:"
(cd "$DEST" && sha256sum "$(basename "$DEB")")

# O runner já carrega o cache GTK desta crate. A calculadora reaproveita o
# mesmo target para launcher/calc-core/UI GTK (mesmas versões e features) e
# usa a toolchain 1.90 de ROSEUS_CALCULATOR_GLASS_TOOLCHAIN para a UI de vidro
# (resources/calculator-glass, wgpu/rust-glass); o .deb precisa existir antes
# da checagem de pacotes da ISO.
if [ "${GITHUB_ACTIONS:-}" = true ] && [ "$SKIP_BUILD" = 0 ]; then
	"$ROOT/scripts/build-calculator-deb.sh"
fi
