#!/usr/bin/env bash
# Roseus Linux — teste automatizado de boot do ISO live em QEMU headless.
#
# Sobe o ISO sem janela, com o kernel e o initrd extraídos da própria mídia e
# console no serial, e espera o prompt de login do live. Sai 0 quando o boot
# chega ao login dentro do timeout; sai 1 em kernel panic, queda no shell do
# initramfs, saída prematura do QEMU ou timeout. Linhas "[FAILED]" do systemd
# viram aviso (ou falha com --strict).
#
# O GRUB da mídia não é exercitado: o kernel é carregado direto pelo QEMU para
# poder acrescentar console=ttyS0. O que se prova é kernel + initramfs +
# live-boot + squashfs + systemd até o getty.
#
# Uso:
#   scripts/boot-test-qemu.sh [opções] [ISO]
#
# Opções:
#   --firmware bios|uefi  firmware da VM (padrão: bios; uefi usa OVMF)
#   --timeout SEG         tempo máximo até o login (padrão: 600)
#   --ram MIB             memória da VM (padrão: 2048)
#   --smp N               vCPUs (padrão: 2)
#   --accel auto|kvm|whpx|tcg  aceleração (padrão: auto = KVM se /dev/kvm)
#   --workdir DIR         onde ficam kernel, initrd e log (padrão: dist/boot-test)
#   --strict              falha também se o systemd imprimir "[FAILED]"
#   -h, --help            mostra esta ajuda
#
# Variáveis: QEMU (binário do qemu-system-x86_64), OVMF_CODE (firmware UEFI),
# BSDTAR (bsdtar alternativo; no Windows, C:/Windows/System32/tar.exe).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(cat "$ROOT/VERSION" 2>/dev/null || echo unknown)"

FIRMWARE="bios"
TIMEOUT=600
RAM=2048
SMP=2
ACCEL="auto"
WORKDIR="$ROOT/dist/boot-test"
STRICT=0
ISO=""

die() {
	echo "erro: $*" >&2
	exit 2
}

while [ $# -gt 0 ]; do
	case "$1" in
		--firmware) FIRMWARE="${2:?--firmware exige bios ou uefi}"; shift 2 ;;
		--timeout) TIMEOUT="${2:?--timeout exige segundos}"; shift 2 ;;
		--ram) RAM="${2:?--ram exige MiB}"; shift 2 ;;
		--smp) SMP="${2:?--smp exige um número}"; shift 2 ;;
		--accel) ACCEL="${2:?--accel exige um valor}"; shift 2 ;;
		--workdir) WORKDIR="${2:?--workdir exige um diretório}"; shift 2 ;;
		--strict) STRICT=1; shift ;;
		-h | --help)
			sed -n '2,28p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
			exit 0
			;;
		-*) die "opção desconhecida: $1" ;;
		*)
			[ -z "$ISO" ] || die "mais de um ISO informado"
			ISO="$1"
			shift
			;;
	esac
done

case "$FIRMWARE" in bios | uefi) ;; *) die "--firmware deve ser bios ou uefi" ;; esac
case "$ACCEL" in auto | kvm | whpx | tcg) ;; *) die "--accel deve ser auto, kvm, whpx ou tcg" ;; esac
[[ "$TIMEOUT" =~ ^[0-9]+$ ]] && [ "$TIMEOUT" -gt 0 ] || die "--timeout deve ser inteiro > 0"
[[ "$RAM" =~ ^[0-9]+$ ]] && [ "$RAM" -ge 1024 ] || die "--ram deve ser inteiro >= 1024"
[[ "$SMP" =~ ^[0-9]+$ ]] && [ "$SMP" -ge 1 ] || die "--smp deve ser inteiro >= 1"

ISO="${ISO:-$ROOT/dist/roseus-${VERSION}-amd64.iso}"
[ -f "$ISO" ] || die "ISO não encontrado: $ISO"

QEMU="${QEMU:-qemu-system-x86_64}"
command -v "$QEMU" >/dev/null 2>&1 || die "qemu-system-x86_64 não encontrado (instale qemu-system-x86 ou defina QEMU=)"

# Caminhos passados ao QEMU: no Git Bash/MSYS o QEMU é um .exe nativo e não
# entende /c/...; cygpath -m converte para C:/...
native() {
	if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi
}

mkdir -p "$WORKDIR"
KERNEL="$WORKDIR/vmlinuz"
INITRD="$WORKDIR/initrd.img"
LOG="$WORKDIR/serial-$FIRMWARE.log"
rm -f "$KERNEL" "$INITRD" "$LOG"

# --- kernel e initrd da própria mídia -------------------------------------
extract() {
	if command -v "${BSDTAR:-bsdtar}" >/dev/null 2>&1; then
		"${BSDTAR:-bsdtar}" -xf "$(native "$ISO")" -C "$(native "$WORKDIR")" live/vmlinuz live/initrd.img
	elif command -v xorriso >/dev/null 2>&1; then
		mkdir -p "$WORKDIR/live"
		xorriso -osirrox on -indev "$ISO" \
			-extract /live/vmlinuz "$WORKDIR/live/vmlinuz" \
			-extract /live/initrd.img "$WORKDIR/live/initrd.img" >/dev/null 2>&1
	elif command -v 7z >/dev/null 2>&1; then
		7z x -y -o"$WORKDIR" "$ISO" live/vmlinuz live/initrd.img >/dev/null
	else
		die "preciso de bsdtar, xorriso ou 7z para extrair o kernel do ISO"
	fi
	mv "$WORKDIR/live/vmlinuz" "$KERNEL"
	mv "$WORKDIR/live/initrd.img" "$INITRD"
	rmdir "$WORKDIR/live" 2>/dev/null || true
}
extract
[ -s "$KERNEL" ] && [ -s "$INITRD" ] || die "kernel/initrd não extraídos de $ISO"

# --- aceleração -------------------------------------------------------------
if [ "$ACCEL" = "auto" ]; then
	if [ -w /dev/kvm ]; then ACCEL=kvm; else ACCEL=tcg; fi
fi
case "$ACCEL" in
	kvm) accel=(-accel kvm -cpu host) ;;
	whpx) accel=(-accel whpx -cpu host) ;;
	tcg) accel=(-accel tcg,thread=multi -cpu max) ;;
esac

# --- firmware ---------------------------------------------------------------
firmware=()
if [ "$FIRMWARE" = "uefi" ]; then
	code="${OVMF_CODE:-}"
	if [ -z "$code" ]; then
		qemu_dir="$(dirname "$(command -v "$QEMU")")"
		for c in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd \
			/usr/share/qemu/OVMF.fd /usr/share/edk2/x64/OVMF_CODE.fd \
			"$qemu_dir/share/edk2-x86_64-code.fd"; do
			if [ -f "$c" ]; then code="$c"; break; fi
		done
	fi
	[ -n "$code" ] && [ -f "$code" ] || die "firmware OVMF não encontrado (instale ovmf ou defina OVMF_CODE=)"
	firmware=(-machine q35 -drive "if=pflash,format=raw,readonly=on,file=$(native "$code")")
fi

# Mesmos parâmetros do live (auto/config --bootappend-live), sem quiet/splash
# e com o console no serial.
APPEND="boot=live components username=roseus hostname=roseus locales=pt_BR.UTF-8 timezone=America/Sao_Paulo keyboard-layouts=br keyboard-variants=abnt2 console=tty0 console=ttyS0,115200n8"

echo "boot-test: ISO=$ISO firmware=$FIRMWARE accel=$ACCEL ram=${RAM}M timeout=${TIMEOUT}s"
start=$(date +%s)
"$QEMU" \
	-name roseus-boot-test \
	"${accel[@]}" \
	"${firmware[@]}" \
	-m "$RAM" -smp "$SMP" \
	-kernel "$(native "$KERNEL")" \
	-initrd "$(native "$INITRD")" \
	-append "$APPEND" \
	-drive "file=$(native "$ISO"),media=cdrom,readonly=on" \
	-netdev user,id=net0 -device virtio-net-pci,netdev=net0 \
	-display none -vga std \
	-serial "file:$(native "$LOG")" \
	-monitor none -no-reboot &
QPID=$!
trap 'kill "$QPID" 2>/dev/null || true' EXIT

result=""
while :; do
	sleep 2
	elapsed=$(( $(date +%s) - start ))
	if [ -f "$LOG" ]; then
		if grep -aqE 'Kernel panic|end Kernel panic' "$LOG"; then
			result="FAIL: kernel panic"
			break
		fi
		if grep -aqE '\(initramfs\)|Unable to find a medium containing a live file system' "$LOG"; then
			result="FAIL: caiu no initramfs (mídia live não encontrada)"
			break
		fi
		if grep -aqE '(^|[[:space:]])[a-z0-9-]+ login:' "$LOG"; then
			result="PASS"
			break
		fi
	fi
	if ! kill -0 "$QPID" 2>/dev/null; then
		result="FAIL: QEMU saiu antes do login"
		break
	fi
	if [ "$elapsed" -ge "$TIMEOUT" ]; then
		result="FAIL: timeout de ${TIMEOUT}s sem prompt de login"
		break
	fi
done
elapsed=$(( $(date +%s) - start ))
kill "$QPID" 2>/dev/null || true
wait "$QPID" 2>/dev/null || true
trap - EXIT

failed_units="$(grep -a '\[FAILED\]' "$LOG" 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g' | sort -u || true)"
failed_count=0
[ -n "$failed_units" ] && failed_count=$(printf '%s\n' "$failed_units" | wc -l)

echo "boot-test: log serial em $LOG"
echo "boot-test: tempo até o resultado: ${elapsed}s"
if [ "$failed_count" -gt 0 ]; then
	echo "boot-test: $failed_count linha(s) [FAILED] do systemd:"
	printf '%s\n' "$failed_units" | sed 's/^/  /'
	if [ "$STRICT" -eq 1 ] && [ "$result" = "PASS" ]; then
		result="FAIL: [FAILED] no systemd com --strict"
	fi
fi
echo "boot-test: $result"
[ "$result" = "PASS" ]
