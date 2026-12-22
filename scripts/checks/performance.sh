#!/usr/bin/env bash
# Fragmento de verificacao: otimizacoes de desempenho da 0.7.0.
# Executado por scripts/verify.sh a partir da raiz do repositorio.
# Contrato: sai 0 = ok; sai != 0 = falha. Escreve uma linha por checagem,
# comecando com "ok    " ou "FALHA " (mesmo estilo do verify.sh).
#
# Cobre o que precisa sobreviver ao squashfs/imagem instalada sem o build
# completo: configs de sysctl/journal/initramfs/zram, mascaras systemd, GRUB,
# compressao do squashfs, perfis release Rust, leitura preguicosa dos drivers
# no welcome e paralelismo do unsquashfs no instalador.
set -uo pipefail

fail=0
ok() { printf 'ok    %s\n' "$*"; }
erro() { printf 'FALHA %s\n' "$*"; fail=1; }

exige() {
	if [ -s "$1" ]; then ok "$1"; else erro "$1 (ausente ou vazio)"; fi
}

contem() {
	local arquivo="$1" texto="$2" motivo="$3"
	if [ -f "$arquivo" ] && grep -qF -- "$texto" "$arquivo"; then
		ok "$arquivo: $motivo"
	else
		erro "$arquivo: $motivo (procurei '$texto')"
	fi
}

SYSCTL=overlay/includes.chroot/etc/sysctl.d/90-roseus-performance.conf
JOURNAL=overlay/includes.chroot/etc/systemd/journald.conf.d/10-roseus-performance.conf
HOOK=overlay/hooks/normal/9950-roseus-performance.hook.chroot
GRUB=overlay/includes.chroot/etc/default/grub.d/10-roseus.cfg
META=resources/metapackages/roseus-desktop/packages
BENCH=scripts/benchmark.sh

exige "$SYSCTL"
contem "$SYSCTL" "vm.swappiness = 180" "swappiness para zram"
contem "$SYSCTL" "vm.page-cluster = 0" "page-cluster para zram"
contem "$SYSCTL" "vm.vfs_cache_pressure = 50" "cache de dentries/inodes"
contem "$SYSCTL" "vm.watermark_boost_factor = 0" "sem rajada de reclaim"
contem "$SYSCTL" "vm.watermark_scale_factor = 125" "watermark de reclaim"

exige "$JOURNAL"
contem "$JOURNAL" "Compress=yes" "journal comprimido"
contem "$JOURNAL" "SystemMaxUse=64M" "limite do journal persistente"
contem "$JOURNAL" "RuntimeMaxUse=32M" "limite do journal em memoria"
contem "$JOURNAL" "MaxRetentionSec=2week" "retencao maxima"

# O initramfs fica no padrão do trixie (zstd nível 9). O nível 3 foi
# medido no QEMU, não provou ganho e aumentava o initrd; não deve voltar sem
# uma medição que mostre o contrário.
if [ -e overlay/includes.chroot/etc/initramfs-tools/conf.d/99-roseus-fast.conf ]; then
	erro "initramfs: override de compressão voltou; medir antes de reintroduzir"
else
	ok "initramfs: padrão zstd nível 9 do trixie (sem override)"
fi

exige "$HOOK"
if sh -n "$HOOK" 2>/dev/null; then ok "$HOOK (sintaxe sh)"; else erro "$HOOK (sintaxe sh invalida)"; fi
if [ -x "$HOOK" ]; then ok "$HOOK (executavel)"; else erro "$HOOK (sem permissao de execucao)"; fi
contem "$HOOK" "ALGO=zstd" "zram com zstd"
contem "$HOOK" "PERCENT=50" "zram limitado a 50% da RAM"
contem "$HOOK" "PRIORITY=100" "zram como swap primario"
for unit in NetworkManager-wait-online.service systemd-udev-settle.service cups-browsed.service; do
	contem "$HOOK" "$unit" "unidade mascarada: $unit"
done
contem "$HOOK" "zramswap.service" "zramswap habilitado no multi-user.target"

contem "$META" "zram-tools" "metapacote roseus-desktop instala zram-tools"
if grep -qx 'zram-tools' "$META"; then
	ok "$META: zram-tools ativo (nao comentado)"
else
	erro "$META: zram-tools precisa estar em linha propria"
fi

contem "$GRUB" "GRUB_TIMEOUT=1" "menu do GRUB em 1 s"
contem "$GRUB" "GRUB_RECORDFAIL_TIMEOUT=1" "recordfail em 1 s"
contem "$GRUB" 'GRUB_BACKGROUND="/boot/grub/roseus-wallpaper.png"' "fundo do GRUB preservado"

# O squashfs fica em xz: o teste com zstd nivel 6 no CI gerou ISO de 4,13 GB
# (3 partes), acima do layout de 2 partes da release. A checagem impede que a
# opcao volte sem revisar o split/tamanho.
if grep -q -- '--chroot-squashfs-compression-type' auto/config; then
	erro "auto/config: compressao de squashfs mudou; revalidar tamanho da ISO e o split de 2 partes"
else
	ok "auto/config: squashfs no padrao xz (ISO cabe em 2 partes)"
fi
if sh -n auto/config 2>/dev/null; then ok "auto/config (sintaxe sh)"; else erro "auto/config (sintaxe sh invalida)"; fi

for cargo in resources/welcome/Cargo.toml resources/calculator/Cargo.toml resources/monitor/Cargo.toml resources/disk/Cargo.toml resources/voltar/Cargo.toml resources/ambiente/Cargo.toml resources/setup/Cargo.toml; do
	if grep -q '^\[profile.release\]' "$cargo"; then
		ok "$cargo: [profile.release]"
	else
		erro "$cargo: sem [profile.release]"
	fi
	for par in 'lto = true' 'codegen-units = 1' 'strip = true' 'panic = "abort"'; do
		contem "$cargo" "$par" "perfil release"
	done
done

DRIVERS=resources/welcome/src/pages/drivers.rs
contem "$DRIVERS" "connect_visible_child_name_notify" "varredura de drivers so ao abrir a pagina"
if [ -f "$DRIVERS" ] && grep -qE '^[[:space:]]*start\(\);' "$DRIVERS"; then
	erro "$DRIVERS: ainda chama start() incondicionalmente no build"
else
	ok "$DRIVERS: sem start() incondicional no build"
fi

UNPACK=resources/setup/crates/setup-engine/src/unpack.rs
contem "$UNPACK" '"-processors"' "unsquashfs paralelo"
contem "$UNPACK" "unpack_processors" "limite de processos do unsquashfs"

exige "$BENCH"
if bash -n "$BENCH" 2>/dev/null; then ok "$BENCH (sintaxe)"; else erro "$BENCH (sintaxe invalida)"; fi
if [ -x "$BENCH" ]; then ok "$BENCH (executavel)"; else erro "$BENCH (sem permissao de execucao)"; fi

exit "$fail"
