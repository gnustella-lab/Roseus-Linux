#!/usr/bin/env bash
# Roseus Linux — coleta reproduzível de métricas de desempenho.
#
# Roda dentro de uma sessão Roseus (live em QEMU ou sistema instalado) e grava
# um retrato textual com o tempo de boot, unidades systemd, memória, swap/zram,
# sysctl, journal, processos e tamanho/arranque dos apps próprios. Também roda
# num Debian comum para sanidade das partes que existirem (as ausentes viram
# "ausente" em vez de derrubar o script).
#
# Uso:
#   scripts/benchmark.sh                    # imprime na saída padrão
#   scripts/benchmark.sh --out arquivo.txt  # grava e imprime
#
# Para a matriz 0.7.0: rodar antes/depois no mesmo QEMU/ISO e anexar o
# resultado em docs/evidencias/otimizacao-0.7.0/.
set -uo pipefail

OUT=""
while [ $# -gt 0 ]; do
	case "$1" in
		--out)
			OUT="${2:?--out exige um arquivo}"
			shift 2
			;;
		-h | --help)
			sed -n '2,18p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
			exit 0
			;;
		*)
			echo "erro: argumento desconhecido: $1" >&2
			exit 2
			;;
	esac
done

if [ -n "$OUT" ]; then
	mkdir -p "$(dirname "$OUT")"
	exec > >(tee "$OUT")
fi

emit() { printf '%s\n' "$*"; }
have() { command -v "$1" >/dev/null 2>&1; }
val_or_missing() {
	if [ -r "$1" ]; then
		tr -d '\n' <"$1" 2>/dev/null || true
	else
		printf 'ausente'
	fi
}

emit "# Roseus Linux — benchmark"
emit "timestamp_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
emit "hostname=$(cat /proc/sys/kernel/hostname 2>/dev/null || echo desconhecido)"
if [ -r /etc/os-release ]; then
	# shellcheck disable=SC1091
	. /etc/os-release
	emit "os=${PRETTY_NAME:-desconhecido}"
fi
emit "kernel=$(uname -r)"
if [ -r /proc/uptime ]; then
	emit "uptime_s=$(awk '{print $1}' /proc/uptime)"
fi

emit ""
emit "## Boot / systemd"
if have systemd-analyze; then
	emit "systemd_analyze=$(systemd-analyze 2>/dev/null | head -1 || echo ausente)"
	emit "systemd_critical_chain_end=$(systemd-analyze critical-chain --no-pager 2>/dev/null | tail -1 || echo ausente)"
else
	emit "systemd_analyze=ausente"
fi
if have systemctl; then
	emit "units_running=$(systemctl list-units --type=service --state=running --no-pager --no-legend 2>/dev/null | wc -l | tr -d ' ')"
	emit "units_failed=$(systemctl --failed --no-pager --no-legend 2>/dev/null | wc -l | tr -d ' ')"
	emit "units_masked=$(systemctl list-unit-files --state=masked --no-pager --no-legend 2>/dev/null | wc -l | tr -d ' ')"
fi
if have dpkg-query; then
	emit "packages_installed=$(dpkg-query -f '${binary:Package}\n' -W 2>/dev/null | wc -l | tr -d ' ')"
fi

emit ""
emit "## Memória e swap"
if [ -r /proc/meminfo ]; then
	awk '/^MemTotal:|^MemAvailable:|^SwapTotal:|^SwapFree:/{printf "%s=%s kB\n", tolower($1), $2}' /proc/meminfo | sed 's/://g'
fi
if [ -r /proc/swaps ]; then
	emit "swaps:"
	sed '1s/^/  /; 2,$s/^/  /' /proc/swaps
fi
if have swapon; then
	emit "swap_devices=$(swapon --show=NAME,SIZE,PRIORITY --noheadings 2>/dev/null | tr '\n' ';' || true)"
fi
if [ -r /sys/block/zram0/comp_algorithm ]; then
	emit "zram_comp_algorithm=$(tr -d '\n' < /sys/block/zram0/comp_algorithm)"
	emit "zram_disksize=$(val_or_missing /sys/block/zram0/disksize)"
	emit "zram_mm_stat=$(val_or_missing /sys/block/zram0/mm_stat)"
else
	emit "zram=ausente"
fi

emit ""
emit "## Kernel / sysctl"
for key in vm.swappiness vm.page-cluster vm.vfs_cache_pressure vm.watermark_boost_factor vm.watermark_scale_factor; do
	path="/proc/sys/${key//./\/}"
	emit "${key}=$(val_or_missing "$path")"
done

emit ""
emit "## Journal"
if have journalctl; then
	emit "journal_disk_usage=$(journalctl --disk-usage 2>/dev/null | tail -1 || echo ausente)"
else
	emit "journal_disk_usage=ausente"
fi

emit ""
emit "## Processos"
emit "process_count=$(ps -e --no-headers 2>/dev/null | wc -l | tr -d ' ')"
if have ps; then
	emit "top_rss_kb:"
	ps -eo rss=,comm= --sort=-rss 2>/dev/null | head -6 | sed 's/^/  /'
fi

emit ""
emit "## Apps próprios (tamanho e arranque de --version)"
for app in roseus-welcome roseus-calculator roseus-monitor roseus-disk roseus-setup; do
	bin="$(command -v "$app" 2>/dev/null || true)"
	if [ -z "$bin" ]; then
		emit "${app}_binary=ausente"
		continue
	fi
	emit "${app}_binary_bytes=$(stat -c%s "$bin" 2>/dev/null || echo '?')"
	if "$bin" --version >/dev/null 2>&1; then
		total_ns=0
		for _ in 1 2 3 4 5; do
			t0=$(date +%s%N)
			"$bin" --version >/dev/null 2>&1 || true
			t1=$(date +%s%N)
			total_ns=$((total_ns + t1 - t0))
		done
		emit "${app}_version_avg_ms=$(awk -v ns="$total_ns" 'BEGIN {printf "%.2f", ns / 5000000}')"
	else
		emit "${app}_version_avg_ms=falhou"
	fi
done

emit ""
emit "fim"
