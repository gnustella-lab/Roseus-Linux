#!/usr/bin/env bash
# QA de runtime da Calculadora Roseus numa sessao X11 virtual (Xvfb), sem GPU
# fisica: usa o adapter de CPU lavapipe (Mesa Vulkan) forçado por VK_ICD_FILENAMES
# para os caminhos "sem GPU".
#
# O que valida (com os binarios ja' instalados no PATH, ex.: o .deb do CI):
#   1. --probe-gpu sai 42 quando so' existe adapter de CPU (lavapipe);
#   2. a UI GTK de fallback abre janela, aceita teclado fisico (xdotool),
#      calcula 2+3*4 com Enter e copia 14 com Ctrl+C (xclip);
#   3. o launcher em `auto`, com lavapipe, cai na UI GTK (executa o binario
#      roseus-calculator-gtk), avisa no stderr e a janela abre;
#   4. o launcher com --ui=glass forca a UI de vidro sobre lavapipe, abre
#      janela, calcula 7*6 com Enter e copia 42 com Ctrl+C;
#   5. --capture headless da UI de vidro gera os quatro BMPs.
#
# Requer (Debian trixie): Xvfb, xdotool, x11-utils (xdpyinfo/xwininfo), xclip,
# imagemagick (import), dbus (dbus-run-session), mesa-vulkan-drivers (lavapipe)
# e os tres binarios roseus-calculator{,-gtk,-glass} (no PATH ou em CALC_BIN_DIR).
# Uso: ./scripts/qa-calculator-x11.sh [dir-de-saida]
set -euo pipefail

OUT="${1:-$PWD/calculator-qa-out}"
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ] && command -v dbus-run-session >/dev/null 2>&1; then
    mkdir -p "$OUT"
    exec dbus-run-session -- "$0" "$@"
fi
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
export PATH="${CALC_BIN_DIR:+$CALC_BIN_DIR:}$PATH"

fail() {
    echo "FALHA: $*" >&2
    exit 1
}

for tool in Xvfb xdotool xwininfo xdpyinfo xclip import dbus-run-session; do
    command -v "$tool" >/dev/null 2>&1 || fail "$tool ausente (instale o pacote Debian correspondente)"
done
for bin in roseus-calculator roseus-calculator-gtk roseus-calculator-glass; do
    command -v "$bin" >/dev/null 2>&1 || fail "$bin nao esta no PATH${CALC_BIN_DIR:+ (CALC_BIN_DIR=$CALC_BIN_DIR)}"
done

# Forca o lavapipe: o CI hospedado nao tem GPU e o caminho "so' CPU" precisa
# ser deterministico mesmo se a maquina tiver outra ICD instalada.
LVP_ICD="$(ls /usr/share/vulkan/icd.d/lvp_icd*.json 2>/dev/null | head -n1 || true)"
[ -n "$LVP_ICD" ] || fail "ICD lavapipe ausente em /usr/share/vulkan/icd.d (instale mesa-vulkan-drivers)"
export VK_ICD_FILENAMES="$LVP_ICD"
export VK_DRIVER_FILES="$LVP_ICD"
export DISPLAY="${CALC_QA_DISPLAY:-:99}"
echo "== ambiente: DISPLAY=$DISPLAY ICD=$LVP_ICD =="

XVFB_PID=""
APP_PID=""
cleanup() {
    set +e
    [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null
    wait "$APP_PID" 2>/dev/null
    [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
    wait "$XVFB_PID" 2>/dev/null
}
trap cleanup EXIT

# Em container slim o diretorio de sockets do X pode nao existir ainda.
mkdir -p /tmp/.X11-unix 2>/dev/null || true
chmod 1777 /tmp/.X11-unix 2>/dev/null || true
Xvfb "$DISPLAY" -screen 0 1280x800x24 -nolisten tcp >"$OUT/xvfb.log" 2>&1 &
XVFB_PID=$!
for _ in $(seq 1 50); do
    if xdpyinfo -display "$DISPLAY" >/dev/null 2>&1; then break; fi
    sleep 0.2
done
xdpyinfo -display "$DISPLAY" >/dev/null 2>&1 || fail "Xvfb nao iniciou ($OUT/xvfb.log)"

start_app() {
    local log="$1"
    shift
    "$@" >"$OUT/$log.out" 2>"$OUT/$log.err" &
    APP_PID=$!
}

stop_app() {
    if [ -n "$APP_PID" ]; then
        kill "$APP_PID" 2>/dev/null || true
        wait "$APP_PID" 2>/dev/null || true
        APP_PID=""
    fi
}

# Espera uma janela visivel com o titulo exato e imprime o window id.
wait_window() {
    local title="$1" tries="${2:-60}" wid
    for _ in $(seq 1 "$tries"); do
        wid="$(xdotool search --onlyvisible --name "^${title}$" 2>/dev/null | head -n1 || true)"
        if [ -n "$wid" ]; then
            printf '%s' "$wid"
            return 0
        fi
        sleep 1
    done
    return 1
}

shot() {
    import -window root "$OUT/$1" 2>"$OUT/$1.err" || fail "import (captura $1) falhou"
}

# Digita no foco da janela, confirma com Enter e le' o clipboard apos Ctrl+C.
# Uso: calc_via_clipboard WID TEXTO ESPERADO LOG
calc_via_clipboard() {
    local wid="$1" text="$2" want="$3" log="$4" got=""
    # Sem gerenciador de janelas no Xvfb: XSetInputFocus direto (windowfocus;
    # windowactivate dependeria de EWMH e nao existe).
    xdotool windowfocus "$wid" || true
    sleep 0.4
    xdotool type --clearmodifiers --delay 50 "$text"
    xdotool key --clearmodifiers Return
    sleep 0.8
    xdotool key --clearmodifiers ctrl+c
    for _ in $(seq 1 10); do
        sleep 0.3
        got="$(timeout 5 xclip -o -selection clipboard 2>/dev/null || true)"
        [ "$got" = "$want" ] && break
    done
    printf '%s' "$got" >"$OUT/$log"
    [ "$got" = "$want" ] || fail "clipboard apos '$text' + Enter + Ctrl+C: esperado '$want', veio '$got'"
}

# --- 1. sonda de GPU: so' lavapipe -> codigo 42 -----------------------------
echo "== 1. probe de GPU (lavapipe/CPU) =="
set +e
roseus-calculator-glass --probe-gpu >"$OUT/probe.out" 2>"$OUT/probe.err"
probe_code=$?
set -e
echo "probe exit=$probe_code (esperado 42)"
cat "$OUT/probe.out" "$OUT/probe.err" || true
[ "$probe_code" -eq 42 ] || fail "--probe-gpu deveria sair 42 com adapter de CPU (saiu $probe_code)"
grep -qi "CPU" "$OUT/probe.err" || fail "mensagem do --probe-gpu nao menciona o adapter de CPU"

# --- 2. UI GTK direta -------------------------------------------------------
echo "== 2. UI GTK direta (janela + teclado + Ctrl+C) =="
start_app gtk roseus-calculator-gtk --degrees
WID="$(wait_window Calculadora 60)" || {
    cat "$OUT/gtk.err" >&2 || true
    fail "janela da UI GTK nao abriu"
}
echo "janela GTK: $WID"
xwininfo -id "$WID" 2>/dev/null | sed -n '1,12p' | tee "$OUT/gtk-window.txt" || true
calc_via_clipboard "$WID" "2+3*4" "14" "gtk-clipboard.txt"
echo "GTK: 2+3*4 -> 14 (clipboard) ok"
shot "gtk-fallback.png"
stop_app

# --- 3. launcher auto com lavapipe -> fallback GTK --------------------------
echo "== 3. launcher auto + lavapipe (fallback GTK) =="
start_app auto roseus-calculator --degrees
WID="$(wait_window Calculadora 60)" || {
    cat "$OUT/auto.out" "$OUT/auto.err" >&2 || true
    fail "janela do fallback GTK nao abriu"
}
sleep 0.5
EXE="$(readlink "/proc/$APP_PID/exe" 2>/dev/null || true)"
case "$EXE" in
    *roseus-calculator-gtk*) ;;
    *) fail "auto com lavapipe deveria executar roseus-calculator-gtk (exe=$EXE)" ;;
esac
grep -q "UI de vidro" "$OUT/auto.err" || fail "launcher auto nao avisou o fallback no stderr"
echo "auto: fallback GTK ok (exe=$EXE)"
shot "auto-fallback.png"
stop_app

# --- 4. launcher --ui=glass sobre lavapipe ----------------------------------
echo "== 4. launcher --ui=glass + lavapipe (UI de vidro) =="
start_app glass roseus-calculator --ui=glass --degrees
WID="$(wait_window Calculadora 120)" || {
    cat "$OUT/glass.out" "$OUT/glass.err" >&2 || true
    fail "janela da UI de vidro nao abriu sobre lavapipe"
}
sleep 0.5
EXE="$(readlink "/proc/$APP_PID/exe" 2>/dev/null || true)"
case "$EXE" in
    *roseus-calculator-glass*) ;;
    *) fail "--ui=glass deveria executar roseus-calculator-glass (exe=$EXE)" ;;
esac
echo "glass: janela ok (exe=$EXE, adapter lavapipe)"
calc_via_clipboard "$WID" "7*6" "42" "glass-clipboard.txt"
echo "glass: 7*6 -> 42 (clipboard) ok"
shot "glass-result.png"
stop_app

# --- 5. captura headless da UI de vidro no lavapipe -------------------------
echo "== 5. --capture headless (lavapipe) =="
mkdir -p "$OUT/captures"
roseus-calculator-glass --capture "$OUT/captures" >"$OUT/capture.out" 2>"$OUT/capture.err"
count="$(find "$OUT/captures" -maxdepth 1 -name '*.bmp' | wc -l | tr -d ' ')"
[ "$count" -ge 4 ] || fail "--capture gerou $count BMPs (esperado 4)"
for bmp in "$OUT"/captures/*.bmp; do
    file "$bmp" | grep -q "PC bitmap" || fail "arquivo nao e' BMP: $bmp"
done
echo "capturas: $count BMPs em $OUT/captures"

echo
echo "QA X11 da calculadora: OK (probe=42, GTK=14, auto=fallback GTK, glass=42, captures=$count)"
