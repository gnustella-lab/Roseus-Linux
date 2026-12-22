#!/usr/bin/env bash
# Fragmento de verificacao: tema Cinnamon Roseus.
# Executado por scripts/verify.sh a partir da raiz do repositorio.
# Contrato: sai 0 = ok; sai != 0 = falha. Escreve uma linha por checagem,
# comecando com "ok    " ou "FALHA " (mesmo estilo do verify.sh).
set -uo pipefail

THEME=overlay/includes.chroot/usr/share/themes/Roseus
TEMPLATE=resources/theme/cinnamon.css.in
fail=0

erro() {
	printf 'FALHA %s (%s)\n' "$1" "$2"
	fail=1
}

# --- arquivos obrigatorios -------------------------------------------------
# Sem cinnamon.css o Cinnamon ignora o tema e usa o padrao; sem
# metacity-theme-3.xml algumas versoes caem para a decoracao padrao.
for f in \
	"$THEME/index.theme" \
	"$THEME/cinnamon/cinnamon.css" \
	"$THEME/metacity-1/metacity-theme-3.xml" \
	"$THEME/thumbnail.png"
do
	if [ -s "$f" ]; then
		printf 'ok    %s\n' "$f"
	else
		erro "$f" "ausente ou vazio: o tema nao aplica sem ele"
	fi
done

# --- index.theme: campos que o Cinnamon/cinnamon-settings leem -------------
if [ -f "$THEME/index.theme" ]; then
	check_key() {
		local linha=$1
		if grep -qxF "$linha" "$THEME/index.theme"; then
			printf 'ok    index.theme %s\n' "$linha"
		else
			erro "index.theme" "falta a linha '$linha'"
		fi
	}
	check_key 'Type=X-GNOME-Metatheme'
	check_key 'Name=Roseus'
	check_key 'GtkTheme=Roseus'
	check_key 'MetacityTheme=Roseus'
	check_key 'IconTheme=Roseus'
	check_key 'CursorTheme=Adwaita'
	check_key 'ButtonLayout=:minimize,maximize,close'
fi

# --- paleta: o CSS gerado nao pode ter token pendente ---------------------
if [ -f "$THEME/cinnamon/cinnamon.css" ]; then
	if grep -qE '@[A-Z_]+@' "$THEME/cinnamon/cinnamon.css"; then
		erro "$THEME/cinnamon/cinnamon.css" "token @NOME@ nao substituido"
	else
		printf 'ok    cinnamon.css sem token @NOME@ pendente\n'
	fi

	# Toda cor do CSS tem que vir da paleta. Como o gerador expande os tokens,
	# a garantia vem do template: se ele tem hexadecimal solto, a paleta nao
	# esta sendo a unica fonte de cor.
	if [ -f "$TEMPLATE" ]; then
		if grep -qE '#[0-9a-fA-F]{6}' "$TEMPLATE"; then
			erro "$TEMPLATE" "hexadecimal solto; use @TOKEN@ da paleta"
		else
			printf 'ok    cinnamon.css.in sem hexadecimal solto (so a paleta)\n'
		fi
	fi
fi

# --- assets que o CSS referencia -----------------------------------------
# Todo url("arquivo") do CSS precisa existir ao lado dele, senao o Cinnamon
# desenha um retangulo vazio no lugar do icone.
if [ -f "$THEME/cinnamon/cinnamon.css" ]; then
	faltando=0
	while read -r asset; do
		[ -z "$asset" ] && continue
		if [ ! -s "$THEME/cinnamon/$asset" ]; then
			erro "$THEME/cinnamon/$asset" "referenciado no CSS mas ausente"
			faltando=1
		fi
	done < <(grep -oE 'url\("[^"]+"\)' "$THEME/cinnamon/cinnamon.css" |
		sed 's/^url("//; s/")$//' | sort -u)
	if [ "$faltando" -eq 0 ]; then
		printf 'ok    todos os url() do cinnamon.css existem\n'
	fi
fi

# --- assets do metacity ---------------------------------------------------
if [ -f "$THEME/metacity-1/metacity-theme-3.xml" ]; then
	faltando=0
	while read -r asset; do
		[ -z "$asset" ] && continue
		if [ ! -s "$THEME/metacity-1/$asset" ]; then
			erro "$THEME/metacity-1/$asset" "referenciado no metacity-theme-3.xml mas ausente"
			faltando=1
		fi
	done < <(grep -oE 'filename="[^"]+"' "$THEME/metacity-1/metacity-theme-3.xml" |
		sed 's/^filename="//; s/"$//' | sort -u)
	if [ "$faltando" -eq 0 ]; then
		printf 'ok    todos os image filename do metacity existem\n'
	fi

	# Estrutura minima: sem estes elementos o Metacity recusa o arquivo.
	for tag in '<metacity_theme>' '<frame_style_set name="normal">' '<window type="normal"'; do
		if grep -qF "$tag" "$THEME/metacity-1/metacity-theme-3.xml"; then
			printf 'ok    metacity %s\n' "$tag"
		else
			erro "$THEME/metacity-1/metacity-theme-3.xml" "falta $tag"
		fi
	done
fi

# --- thumbnail 512x288 ----------------------------------------------------
if [ -s "$THEME/thumbnail.png" ]; then
	dim=$(python3 - "$THEME/thumbnail.png" <<'PY'
import struct, sys
with open(sys.argv[1], "rb") as fh:
    head = fh.read(24)
if head[:8] != b"\x89PNG\r\n\x1a\n":
    print("nao-png")
else:
    print("%dx%d" % struct.unpack(">II", head[16:24]))
PY
)
	if [ "$dim" = "512x288" ]; then
		printf 'ok    thumbnail.png 512x288\n'
	else
		erro "$THEME/thumbnail.png" "esperado 512x288, encontrado $dim"
	fi
fi

# --- o gerador reproduz o que esta no overlay ----------------------------
# Detecta CSS editado a mao: `make theme` seria um no-op.
if [ -f scripts/gen-theme.py ] && [ -f resources/theme/cinnamon.css.in ]; then
	if python3 scripts/gen-theme.py --check >/dev/null 2>&1; then
		printf 'ok    tema em sincronia com scripts/gen-theme.py\n'
	else
		erro "scripts/gen-theme.py" "overlay divergente do gerador; rode 'make theme'"
	fi
else
	erro "scripts/gen-theme.py" "gerador ou resources/theme/cinnamon.css.in ausente"
fi

# --- GTK3 e GTK4 ----------------------------------------------------------
# Adicionado pelo agente theme-gtk. O bloco Cinnamon acima e de outro dono e
# nao e alterado aqui. GTK quebra em silencio: um erro de parse so aparece no
# stderr do app e o widget cai para o estilo padrao, entao o que da para provar
# sem abrir janela e: arquivos presentes, sem @NOME@ pendente, sem url() orfao,
# sem PNG do Adwaita referenciado (nao existe em disco), paleta so da lista
# oficial, raio 6px e o gerador reproduzindo byte a byte o que esta no overlay.

for gtksub in gtk-3.0 gtk-4.0; do
	for gtkcss in gtk.css gtk-dark.css; do
		f="$THEME/$gtksub/$gtkcss"
		if [ -s "$f" ]; then
			printf 'ok    %s\n' "$f"
		else
			erro "$f" "ausente ou vazio: o GTK cai no Adwaita padrao"
		fi
	done
done

for gtksub in gtk-3.0 gtk-4.0; do
	for gtkcss in gtk.css gtk-dark.css; do
		f="$THEME/$gtksub/$gtkcss"
		[ -s "$f" ] || continue

		# Token de template nao substituido: o GTK descarta a regra inteira.
		if grep -qE '@[A-Z_]+@' "$f"; then
			erro "$f" "token @NOME@ nao substituido"
		fi

		# Todo url("x") precisa existir ao lado do CSS. Um caminho inexistente
		# nao e erro de parse: o GTK3 pinta o marcador de imagem quebrada
		# (#ff0000) no lugar do glifo, e ninguem percebe ate abrir a janela.
		orfaos=0
		while read -r asset; do
			[ -z "$asset" ] && continue
			case "$asset" in
				/*|http*) continue ;;
			esac
			if [ ! -s "$THEME/$gtksub/$asset" ]; then
				erro "$THEME/$gtksub/$asset" "referenciado no CSS mas ausente (vira retangulo vermelho)"
				orfaos=1
			fi
		done < <(grep -oE 'url\("[^"]+"\)' "$f" |
			sed 's/^url("//; s/")$//' | sort -u)
		[ "$orfaos" -eq 0 ] && printf 'ok    %s: todos os url() existem\n' "$f"

		# Nenhum asset do Adwaita pode ser referenciado: eles vivem como
		# GdkPixdata dentro da libgtk e nao existem em disco.
		if grep -qE 'url\("?assets/(check|dash|bullet)-(symbolic\.)?symbolic\.png' "$f"; then
			erro "$f" "referencia PNG do Adwaita (nao existe em disco)"
		fi

		# Hexadecimais fora da paleta oficial. Os tons de superficie sao
		# derivados por mistura, entao a checagem e por presenca da paleta,
		# nao por ausencia de qualquer outro hex. O acento e o rosa do Roseus
		# Seda (#e978a0); o laranja antigo nao pode sobrar em nenhum arquivo.
		for cor in 0e0e10 24262a 34363b e978a0 f2a0bd bd6383 0a84ff 5aa9ff f2f3f5 9a9ca3; do
			if grep -qi "#$cor" "$f"; then
				printf 'ok    %s usa #%s da paleta\n' "$f" "$cor"
			else
				erro "$f" "nao usa #$cor da paleta oficial"
			fi
		done

		if grep -qiE '#(ff6a2b|f25a18|ff8a57)' "$f"; then
			erro "$f" "ainda usa o laranja legado; o acento novo e #e978a0"
		else
			printf 'ok    %s sem laranja legado\n' "$f"
		fi

		# Raio 6px. Circulos/pilulas (50%/100%/9999px) e o 0 sao legitimos: o
		# switch e a scrollbar sao pill-shaped de proposito.
		if grep -oE 'border-radius: *[0-9.]+px' "$f" | grep -qvE ': *(0|6|9999)px$'; then
			erro "$f" "border-radius fora do padrao 6px"
		else
			printf 'ok    %s: raio 6px consistente\n' "$f"
		fi

		# Um tema que so troca cor de fundo deixa o resto cinza do Adwaita.
		for estado in ':hover' ':active' ':checked' ':disabled' ':focus'; do
			if grep -qF -- "$estado" "$f"; then
				printf 'ok    %s define %s\n' "$f" "$estado"
			else
				erro "$f" "sem estado $estado"
			fi
		done
	done
done

# O gerador tem de reproduzir exatamente o que esta versionado. Se alguem
# editar o CSS a mao, o proximo 'make theme' apaga a edicao em silencio.
if [ -f scripts/gen-theme-gtk.py ]; then
	if command -v gresource >/dev/null 2>&1 &&
		gresource list /usr/lib/x86_64-linux-gnu/libgtk-3.so.0 >/dev/null 2>&1; then
		tmpgtk="$(mktemp -d)"
		if python3 scripts/gen-theme-gtk.py --out "$tmpgtk" >/dev/null 2>&1; then
			dessinc=0
			for gtksub in gtk-3.0 gtk-4.0; do
				for gtkcss in gtk.css gtk-dark.css; do
					if ! cmp -s "$tmpgtk/$gtksub/$gtkcss" "$THEME/$gtksub/$gtkcss"; then
						erro "$THEME/$gtksub/$gtkcss" "divergente de scripts/gen-theme-gtk.py; rode o gerador"
						dessinc=1
					fi
				done
			done
			[ "$dessinc" -eq 0 ] && printf 'ok    gtk.css em sincronia com scripts/gen-theme-gtk.py\n'
		else
			erro "scripts/gen-theme-gtk.py" "nao rodou (veja a saida do script)"
		fi
		rm -rf "$tmpgtk"
	else
		printf 'aviso: gresource/libgtk-3 ausente; pulei a checagem de sincronia do GTK\n'
	fi
else
	erro "scripts/gen-theme-gtk.py" "gerador ausente; o CSS do GTK ficou sem origem reproduzivel"
fi

# --- modo claro -----------------------------------------------------------
python3 scripts/gen-theme-claro.py --check || fail=1
ESTILOS=overlay/includes.chroot/usr/share/cinnamon/styles.d/roseus.styles
if python3 - "$ESTILOS" <<'PY'
import json
import sys
from pathlib import Path

temas = Path("overlay/includes.chroot/usr/share/themes")
estilo, = json.load(open(sys.argv[1], encoding="utf-8"))["styles"]
for modo in ("dark", "light"):
    variante, = estilo[modo]
    assert (temas / variante["gtk"] / "gtk-3.0/gtk.css").is_file(), variante["gtk"]
    assert (temas / variante["cinnamon"] / "cinnamon/cinnamon.css").is_file(), variante["cinnamon"]
    # Configurações > Temas ignora o cursor "Adwaita" e descarta a variante.
    assert (temas.parent / "icons" / variante["cursor"] / "cursors").is_symlink(), variante["cursor"]
PY
then
	printf 'ok    %s oferece os modos escuro e claro\n' "$ESTILOS"
else
	erro "$ESTILOS" "invalido ou aponta para tema ausente"
fi

# --- integracao com os toolkits dos apps padrao --------------------------
# GTK cobre Nemo, Evince, EOG e os apps proprios. VLC/Qt e LibreOffice usam
# stacks proprias; sem abrir janela, da para provar que o skel e o /etc/xdg
# entregam o tema e a paleta, e que o CSS do libadwaita passa no parser do
# GTK4 (um erro de sintaxe ali derrubaria o CSS inteiro do app).

SKEL=overlay/includes.chroot/etc/skel
XDG=overlay/includes.chroot/etc/xdg
LIBCSS="$SKEL/.config/gtk-4.0/gtk.css"

for f in \
	"$SKEL/.config/gtk-3.0/settings.ini" \
	"$SKEL/.config/gtk-4.0/settings.ini" \
	"$LIBCSS" \
	"$SKEL/.xsessionrc"
do
	if [ -s "$f" ]; then
		printf 'ok    %s\n' "$f"
	else
		erro "$f" "ausente: usuario novo fica sem tema nos apps de toolkit"
	fi
done

for settings in "$SKEL/.config/gtk-3.0/settings.ini" "$SKEL/.config/gtk-4.0/settings.ini"; do
	[ -s "$settings" ] || continue
	for chave in 'gtk-theme-name=Roseus' 'gtk-icon-theme-name=Roseus' 'gtk-application-prefer-dark-theme=1'; do
		if grep -qxF "$chave" "$settings"; then
			printf 'ok    %s: %s\n' "$settings" "$chave"
		else
			erro "$settings" "falta '$chave'"
		fi
	done
done

# libadwaita ignora gtk-theme-name: o skel entrega as named colors, sem
# seletores, para nao sobrescrever o layout proprio de cada app.
if [ -s "$LIBCSS" ]; then
	for cor in e978a0; do
		if grep -qi "#$cor" "$LIBCSS"; then
			printf 'ok    libadwaita gtk.css usa #%s\n' "$cor"
		else
			erro "$LIBCSS" "nao usa #$cor da paleta"
		fi
	done
	if grep -qiE '#(ff6a2b|f25a18|ff8a57)' "$LIBCSS"; then
		erro "$LIBCSS" "ainda usa o laranja legado"
	fi

	if parse_out=$(python3 - "$LIBCSS" <<'PY'
import sys

try:
    import gi

    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk
except Exception as exc:  # GTK4 ausente no host do verify
    print("SKIP %s" % exc)
    sys.exit(0)

erros = []


def on_error(provider, section, error):
    erros.append(str(error))


provider = Gtk.CssProvider()
provider.connect("parsing-error", on_error)
with open(sys.argv[1], encoding="utf-8") as fh:
    provider.load_from_data(fh.read())
if erros:
    print("; ".join(erros))
    sys.exit(1)
PY
); then
		case "$parse_out" in
			SKIP*) printf 'aviso: GTK4 ausente; pulei o parse do gtk.css do libadwaita\n' ;;
			*) printf 'ok    libadwaita gtk.css parseia no GTK4 sem erro\n' ;;
		esac
	else
		erro "$LIBCSS" "GTK4 rejeitou o CSS: $parse_out"
	fi
fi

# Qt5/VLC e Qt6: qt5ct/qt6ct leem o conf do sistema e a paleta de 21 cores.
for qtdir in qt5ct qt6ct; do
	conf="$XDG/$qtdir/$qtdir.conf"
	scheme="$XDG/$qtdir/colors/Roseus.conf"
	for f in "$conf" "$scheme"; do
		if [ -s "$f" ]; then
			printf 'ok    %s\n' "$f"
		else
			erro "$f" "ausente: apps Qt caem no Fusion cinza"
		fi
	done
	[ -s "$conf" ] || continue
	for chave in 'style=Fusion' 'custom_palette=true' \
		"color_scheme_path=/etc/xdg/$qtdir/colors/Roseus.conf"; do
		if grep -qxF "$chave" "$conf"; then
			printf 'ok    %s: %s\n' "$conf" "$chave"
		else
			erro "$conf" "falta '$chave'"
		fi
	done
	[ -s "$scheme" ] || continue
	for cor in e978a0 24262a 5aa9ff; do
		if grep -qi "#ff$cor" "$scheme"; then
			printf 'ok    %s usa #%s\n' "$scheme" "$cor"
		else
			erro "$scheme" "nao usa #$cor da paleta"
		fi
	done
	if grep -qiE '#ff(ff6a2b|f25a18|ff8a57)' "$scheme"; then
		erro "$scheme" "ainda usa o laranja legado"
	fi
	if python3 - "$scheme" <<'PY'
import sys

for linha in open(sys.argv[1], encoding="utf-8"):
    if linha.startswith(("active_colors=", "disabled_colors=", "inactive_colors=")):
        nome, valores = linha.rstrip().split("=", 1)
        if len(valores.split(",")) != 21:
            print("%s com %d cores" % (nome, len(valores.split(","))))
            sys.exit(1)
PY
	then
		printf 'ok    %s: 21 cores por estado\n' "$scheme"
	else
		erro "$scheme" "lista de cores fora do formato QPalette (21)"
	fi
done

# xsessionrc e o ponto unico que exporta o toolkit para a sessao.
for chave in 'export QT_QPA_PLATFORMTHEME=qt5ct' 'export SAL_USE_VCLPLUGIN=gtk3'; do
	if grep -qxF "$chave" "$SKEL/.xsessionrc" 2>/dev/null; then
		printf 'ok    .xsessionrc: %s\n' "$chave"
	else
		erro "$SKEL/.xsessionrc" "falta '$chave'"
	fi
done

# --- branding do Calamares (legado; removido no cutover) -------------------
# O Calamares foi removido do overlay em T5-02 e o instalador roseus-setup tem
# tema proprio validado por setup.sh/gen-setup-tokens.py. Se algum resquicio
# do branding antigo ainda existir durante a transicao, ele nao pode trazer o
# laranja legado de volta; a ausencia em si e cobrada em setup.sh. -I ignora os
# PNG, que sao binarios e nao carregam hexadecimal de texto.
CALAMARES=overlay/includes.chroot/usr/share/calamares/branding
if [ -d "$CALAMARES" ]; then
	legado=0
	while IFS= read -r f; do
		[ -z "$f" ] && continue
		erro "$f" "ainda usa o laranja legado; o acento novo e #e978a0"
		legado=1
	done < <(grep -r -l -I -i -E '#(ff6a2b|f25a18|ff8a57)' "$CALAMARES")
	[ "$legado" -eq 0 ] && printf 'ok    branding do Calamares sem laranja legado\n'
else
	printf 'ok    branding do Calamares ausente (instalador roseus-setup)\n'
fi

# Os pacotes que fazem as configs valerem precisam estar no metapacote.
PKGS=resources/metapackages/roseus-desktop/packages
for pacote in qt5ct qt6ct; do
	if grep -qxF "$pacote" "$PKGS" 2>/dev/null; then
		printf 'ok    metapacote inclui %s\n' "$pacote"
	else
		erro "$PKGS" "falta $pacote: o conf do Qt fica sem efeito"
	fi
done

if [ "$fail" -ne 0 ]; then
	printf 'FALHA tema Roseus tem problemas (veja acima)\n'
	exit 1
fi

printf 'ok    tema Roseus completo\n'
exit 0
