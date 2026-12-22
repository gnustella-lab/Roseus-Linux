#!/usr/bin/env bash
# Fragmento de verificacao: applet Roseus Dynamic Island (roseus-island@roseus).
# Executado por scripts/verify.sh a partir da raiz do repositorio.
# Contrato: sai 0 = ok; sai != 0 = falha. Uma linha por checagem, comecando
# com "ok    " ou "FALHA " (mesmo estilo do verify.sh).
#
# Cobre o que quebra a ilha sem aviso: applet fora do overlay, metadata sem
# role (o messageTray destroi a notificacao), schema sem as chaves que o applet
# le, atalho com id divergente, applet virando daemon paralelo do
# org.freedesktop.Notifications, classe de estilo sem regra no CSS e dconf
# apontando para o sino nativo ou duplicando a ilha.
set -uo pipefail

APPLET=overlay/includes.chroot/usr/share/cinnamon/applets/roseus-island@roseus
DCONF=overlay/includes.chroot/etc/dconf/db/local.d/00-roseus
HOOK=overlay/hooks/normal/9910-roseus-panel.hook.chroot
TEMPLATE=resources/theme/cinnamon.css.in
fail=0

erro() {
	printf 'FALHA %s (%s)\n' "$1" "$2"
	fail=1
}

# Consome o TSV estado<TAB>item<TAB>motivo do python. A saida e capturada
# antes (nao por process substitution): o retorno do python e checado e uma
# falha dele nao vira "tudo ok".
consumir() {
	local estado item motivo
	while IFS=$'\t' read -r estado item motivo; do
		[ -n "$estado" ] || continue
		if [ "$estado" = ok ]; then
			printf 'ok    %s\n' "$item"
		else
			erro "$item" "$motivo"
		fi
	done <<< "$1"
}

# ok se o arquivo contem o literal; senao FALHA com o motivo.
confere() {
	if grep -qF "$2" "$1"; then
		printf 'ok    %s\n' "$3"
	else
		erro "$1" "$4"
	fi
}

# ok se o arquivo existe e nao esta vazio.
exige() {
	if [ -s "$1" ]; then
		printf 'ok    %s\n' "$1"
	else
		erro "$1" "$2"
	fi
}

# --- arquivos e icones ----------------------------------------------------
if [ -d "$APPLET" ]; then
	printf 'ok    %s\n' "$APPLET"
else
	erro "$APPLET" "diretorio ausente; a ilha nao existe na imagem"
fi

for f in metadata.json settings-schema.json applet.js; do
	exige "$APPLET/$f" "ausente ou vazio"
done

# O Cinnamon so registra icons/ nos applets carregados; sem estes SVGs (e sem o
# applet nativo) o pill do topo fica sem sino.
for icone in empty low normal critical; do
	exige "$APPLET/icons/$icone-notif-symbolic.svg" "ausente ou vazio; o pill fica sem sino"
done

# --- metadata.json, settings-schema.json e dconf --------------------------
# O Cinnamon le JSON estrito; um arquivo invalido derruba o applet inteiro.
# enabled-applets e uma lista GVariant: comparar item a item evita aceitar
# 'xpanel2:center:0:roseus-island@roseus' e pega duplicatas.
[ -f "$DCONF" ] || erro "$DCONF" "ausente; a ilha nao entra no painel"
if [ -s "$APPLET/metadata.json" ] && [ -s "$APPLET/settings-schema.json" ]; then
	saida=$(python3 - "$APPLET" "$DCONF" <<'PY'
import ast
import json
import sys
from pathlib import Path

applet, dconf = Path(sys.argv[1]), Path(sys.argv[2])
def out(e, i, m=""):
    print("\t".join([e, i, m]))
def reporta(ok, item, motivo=""):
    out("ok" if ok else "falha", item, "" if ok else motivo)
def json_de(nome):
    alvo = applet / nome
    try:
        return json.loads(alvo.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        out("falha", str(alvo), "JSON invalido: %s" % exc)
def igual(v, e):
    # True nao pode passar por 1 e 6 nao pode passar por True.
    if isinstance(e, bool):
        return isinstance(v, bool) and v == e
    if isinstance(e, int):
        return isinstance(v, int) and not isinstance(v, bool) and v == e
    return v == e

meta = json_de("metadata.json")
if meta is not None:
    reporta(meta.get("uuid") == "roseus-island@roseus", "metadata.json uuid",
            "encontrado %r" % (meta.get("uuid"),))
    reporta(meta.get("role") == "notifications", "metadata.json role",
            "role=%r; sem role o messageTray destroi a notificacao" % (meta.get("role"),))

schema = json_de("settings-schema.json")
# (chave, tipo, default; None = nao checa default)
contrato = [
    ("suppressPopups", "switch", True),
    ("ignoreTransientNotifications", "switch", True),
    ("expandSeconds", "spinbutton", 6),
    ("showNotificationCount", "switch", True),
    ("showMedia", "switch", True),
    ("showProgress", "switch", True),
    ("showClock", "switch", False),
    ("keyOpen", "keybinding", "<Super>n"),
    ("keyFocus", "keybinding", "<Shift><Super>n"),
    ("keyClear", "keybinding", "<Shift><Super>c"),
    ("btnSystemSettings", "button", None),
]
if schema is not None:
    for chave, tipo, esperado in contrato:
        entrada = schema.get(chave)
        problema = None
        if not isinstance(entrada, dict):
            problema = "chave ausente"
        elif entrada.get("type") != tipo:
            problema = "type=%r, esperado %r" % (entrada.get("type"), tipo)
        elif esperado is not None and not igual(entrada.get("default"), esperado):
            problema = "default=%r, esperado %r" % (entrada.get("default"), esperado)
        reporta(problema is None, "settings-schema.json %s (%s)" % (chave, tipo),
                problema or "")

valores = {}
if dconf.exists():
    for linha in dconf.read_text(encoding="utf-8").splitlines():
        linha = linha.strip()
        if not linha or linha[0] in "#[" or "=" not in linha:
            continue
        chave, valor = linha.split("=", 1)
        chave = chave.strip()
        if "display-notifications" in chave:
            out("falha", "dconf %s" % chave,
                "o dconf nao pode gravar a chave do messageTray")
        try:
            valores[chave] = ast.literal_eval(valor.strip())
        except (ValueError, SyntaxError):
            valores[chave] = valor.strip()

if dconf.exists():
    posicao = "panel2:center:0:roseus-island@roseus"
    applets = valores.get("enabled-applets")
    if not isinstance(applets, list):
        out("falha", "enabled-applets", "nao e lista de strings legivel: %r" % (applets,))
    else:
        if applets.count(posicao) == 1:
            out("ok", "enabled-applets tem %s (uma vez)" % posicao)
        else:
            out("falha", "enabled-applets", "esperado %s uma vez, encontrado %r" % (
                posicao, [a for a in applets if "roseus-island@roseus" in str(a)]))
        for rotulo, achados in (
                ("entradas duplicadas",
                 sorted({a for a in applets if applets.count(a) > 1})),
                ("notifications@cinnamon.org",
                 [a for a in applets if "notifications@cinnamon.org" in str(a)]),
                ("workspace-switcher no painel 2",
                 [a for a in applets
                  if str(a).startswith("panel2:") and "workspace-switcher" in str(a)])):
            if achados:
                out("falha", "enabled-applets", "%s: %r" % (rotulo, achados))
            else:
                out("ok", "enabled-applets sem %s" % rotulo)

    # Dock do painel 1 com 56px, pill do painel 2 com 27px.
    for chave, esperados in (("panels-height", ("1:56", "2:27")),
                             ("panels-enabled", ("1:0:bottom", "2:0:top"))):
        lista = valores.get(chave)
        for esperado in esperados:
            if isinstance(lista, list) and esperado in lista:
                out("ok", "%s mantem %s" % (chave, esperado))
            else:
                out("falha", chave, "esperado %r, encontrado %r" % (esperado, lista))
PY
	) || erro "$APPLET" "python3 falhou ao ler metadata/schema/dconf"
	consumir "$saida"
fi

# --- applet.js: messageTray, atalhos e daemon -----------------------------
if [ -s "$APPLET/applet.js" ]; then
	js="$APPLET/applet.js"
	# O id do atalho e o contrato com o dconf: com outro id a tecla fica muda.
	for id in open clear focus; do
		confere "$js" "roseus-island-$id-" "applet.js registra o atalho roseus-island-$id-" \
			"nao registra o atalho roseus-island-$id-"
	done
	confere "$js" "notify-applet-update" "applet.js escuta notify-applet-update" \
		"nao escuta notify-applet-update; a ilha nao atualiza"
	confere "$js" "NotificationDestroyedReason" "applet.js usa NotificationDestroyedReason" \
		"sem NotificationDestroyedReason; a notificacao fica presa"

	# Um daemon proprio toma o nome do messageTray e as notificacoes param de
	# chegar ao Cinnamon.
	for ruim in Gio.bus_own_name Gio.bus_watch_name org.freedesktop.Notifications; do
		if grep -qF "$ruim" "$js"; then
			erro "$js" "menciona $ruim: daemon paralelo, nao applet"
		else
			printf 'ok    applet.js sem %s\n' "$ruim"
		fi
	done

	# display-notifications e preferencia do usuario (e o suppressPopups do
	# messageTray depende dela): o applet pode ler, nunca gravar.
	grava=$(python3 - "$js" <<'PY'
import re
import sys

fonte = open(sys.argv[1], encoding="utf-8").read()
padrao = r"\.set_(?:boolean|value|strv|string|int|double)\s*\(\s*['\"]display-notifications"
print("sim" if re.search(padrao, fonte) else "nao")
PY
	) || grava="erro ao ler"
	if [ "$grava" = nao ]; then
		printf 'ok    applet.js nao grava display-notifications\n'
	else
		erro "$js" "grava display-notifications ($grava); a chave e do usuario"
	fi
fi

# --- classes de estilo definidas no tema ---------------------------------
# O applet so aplica o nome da classe; quem desenha e o cinnamon.css. Classe
# sem regra nao da erro: o widget fica transparente. So literais entre aspas
# contam; ids de atalho terminam em "-" (prefixo + instance) e sao descartados,
# para um id nao ser cobrado como classe.
if [ -s "$APPLET/applet.js" ]; then
	if [ -s "$TEMPLATE" ]; then
		usadas=$(grep -oE "['\"]roseus-island[a-z0-9-]*['\"]" "$APPLET/applet.js" |
			tr -d "'\"" | grep -v -- '-$' | sort -u)
		definidas=$(grep -oE '\.roseus-island[A-Za-z0-9_-]*' "$TEMPLATE" |
			sed 's/^\.//' | sort -u)
		if [ -z "$usadas" ]; then
			erro "$APPLET/applet.js" "nenhuma classe roseus-island*; a ilha fica sem estilo"
		else
			faltando=0
			while read -r classe; do
				[ -n "$classe" ] || continue
				if ! grep -qxF "$classe" <<< "$definidas"; then
					erro "$TEMPLATE" "sem regra .$classe (usada no applet.js)"
					faltando=1
				fi
			done <<< "$usadas"
			[ "$faltando" -eq 0 ] &&
				printf 'ok    classes roseus-island do applet existem no tema\n'
		fi
	else
		erro "$TEMPLATE" "ausente; sem CSS a ilha desenha sem fundo"
	fi
fi

# --- hook do chroot -------------------------------------------------------
# O hook grava defaults de settings-schema no chroot. O applet entrega o
# proprio schema, entao keyFocus (ou a entrada da ilha) nao precisa aparecer
# no hook: basta a sintaxe, que roda como /bin/sh no chroot.
if [ -f "$HOOK" ]; then
	if command -v bash >/dev/null 2>&1; then
		if bash -n "$HOOK"; then
			printf 'ok    %s (sintaxe)\n' "$HOOK"
		else
			erro "$HOOK" "erro de sintaxe (bash -n)"
		fi
	else
		printf 'aviso: bash ausente; pulei a sintaxe do hook\n'
	fi
	# O applet entrega o proprio schema, entao keyFocus nao precisa estar no
	# hook. Se o hook tocar na ilha, tem de usar o UUID completo: o laco monta
	# '<nome>@cinnamon.org', que nunca alcanca roseus-island@roseus.
	if grep -qF "roseus-island@roseus" "$HOOK"; then
		printf 'ok    hook grava os defaults de roseus-island@roseus\n'
	elif grep -qF "'roseus-island'" "$HOOK"; then
		erro "$HOOK" "usa 'roseus-island' sem @roseus; o laco nao alcanca esse applet"
	else
		printf 'ok    hook nao mexe na ilha (defaults vem do schema do applet)\n'
	fi
	if grep -qF "display-notifications" "$HOOK"; then
		erro "$HOOK" "grava display-notifications; a chave e do usuario"
	else
		printf 'ok    hook nao grava display-notifications\n'
	fi
else
	erro "$HOOK" "ausente; os defaults da ilha nao chegam ao chroot"
fi

# --- sintaxe do applet.js -------------------------------------------------
# Sem gjs na maquina o parse fica para o build (o CI nao tem gjs). TextDecoder
# le os bytes como UTF-8: o arquivo tem acentos.
if [ -s "$APPLET/applet.js" ]; then
	if command -v gjs >/dev/null 2>&1; then
		if gjs -c '
			const [, dados] = imports.gi.GLib.file_get_contents(ARGV[0]);
			new Function(new TextDecoder("utf-8").decode(dados));
		' "$APPLET/applet.js" >/dev/null 2>&1; then
			printf 'ok    applet.js parseia no gjs\n'
		else
			erro "$APPLET/applet.js" "gjs rejeitou o arquivo (erro de sintaxe)"
		fi
	else
		printf 'aviso: gjs ausente; pulei o parse do applet.js\n'
	fi
fi

if [ "$fail" -ne 0 ]; then
	printf 'FALHA applet roseus-island tem problemas (veja acima)\n'
	exit 1
fi
printf 'ok    applet roseus-island completo\n'
exit 0
