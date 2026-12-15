#!/usr/bin/env bash
# Harness de QA E2E do instalador Roseus em QEMU (BIOS SeaBIOS e UEFI OVMF).
# Uso: scripts/qa-setup-qemu.sh [opcoes] [ISO]
# Ver docs/setup/QA-QEMU.md. Este script nao altera discos fisicos: usa somente
# uma imagem virtual dentro de --workdir (nunca /tmp).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(cat "$ROOT/VERSION" 2>/dev/null || echo unknown)"

FIRMWARE="bios"
RAM_MIB=2048
SMP=2
DISK_SIZE="16G"
DISK_FORMAT="qcow2"
WORKDIR="${ROSEUS_QA_WORKDIR:-${HOME:-/home/linuxuser}/.cache/roseus-setup-qa}"
DISK_IMAGE=""
SERIAL_LOG=""
MONITOR_SOCKET=""
DISPLAY_MODE="none"
RESOLUTION=""
TIMEOUT_SECS=3600
ACCEL="auto"
BOOT_MODE="iso"
NETWORK="none"
FRESH=0
DRY_RUN=0
OVMF_CODE_OPT=""
OVMF_VARS_OPT=""
ISO_ARG=""

usage() {
	cat <<'EOF'
Uso: scripts/qa-setup-qemu.sh [opcoes] [ISO]

ISO: caminho da ISO live (padrao: dist/roseus-<VERSION>-amd64.iso).
     Obrigatoria para --boot iso fora de --dry-run; ignorada em --boot disk.

Opcoes:
  --firmware bios|uefi     Firmware da VM (padrao: bios / SeaBIOS)
  --bios                   Atalho para --firmware bios
  --uefi                   Atalho para --firmware uefi (detecta OVMF)
  --ram MIB                Memoria RAM em MiB (padrao: 2048; ex.: 1536)
  --smp N                  Numero de vCPUs (padrao: 2)
  --disk-size SIZE         Tamanho da imagem virtual (padrao: 16G, esparsa)
  --disk-format qcow2|raw  Formato da imagem virtual (padrao: qcow2)
  --disk-image PATH        Caminho da imagem (padrao: <workdir>/disk.<fmt>)
  --workdir DIR            Diretorio de artefatos (padrao: $HOME/.cache/roseus-setup-qa)
                           Nunca use /tmp, /var/tmp ou /dev/shm.
  --serial-log PATH        Log do console serial (padrao: <workdir>/serial.log)
  --monitor-socket PATH    Socket do monitor HMP (padrao: <workdir>/monitor.sock)
  --display MODE           none|gtk|sdl|vnc=... (padrao: none)
  --resolution WxH         Ex.: 1024x600 (usa virtio-vga com xres/yres)
  --timeout SECS           Timeout total em segundos; 0 = sem timeout (padrao: 3600)
  --accel auto|kvm|tcg     Aceleracao (padrao: auto = KVM se /dev/kvm acessivel)
  --boot iso|disk          Iniciar pela ISO (padrao) ou pelo disco instalado
  --network none|user      Rede da VM (padrao: none, instalacao offline)
  --fresh                  Recria a imagem virtual (e o NVRAM OVMF) do zero
  --ovmf-code PATH         Sobrescreve o codigo OVMF (ex.: OVMF_CODE_4M.secboot.fd)
  --ovmf-vars PATH         Sobrescreve o template de variaveis OVMF
  --dry-run                Valida ferramentas e imprime o comando, sem executar
  -h, --help               Mostra esta ajuda

Exemplos:
  scripts/qa-setup-qemu.sh --dry-run
  scripts/qa-setup-qemu.sh --uefi --ram 1536 --dry-run
  scripts/qa-setup-qemu.sh --fresh dist/roseus-0.7.0-amd64.iso
  scripts/qa-setup-qemu.sh --boot disk --uefi --workdir "$HOME/.cache/roseus-setup-qa"
EOF
}

die() {
	echo "erro: $*" >&2
	exit 1
}
warn() {
	echo "aviso: $*" >&2
}
info() {
	echo "$*"
}

need_value() {
	[ "$#" -ge 2 ] && [ -n "$2" ] || die "opcao $1 exige um valor"
}

while [ "$#" -gt 0 ]; do
	case "$1" in
		--firmware)
			need_value "$@"; FIRMWARE="$2"; shift 2 ;;
		--bios)
			FIRMWARE="bios"; shift ;;
		--uefi)
			FIRMWARE="uefi"; shift ;;
		--ram)
			need_value "$@"; RAM_MIB="$2"; shift 2 ;;
		--smp)
			need_value "$@"; SMP="$2"; shift 2 ;;
		--disk-size)
			need_value "$@"; DISK_SIZE="$2"; shift 2 ;;
		--disk-format)
			need_value "$@"; DISK_FORMAT="$2"; shift 2 ;;
		--disk-image)
			need_value "$@"; DISK_IMAGE="$2"; shift 2 ;;
		--workdir)
			need_value "$@"; WORKDIR="$2"; shift 2 ;;
		--serial-log)
			need_value "$@"; SERIAL_LOG="$2"; shift 2 ;;
		--monitor-socket)
			need_value "$@"; MONITOR_SOCKET="$2"; shift 2 ;;
		--display)
			need_value "$@"; DISPLAY_MODE="$2"; shift 2 ;;
		--resolution)
			need_value "$@"; RESOLUTION="$2"; shift 2 ;;
		--timeout)
			need_value "$@"; TIMEOUT_SECS="$2"; shift 2 ;;
		--accel)
			need_value "$@"; ACCEL="$2"; shift 2 ;;
		--boot)
			need_value "$@"; BOOT_MODE="$2"; shift 2 ;;
		--network)
			need_value "$@"; NETWORK="$2"; shift 2 ;;
		--fresh)
			FRESH=1; shift ;;
		--ovmf-code)
			need_value "$@"; OVMF_CODE_OPT="$2"; shift 2 ;;
		--ovmf-vars)
			need_value "$@"; OVMF_VARS_OPT="$2"; shift 2 ;;
		--dry-run)
			DRY_RUN=1; shift ;;
		-h|--help)
			usage; exit 0 ;;
		--)
			shift
			while [ "$#" -gt 0 ]; do
				[ -z "$ISO_ARG" ] || die "mais de uma ISO informada"
				ISO_ARG="$1"; shift
			done ;;
		-*)
			die "opcao desconhecida: $1 (use --help)" ;;
		*)
			[ -z "$ISO_ARG" ] || die "mais de uma ISO informada"
			ISO_ARG="$1"; shift ;;
	esac
done

# --- Validacao de opcoes ---------------------------------------------------
case "$FIRMWARE" in bios|uefi) ;; *) die "--firmware deve ser bios ou uefi" ;; esac
case "$DISK_FORMAT" in qcow2|raw) ;; *) die "--disk-format deve ser qcow2 ou raw" ;; esac
case "$ACCEL" in auto|kvm|tcg) ;; *) die "--accel deve ser auto, kvm ou tcg" ;; esac
case "$BOOT_MODE" in iso|disk) ;; *) die "--boot deve ser iso ou disk" ;; esac
case "$NETWORK" in none|user) ;; *) die "--network deve ser none ou user" ;; esac
case "$DISPLAY_MODE" in
	none|gtk|sdl|vnc=*) ;;
	*) die "--display deve ser none, gtk, sdl ou vnc=... (ex.: vnc=:1)" ;;
esac

[[ "$RAM_MIB" =~ ^[0-9]+$ ]] && [ "$RAM_MIB" -ge 1024 ] || die "--ram deve ser um inteiro >= 1024 (MiB)"
[[ "$SMP" =~ ^[0-9]+$ ]] && [ "$SMP" -ge 1 ] || die "--smp deve ser um inteiro >= 1"
[[ "$TIMEOUT_SECS" =~ ^[0-9]+$ ]] || die "--timeout deve ser um inteiro >= 0 (segundos)"
if [ -n "$RESOLUTION" ]; then
	[[ "$RESOLUTION" =~ ^[0-9]+x[0-9]+$ ]] || die "--resolution deve ter o formato LARGURAxALTURA (ex.: 1024x600)"
	RES_W="${RESOLUTION%x*}"
	RES_H="${RESOLUTION#*x}"
fi
[[ "$DISK_SIZE" =~ ^[0-9]+[KMGT]?$ ]] && [ "${DISK_SIZE%%[KMGT]}" -gt 0 ] 	|| die "--disk-size deve ser um tamanho qemu-img, ex.: 16G ou 20480M"

size_to_mib() {
	local s="$1" n
	n="${s%%[KMGT]}"
	case "$s" in
		*T) echo $(( n * 1024 * 1024 )) ;;
		*G) echo $(( n * 1024 )) ;;
		*M) echo "$n" ;;
		*K) echo $(( (n + 1023) / 1024 )) ;;
		*) echo "$n" ;;
	esac
}

# Nunca permitir artefatos grandes em tmpfs (/tmp, /var/tmp, /dev/shm).
check_not_tmpfs() {
	local label="$1" path="$2"
	case "$path" in
		/tmp|/tmp/*|/var/tmp|/var/tmp/*|/dev/shm|/dev/shm/*)
			die "$label nao pode ficar em /tmp, /var/tmp ou /dev/shm (use --workdir em /home ou \$HOME/.cache)" ;;
	esac
}
check_not_tmpfs "--workdir" "$WORKDIR"
[ -n "$DISK_IMAGE" ] || DISK_IMAGE="$WORKDIR/disk.$DISK_FORMAT"
check_not_tmpfs "--disk-image" "$DISK_IMAGE"
[ -n "$SERIAL_LOG" ] || SERIAL_LOG="$WORKDIR/serial.log"
[ -n "$MONITOR_SOCKET" ] || MONITOR_SOCKET="$WORKDIR/monitor.sock"

if [ -z "$ISO_ARG" ]; then
	ISO="$ROOT/dist/roseus-${VERSION}-amd64.iso"
else
	ISO="$ISO_ARG"
fi

# --- Validacao de ferramentas ---------------------------------------------
command -v qemu-system-x86_64 >/dev/null 2>&1 	|| die "qemu-system-x86_64 nao encontrado (instale qemu-system-x86)"
command -v qemu-img >/dev/null 2>&1 	|| die "qemu-img nao encontrado (instale qemu-utils)"
if [ "$TIMEOUT_SECS" -gt 0 ]; then
	command -v timeout >/dev/null 2>&1 		|| die "timeout nao encontrado (coreutils) ou use --timeout 0"
fi

# OVMF (apenas para UEFI)
OVMF_CODE=""
OVMF_VARS_TEMPLATE=""
OVMF_VARS_COPY="$WORKDIR/OVMF_VARS.fd"
if [ "$FIRMWARE" = "uefi" ]; then
	if [ -n "$OVMF_CODE_OPT" ]; then
		[ -r "$OVMF_CODE_OPT" ] || die "OVMF code nao encontrado/legivel: $OVMF_CODE_OPT"
		OVMF_CODE="$OVMF_CODE_OPT"
		if [ -n "$OVMF_VARS_OPT" ]; then
			[ -r "$OVMF_VARS_OPT" ] || die "OVMF vars nao encontrado/legivel: $OVMF_VARS_OPT"
			OVMF_VARS_TEMPLATE="$OVMF_VARS_OPT"
		elif [[ "$OVMF_CODE_OPT" == *4M* ]]; then
			for cand in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/edk2/ovmf/OVMF_VARS_4M.fd; do
				[ -r "$cand" ] && { OVMF_VARS_TEMPLATE="$cand"; break; }
			done
		else
			for cand in /usr/share/OVMF/OVMF_VARS.fd /usr/share/edk2/ovmf/OVMF_VARS.fd; do
				[ -r "$cand" ] && { OVMF_VARS_TEMPLATE="$cand"; break; }
			done
		fi
	else
		for code_cand in 			/usr/share/OVMF/OVMF_CODE_4M.fd 			/usr/share/OVMF/OVMF_CODE.fd 			/usr/share/edk2/ovmf/OVMF_CODE.fd; do
			if [ -r "$code_cand" ]; then
				OVMF_CODE="$code_cand"
				break
			fi
		done
		[ -n "$OVMF_CODE" ] || die "OVMF nao encontrado em /usr/share/OVMF (OVMF_CODE_4M.fd/OVMF_CODE.fd); instale o pacote ovmf ou use --firmware bios"
		if [ -n "$OVMF_VARS_OPT" ]; then
			[ -r "$OVMF_VARS_OPT" ] || die "OVMF vars nao encontrado/legivel: $OVMF_VARS_OPT"
			OVMF_VARS_TEMPLATE="$OVMF_VARS_OPT"
		elif [[ "$OVMF_CODE" == *4M* ]]; then
			for cand in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/edk2/ovmf/OVMF_VARS_4M.fd; do
				[ -r "$cand" ] && { OVMF_VARS_TEMPLATE="$cand"; break; }
			done
		else
			for cand in /usr/share/OVMF/OVMF_VARS.fd /usr/share/edk2/ovmf/OVMF_VARS.fd; do
				[ -r "$cand" ] && { OVMF_VARS_TEMPLATE="$cand"; break; }
			done
		fi
	fi
fi

# --- Aceleracao -----------------------------------------------------------
KVM_ACCESSIBLE=0
if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
	KVM_ACCESSIBLE=1
fi
if [ "$ACCEL" = "auto" ]; then
	if [ "$KVM_ACCESSIBLE" -eq 1 ]; then
		EFFECTIVE_ACCEL="kvm"
	else
		EFFECTIVE_ACCEL="tcg"
	fi
elif [ "$ACCEL" = "kvm" ]; then
	[ "$KVM_ACCESSIBLE" -eq 1 ] || die "--accel kvm pedido, mas /dev/kvm nao esta acessivel (use --accel auto ou tcg)"
	EFFECTIVE_ACCEL="kvm"
else
	EFFECTIVE_ACCEL="tcg"
fi

# --- ISO ------------------------------------------------------------------
if [ "$BOOT_MODE" = "iso" ]; then
	if [ ! -f "$ISO" ]; then
		if [ "$DRY_RUN" -eq 1 ]; then
			warn "ISO nao existe (dry-run continuara): $ISO"
		else
			die "ISO nao encontrada: $ISO (construa a ISO em dist/ ou passe o caminho)"
		fi
	fi
fi

# --- Disco virtual --------------------------------------------------------
NEED_CREATE=0
if [ "$FRESH" -eq 1 ] || [ ! -e "$DISK_IMAGE" ]; then
	NEED_CREATE=1
fi
REQUIRED_MIB="$(size_to_mib "$DISK_SIZE")"
RESERVE_MIB=256

nearest_existing_dir() {
	local d="$1"
	while [ ! -d "$d" ]; do
		d="$(dirname "$d")"
		case "$d" in
			/|.) echo "/"; return ;;
		esac
	done
	echo "$d"
}

check_free_space() {
	local parent avail_kib needed_kib
	parent="$(nearest_existing_dir "$WORKDIR")"
	avail_kib="$(df -Pk "$parent" 2>/dev/null | awk 'NR==2 {print $4}')"
	if ! [[ "$avail_kib" =~ ^[0-9]+$ ]]; then
		warn "nao foi possivel ler espaco livre em $parent"
		return 0
	fi
	needed_kib=$(( (REQUIRED_MIB + RESERVE_MIB) * 1024 ))
	if [ "$avail_kib" -lt "$needed_kib" ]; then
		if [ "$DRY_RUN" -eq 1 ]; then
			warn "espaco livre insuficiente em $parent: $(( avail_kib / 1024 )) MiB < $(( needed_kib / 1024 )) MiB"
		else
			die "espaco livre insuficiente em $parent: $(( avail_kib / 1024 )) MiB < $(( needed_kib / 1024 )) MiB (imagem $DISK_SIZE esparsa + $RESERVE_MIB MiB de folga). Use --workdir em /home ou libere espaco"
		fi
	fi
}
if [ "$NEED_CREATE" -eq 1 ]; then
	check_free_space
fi

# --- Montagem do comando QEMU --------------------------------------------
QEMU_CMD=(qemu-system-x86_64)
QEMU_CMD+=(-m "$RAM_MIB")
QEMU_CMD+=(-smp "$SMP")
if [ "$EFFECTIVE_ACCEL" = "kvm" ]; then
	QEMU_CMD+=(-enable-kvm -cpu host)
else
	QEMU_CMD+=(-accel tcg,thread=multi)
fi

if [ "$FIRMWARE" = "uefi" ]; then
	if [ -n "$OVMF_VARS_TEMPLATE" ]; then
		QEMU_CMD+=(-drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE")
		QEMU_CMD+=(-drive "if=pflash,format=raw,file=$OVMF_VARS_COPY")
	else
		QEMU_CMD+=(-bios "$OVMF_CODE")
	fi
fi

QEMU_CMD+=(-display "$DISPLAY_MODE")
if [ -n "$RESOLUTION" ]; then
	QEMU_CMD+=(-device "virtio-vga,xres=$RES_W,yres=$RES_H")
else
	QEMU_CMD+=(-vga virtio)
fi
QEMU_CMD+=(-serial "file:$SERIAL_LOG")
QEMU_CMD+=(-monitor "unix:$MONITOR_SOCKET,server,nowait")

if [ "$BOOT_MODE" = "iso" ]; then
	QEMU_CMD+=(-drive "file=$ISO,media=cdrom,readonly=on")
	QEMU_CMD+=(-boot "order=d,menu=on")
else
	QEMU_CMD+=(-boot "order=c,menu=on")
fi
QEMU_CMD+=(-drive "file=$DISK_IMAGE,format=$DISK_FORMAT,if=virtio")

if [ "$NETWORK" = "none" ]; then
	QEMU_CMD+=(-nic none)
else
	QEMU_CMD+=(-netdev "user,id=net0")
	QEMU_CMD+=(-device "virtio-net-pci,netdev=net0")
fi

if [ "$TIMEOUT_SECS" -gt 0 ]; then
	RUN_CMD=(timeout --foreground --kill-after=30 "${TIMEOUT_SECS}s" "${QEMU_CMD[@]}")
else
	RUN_CMD=("${QEMU_CMD[@]}")
fi

print_cmd() {
	local out="" arg
	for arg in "$@"; do
		out+="$(printf '%q' "$arg") "
	done
	printf '%s\n' "${out% }"
}

if [ "$DRY_RUN" -eq 1 ]; then
	info "# qa-setup-qemu.sh --dry-run"
	info "# firmware: $FIRMWARE${OVMF_CODE:+ (OVMF: $OVMF_CODE)${OVMF_VARS_TEMPLATE:+ vars=$OVMF_VARS_TEMPLATE}}"
	info "# accel: $EFFECTIVE_ACCEL (KVM acessivel: $KVM_ACCESSIBLE)"
	info "# iso: $ISO ($([ "$BOOT_MODE" = iso ] && echo anexada || echo ignorada em --boot disk))"
	info "# disco: $DISK_IMAGE ($DISK_FORMAT $DISK_SIZE, $([ "$NEED_CREATE" -eq 1 ] && echo 'sera criado' || echo 'existente/reutilizado'))"
	info "# serial-log: $SERIAL_LOG"
	info "# monitor: $MONITOR_SOCKET"
	info "# timeout: $([ "$TIMEOUT_SECS" -gt 0 ] && echo "${TIMEOUT_SECS}s" || echo 'sem timeout')"
	info "# network: $NETWORK"
	[ "$FIRMWARE" = "uefi" ] && [ -n "$OVMF_VARS_TEMPLATE" ] && info "# OVMF vars (copia persistente): $OVMF_VARS_COPY <- $OVMF_VARS_TEMPLATE"
	print_cmd "${RUN_CMD[@]}"
	exit 0
fi

# --- Preparacao e execucao ------------------------------------------------
mkdir -p "$WORKDIR"
mkdir -p "$(dirname "$DISK_IMAGE")" "$(dirname "$SERIAL_LOG")" "$(dirname "$MONITOR_SOCKET")"

if [ "$FRESH" -eq 1 ]; then
	rm -f "$DISK_IMAGE" "$OVMF_VARS_COPY"
	NEED_CREATE=1
fi
if [ "$NEED_CREATE" -eq 1 ]; then
	info "[qa-setup-qemu] criando imagem $DISK_FORMAT $DISK_SIZE em $DISK_IMAGE"
	qemu-img create -f "$DISK_FORMAT" "$DISK_IMAGE" "$DISK_SIZE" >/dev/null
fi

if [ "$FIRMWARE" = "uefi" ] && [ -n "$OVMF_VARS_TEMPLATE" ] && [ ! -e "$OVMF_VARS_COPY" ]; then
	info "[qa-setup-qemu] copiando NVRAM OVMF para $OVMF_VARS_COPY"
	cp "$OVMF_VARS_TEMPLATE" "$OVMF_VARS_COPY"
fi

if [ -e "$MONITOR_SOCKET" ] || [ -S "$MONITOR_SOCKET" ]; then
	rm -f "$MONITOR_SOCKET"
fi

info "[qa-setup-qemu] firmware=$FIRMWARE accel=$EFFECTIVE_ACCEL boot=$BOOT_MODE"
info "[qa-setup-qemu] serial=$SERIAL_LOG monitor=$MONITOR_SOCKET"
info "[qa-setup-qemu] disco=$DISK_IMAGE"
set +e
"${RUN_CMD[@]}"
rc=$?
set -e
if [ "$rc" -eq 124 ]; then
	warn "QEMU encerrado pelo timeout de ${TIMEOUT_SECS}s (exit 124)"
elif [ "$rc" -ne 0 ]; then
	warn "QEMU terminou com codigo $rc"
fi
info "[qa-setup-qemu] serial=$SERIAL_LOG monitor=$MONITOR_SOCKET disco=$DISK_IMAGE"
exit "$rc"
