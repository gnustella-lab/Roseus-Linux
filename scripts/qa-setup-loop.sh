#!/usr/bin/env bash
# qa-setup-loop.sh - QA seguro do armazenamento do instalador Roseus em loop devices.
#
# Exige root e ferramentas de armazenamento. NUNCA toca em discos reais:
# so opera em /dev/loop* criado por esta execucao, em imagem esparsa dentro de
# --workdir (padrao /home/roseus-qa-loop; /tmp e /dev/shm sao recusados), e
# limpa montagens, LUKS, LVM e loops em trap.
#
# O motor ainda nao tem modo CLI para instalar em loop device (o probe ignora
# loops, o alvo e fixo em /target e o squashfs padrao e o da midia live).
# Por isso o script valida o que e seguro sem execucao real do instalador e
# oferece --loop-plan para exercitar as ferramentas de armazenamento no loop.
# Ver docs/setup/QA-E2E.md.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"

usage() {
	cat <<'USAGE'
Uso: scripts/qa-setup-loop.sh [opções]

Executa QA seguro do instalador Roseus sem tocar em discos reais. Exige root
e as ferramentas de armazenamento (losetup, sgdisk ou sfdisk, mkfs.ext4,
mkfs.vfat ou mkfs.fat, cryptsetup, lvm2, mount/umount, mksquashfs, unsquashfs,
lsblk, blkid, partprobe, udevadm, wipefs).

Modos:
  (padrão)      Valida pré-requisitos, monta uma árvore squashfs mínima de
                teste e, se o binário do motor existir, testa --version,
                --help, --probe e a rejeição de --stdio com entrada inválida.
                Não cria loop devices e não executa instalação real.
  --loop-plan   Além dos testes seguros, cria imagem esparsa e loop device
                próprios em --workdir, cria GPT (EFI 64 MiB + raiz), formata
                vfat, LUKS1, LVM e ext4, monta, extrai o squashfs mínimo,
                imprime o plano JSON informativo e limpa tudo no trap.
                Não executa o instalador real (ver docs/setup/QA-E2E.md).

Opções:
  --workdir DIR    Diretório de trabalho (padrão: /home/roseus-qa-loop).
                   Nunca use /tmp ou /dev/shm para imagens grandes.
  --source DIR     Árvore fonte para o squashfs (precisa conter etc/os-release,
                   etc/passwd, usr/bin/bash e usr/bin/apt-get executável).
                   Se omitido, gera uma árvore mínima de teste.
  --engine PATH    Binário roseus-setup-engine (padrão: ROSEUS_SETUP_ENGINE,
                   target/release ou target/debug do workspace,
                   /usr/libexec/roseus-setup-engine ou PATH).
  --size-mib N     Tamanho aparente da imagem esparsa (padrão: 1024; mín: 256).
  --keep           Preserva imagem/squashfs/árvore do run para inspeção;
                   ainda desmonta, fecha LUKS/LVM e destaca os loops.
  --loop-plan      Ver acima.
  -h, --help       Mostra esta ajuda e sai 0 (não exige root).

Segurança:
  - Só opera em /dev/loop* criado por esta execução; dispositivos /dev/loop*
    pré-existentes não são tocados.
  - Recusa workdir em /tmp ou /dev/shm.
  - Armadilha (trap) desmonta pontos de montagem, remove VG/LV, fecha LUKS e
    destaca os loops mesmo em erro/interrupção.
  - Senhas de teste nunca aparecem em argv, ambiente, log ou saída.
    Este script NÃO chama o instalador para gravar em loop.

Limitação atual: o motor (roseus-setup-engine) ainda não oferece modo CLI
para instalar em loop device nem sobrescrever squashfs/alvo; --probe ignora
loop devices e o alvo é fixo em /target. Use --loop-plan para testar as
ferramentas de armazenamento com segurança; instalação completa exige ISO
live em QEMU/VM descartável. Detalhes em docs/setup/QA-E2E.md.
USAGE
}

die() { echo "erro: $*" >&2; exit 1; }
log() { printf '%s\n' "$*"; }

WORKDIR="/home/roseus-qa-loop"
SOURCE_DIR=""
ENGINE_ARG=""
SIZE_MIB=1024
LOOP_PLAN=0
KEEP=0

while [ "$#" -gt 0 ]; do
	case "$1" in
		-h|--help)
			usage
			exit 0
			;;
		--workdir)
			[ "$#" -ge 2 ] || die "--workdir exige um diretório"
			WORKDIR="$2"
			shift 2
			;;
		--workdir=*)
			WORKDIR="${1#*=}"
			shift
			;;
		--source)
			[ "$#" -ge 2 ] || die "--source exige um diretório"
			SOURCE_DIR="$2"
			shift 2
			;;
		--source=*)
			SOURCE_DIR="${1#*=}"
			shift
			;;
		--engine)
			[ "$#" -ge 2 ] || die "--engine exige um caminho"
			ENGINE_ARG="$2"
			shift 2
			;;
		--engine=*)
			ENGINE_ARG="${1#*=}"
			shift
			;;
		--size-mib)
			[ "$#" -ge 2 ] || die "--size-mib exige um número"
			SIZE_MIB="$2"
			shift 2
			;;
		--size-mib=*)
			SIZE_MIB="${1#*=}"
			shift
			;;
		--loop-plan)
			LOOP_PLAN=1
			shift
			;;
		--keep)
			KEEP=1
			shift
			;;
		--)
			shift
			[ "$#" -eq 0 ] || die "argumento posicional inesperado: $1"
			;;
		*)
			die "argumento desconhecido: $1 (use --help)"
			;;
	esac
done

[[ "$SIZE_MIB" =~ ^[0-9]+$ ]] || die "--size-mib deve ser um inteiro em MiB"
[ "$SIZE_MIB" -ge 256 ] || die "--size-mib mínimo é 256 (MiB)"

if [ "$(id -u)" -ne 0 ]; then
	die "execute como root (ex.: sudo $0 --loop-plan) em VM/container descartável"
fi

MISSING=()
need_tool() {
	command -v "$1" >/dev/null 2>&1 || MISSING+=("$1")
}
need_any_tool() {
	local label="$1"
	shift
	local tool
	for tool in "$@"; do
		if command -v "$tool" >/dev/null 2>&1; then
			return 0
		fi
	done
	MISSING+=("$label")
}

need_tool losetup
need_tool truncate
need_tool lsblk
need_tool blkid
need_tool wipefs
need_tool partprobe
need_tool udevadm
need_tool mount
need_tool umount
need_tool mountpoint
need_tool mksquashfs
need_tool unsquashfs
need_tool cryptsetup
need_tool pvcreate
need_tool vgcreate
need_tool lvcreate
need_tool vgchange
need_tool vgremove
need_tool pvremove
need_tool vgs
need_tool mkfs.ext4
need_any_tool "sgdisk|sfdisk" sgdisk sfdisk
need_any_tool "mkfs.vfat|mkfs.fat" mkfs.vfat mkfs.fat

if [ "${#MISSING[@]}" -gt 0 ]; then
	echo "erro: ferramentas obrigatórias ausentes: ${MISSING[*]}" >&2
	exit 1
fi

if command -v mkfs.vfat >/dev/null 2>&1; then
	MKFS_VFAT_CMD=(mkfs.vfat)
else
	MKFS_VFAT_CMD=(mkfs.fat)
fi

run_timeout() {
	local seconds="$1"
	shift
	if command -v timeout >/dev/null 2>&1; then
		timeout "$seconds" "$@"
	else
		"$@"
	fi
}

case "$WORKDIR" in
	"" )
		die "--workdir vazio"
		;;
	/tmp|/tmp/*|/dev/shm|/dev/shm/*)
		die "workdir em /tmp ou /dev/shm não é permitido; use /home/... (ex.: --workdir /home/roseus-qa-loop)"
		;;
esac
if [[ "$WORKDIR" != /* ]]; then
	WORKDIR="$PWD/$WORKDIR"
fi
mkdir -p "$WORKDIR" || die "não foi possível criar o diretório de trabalho: $WORKDIR"
WORKDIR="$(cd -- "$WORKDIR" && pwd -P)" || die "não foi possível resolver --workdir"
case "$WORKDIR" in
	/tmp|/tmp/*|/dev/shm|/dev/shm/*)
		die "workdir resolve para /tmp ou /dev/shm; escolha um diretório em /home"
		;;
esac
[ -w "$WORKDIR" ] || die "workdir sem permissão de escrita: $WORKDIR"

if [ -n "$SOURCE_DIR" ]; then
	[ -d "$SOURCE_DIR" ] || die "--source não é um diretório: $SOURCE_DIR"
	SOURCE_DIR="$(cd -- "$SOURCE_DIR" && pwd -P)" || die "não foi possível resolver --source"
	for rel in etc/os-release etc/passwd usr/bin/bash usr/bin/apt-get; do
		[ -e "$SOURCE_DIR/$rel" ] || die "--source não contém $rel"
	done
	[ -x "$SOURCE_DIR/usr/bin/bash" ] || die "--source/usr/bin/bash não é executável"
	[ -x "$SOURCE_DIR/usr/bin/apt-get" ] || die "--source/usr/bin/apt-get não é executável"
fi

RUN_DIR=""
IMAGE=""
SQUASHFS=""
SRC_DIR=""
LOOP=""
EFI_PART=""
ROOT_PART=""
MAPPER_NAME="roseusqa$$"
VG_NAME="roseusvg$$"
MAPPER_DEV=""
LV_DEV=""
MOUNTS=()
CREATED_LOOPS=()
CLEANUP_DONE=0
ENGINE_STATUS="SKIP"
LOOP_STATUS="NAO_SOLICITADO"

cleanup_resources() {
	local failed=0
	local i m loop try

	if [ "${#MOUNTS[@]}" -gt 0 ]; then
		for ((i = ${#MOUNTS[@]} - 1; i >= 0; i--)); do
			m="${MOUNTS[$i]}"
			[ -n "$m" ] || continue
			case "$m" in
				"$RUN_DIR"/mnt/*) ;;
				*)
					echo "aviso: ponto de montagem fora do run ignorado na limpeza: $m" >&2
					failed=1
					continue
					;;
			esac
			if command -v mountpoint >/dev/null 2>&1; then
				if mountpoint -q "$m" 2>/dev/null; then
					if ! umount "$m" >/dev/null 2>&1; then
						if ! umount -l "$m" >/dev/null 2>&1; then
							echo "aviso: falha ao desmontar $m" >&2
							failed=1
						fi
					fi
				fi
			else
				if grep -qF " $m " /proc/mounts 2>/dev/null; then
					if ! umount "$m" >/dev/null 2>&1; then
						if ! umount -l "$m" >/dev/null 2>&1; then
							echo "aviso: falha ao desmontar $m" >&2
							failed=1
						fi
					fi
				fi
			fi
		done
	fi
	MOUNTS=()

	if command -v vgs >/dev/null 2>&1 && vgs "$VG_NAME" >/dev/null 2>&1; then
		vgchange -an "$VG_NAME" >/dev/null 2>&1 || true
		if ! vgremove -ff -y "$VG_NAME" >/dev/null 2>&1; then
			if vgs "$VG_NAME" >/dev/null 2>&1; then
				echo "aviso: falha ao remover VG $VG_NAME" >&2
				failed=1
			fi
		fi
	fi

	if [ -n "$MAPPER_DEV" ] && [ -b "$MAPPER_DEV" ] && command -v pvremove >/dev/null 2>&1; then
		pvremove -ff -y "$MAPPER_DEV" >/dev/null 2>&1 || true
	fi

	if command -v cryptsetup >/dev/null 2>&1 && cryptsetup status "$MAPPER_NAME" >/dev/null 2>&1; then
		if ! cryptsetup close "$MAPPER_NAME" >/dev/null 2>&1; then
			if cryptsetup status "$MAPPER_NAME" >/dev/null 2>&1; then
				echo "aviso: falha ao fechar LUKS $MAPPER_NAME" >&2
				failed=1
			fi
		fi
	fi

	if [ "${#CREATED_LOOPS[@]}" -gt 0 ]; then
		for loop in "${CREATED_LOOPS[@]}"; do
			[ -n "$loop" ] || continue
			case "$loop" in
				/dev/loop[0-9]*) ;;
				*)
					echo "aviso: loop fora do padrão /dev/loopN não será destacado: $loop" >&2
					failed=1
					continue
					;;
			esac
			if losetup "$loop" >/dev/null 2>&1; then
				for try in 1 2 3; do
					losetup -d "$loop" >/dev/null 2>&1 || true
					if ! losetup "$loop" >/dev/null 2>&1; then
						break
					fi
					sleep 0.2 2>/dev/null || true
				done
				if losetup "$loop" >/dev/null 2>&1; then
					echo "aviso: falha ao destacar loop $loop" >&2
					failed=1
				fi
			fi
		done
	fi
	CREATED_LOOPS=()

	if [ "$KEEP" -eq 0 ] && [ "$failed" -eq 0 ] && [ -n "$RUN_DIR" ] && [ -d "$RUN_DIR" ]; then
		case "$RUN_DIR" in
			"$WORKDIR"/run-*)
				rm -rf -- "$RUN_DIR" || {
					echo "aviso: falha ao remover $RUN_DIR" >&2
					failed=1
				}
				;;
			*)
				echo "aviso: RUN_DIR inesperado, não removido: $RUN_DIR" >&2
				failed=1
				;;
		esac
	fi
	return "$failed"
}

on_exit() {
	local status=$?
	trap - EXIT INT TERM HUP
	if [ "$CLEANUP_DONE" -eq 0 ]; then
		if ! cleanup_resources; then
			echo "AVISO: limpeza incompleta; verifique loops, LUKS/LVM e montagens manualmente." >&2
			if [ "$status" -eq 0 ]; then
				status=1
			fi
		fi
	fi
	exit "$status"
}
trap on_exit EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

mkdir -p "$WORKDIR" || die "não foi possível criar $WORKDIR"
RUN_DIR="$WORKDIR/run-$(date +%Y%m%d-%H%M%S)-$$"
mkdir -p "$RUN_DIR" || die "não foi possível criar $RUN_DIR"
IMAGE="$RUN_DIR/qa-disk.img"
SQUASHFS="$RUN_DIR/test-root.squashfs"
log "==> diretório de trabalho do run: $RUN_DIR"

prepare_source() {
	if [ -n "$SOURCE_DIR" ]; then
		SRC_DIR="$SOURCE_DIR"
		log "==> usando árvore fonte configurada para squashfs: $SRC_DIR"
		return 0
	fi
	SRC_DIR="$RUN_DIR/source"
	mkdir -p "$SRC_DIR/bin" "$SRC_DIR/boot/efi" "$SRC_DIR/dev" "$SRC_DIR/etc" \
		"$SRC_DIR/etc/apt" "$SRC_DIR/home/roseus" "$SRC_DIR/proc" "$SRC_DIR/root" \
		"$SRC_DIR/run" "$SRC_DIR/sys" "$SRC_DIR/tmp" "$SRC_DIR/usr/bin" \
		"$SRC_DIR/usr/sbin" "$SRC_DIR/var/tmp"
	chmod 1777 "$SRC_DIR/tmp" "$SRC_DIR/var/tmp"

	local ver="0.0.0-qa"
	if [ -r "$REPO_ROOT/VERSION" ]; then
		ver="$(tr -d '[:space:]' < "$REPO_ROOT/VERSION")"
		[ -n "$ver" ] || ver="0.0.0-qa"
	fi

	cat > "$SRC_DIR/etc/os-release" <<EOF
NAME="Roseus Linux"
PRETTY_NAME="Roseus Linux QA Loop ${ver}"
ID=roseus
ID_LIKE=debian
VERSION_ID="${ver}"
EOF
	cat > "$SRC_DIR/etc/passwd" <<'EOF'
root:x:0:0:root:/root:/bin/bash
roseus:x:1000:1000:Roseus QA:/home/roseus:/bin/bash
EOF
	cat > "$SRC_DIR/etc/group" <<'EOF'
root:x:0:
roseus:x:1000:
EOF
	cat > "$SRC_DIR/etc/hostname" <<'EOF'
roseus-qa-loop
EOF
	cat > "$SRC_DIR/etc/hosts" <<'EOF'
127.0.0.1 localhost
127.0.1.1 roseus-qa-loop
::1 localhost ip6-localhost ip6-loopback
EOF
	cat > "$SRC_DIR/etc/debian_version" <<'EOF'
trixie/sid
EOF
	cat > "$SRC_DIR/etc/apt/sources.list" <<'EOF'
# VAZIO de proposito: QA offline, sem repositorios de rede.
EOF
	cat > "$SRC_DIR/usr/bin/bash" <<'EOF'
#!/bin/sh
# Stub minimo de QA: nao e um bash real nem um sistema inicializavel.
echo "roseus-qa bash stub"
EOF
	cat > "$SRC_DIR/usr/bin/apt-get" <<'EOF'
#!/bin/sh
# Stub minimo de QA offline: apenas registra a invocacao.
echo "roseus-qa apt-get stub: $*" >&2
exit 0
EOF
	chmod 0755 "$SRC_DIR/usr/bin/bash" "$SRC_DIR/usr/bin/apt-get"
	ln -s ../usr/bin/bash "$SRC_DIR/bin/bash"
	ln -s bash "$SRC_DIR/bin/sh"
	log "==> árvore squashfs mínima criada em $SRC_DIR"
}

build_squashfs() {
	log "==> gerando squashfs mínimo de teste"
	mksquashfs "$SRC_DIR" "$SQUASHFS" -noappend -comp gzip >/dev/null
	[ -s "$SQUASHFS" ] || die "mksquashfs não gerou $SQUASHFS"
	local size
	size="$(stat -c %s "$SQUASHFS" 2>/dev/null || echo '?')"
	log "ok squashfs: $SQUASHFS (${size} bytes)"

	log "==> validando extração com unsquashfs"
	local check="$RUN_DIR/unpack-check"
	rm -rf -- "$check"
	unsquashfs -f -d "$check" "$SQUASHFS" >/dev/null
	local rel
	for rel in etc/os-release etc/passwd usr/bin/bash usr/bin/apt-get; do
		[ -e "$check/$rel" ] || die "squashfs extraído não contém $rel"
	done
	rm -rf -- "$check"
	log "ok unsquashfs: arquivos mínimos presentes"
}

run_engine_checks() {
	local engine=""
	if [ -n "$ENGINE_ARG" ]; then
		[ -f "$ENGINE_ARG" ] || die "--engine não encontrado: $ENGINE_ARG"
		[ -x "$ENGINE_ARG" ] || die "--engine não é executável: $ENGINE_ARG"
		engine="$(cd -- "$(dirname -- "$ENGINE_ARG")" && pwd -P)/$(basename -- "$ENGINE_ARG")"
	else
		local candidate
		local -a candidates=()
		if [ -n "${ROSEUS_SETUP_ENGINE:-}" ]; then
			candidates+=("$ROSEUS_SETUP_ENGINE")
		fi
		candidates+=(
			"$REPO_ROOT/resources/setup/target/release/roseus-setup-engine"
			"$REPO_ROOT/resources/setup/target/debug/roseus-setup-engine"
			"/usr/libexec/roseus-setup-engine"
		)
		if command -v roseus-setup-engine >/dev/null 2>&1; then
			candidates+=("$(command -v roseus-setup-engine)")
		fi
		for candidate in "${candidates[@]}"; do
			if [ -n "$candidate" ] && [ -f "$candidate" ] && [ -x "$candidate" ]; then
				engine="$(cd -- "$(dirname -- "$candidate")" && pwd -P)/$(basename -- "$candidate")"
				break
			fi
		done
	fi

	if [ -z "$engine" ]; then
		ENGINE_STATUS="SKIP"
		log "AVISO: binário roseus-setup-engine não encontrado; --version/--help/--probe/--stdio não testados (SKIP)"
		return 0
	fi

	log "==> validando binário do motor: $engine"
	local out rc

	set +e
	out="$("$engine" --version 2>&1)"
	rc=$?
	set -e
	[ "$rc" -eq 0 ] || die "$engine --version falhou (rc=$rc): $out"
	[[ "$out" =~ ^roseus-setup-engine\ [0-9]+\.[0-9]+ ]] || die "--version inesperado: $out"
	local expected=""
	if [ -r "$REPO_ROOT/VERSION" ]; then
		expected="$(tr -d '[:space:]' < "$REPO_ROOT/VERSION")"
	fi
	if [ -n "$expected" ] && [ "$out" != "roseus-setup-engine $expected" ]; then
		die "--version ($out) difere da VERSION do repositório ($expected)"
	fi
	log "ok --version: $out"

	set +e
	out="$("$engine" --help 2>&1)"
	rc=$?
	set -e
	[ "$rc" -eq 0 ] || die "--help falhou (rc=$rc): $out"
	grep -q -- '--stdio' <<<"$out" || die "--help não menciona --stdio"
	grep -q -- '--probe' <<<"$out" || die "--help não menciona --probe"
	log "ok --help menciona --probe e --stdio"

	local probe_out="$RUN_DIR/probe.json"
	local probe_err="$RUN_DIR/probe.err"
	set +e
	run_timeout 30 "$engine" --probe >"$probe_out" 2>"$probe_err"
	rc=$?
	set -e
	if [ "$rc" -eq 124 ]; then
		die "--probe travou (timeout de 30s)"
	fi
	[ "$rc" -eq 0 ] || die "--probe falhou (rc=$rc): $(tr '\n' ' ' < "$probe_err" | head -c 400)"
	[ -s "$probe_out" ] || die "--probe não produziu saída JSON"
	if command -v python3 >/dev/null 2>&1; then
		python3 - "$probe_out" <<'PY' || die "--probe JSON inválido ou incompatível"
import json
import sys

with open(sys.argv[1], encoding="utf-8") as fh:
    data = json.load(fh)
required = ["disks", "firmware", "total_ram_mib", "live_squashfs", "is_live", "secure_boot"]
missing = [key for key in required if key not in data]
if missing:
    raise SystemExit("campos ausentes: " + ", ".join(missing))
if data["firmware"] not in ("uefi", "bios"):
    raise SystemExit("firmware inesperado: %r" % (data["firmware"],))
if not isinstance(data["disks"], list):
    raise SystemExit("disks não é lista")
if not isinstance(data["total_ram_mib"], int) or isinstance(data["total_ram_mib"], bool):
    raise SystemExit("total_ram_mib inválido")
if not isinstance(data["is_live"], bool) or not isinstance(data["secure_boot"], bool):
    raise SystemExit("is_live/secure_boot devem ser booleanos")
print("probe: firmware=%s disks=%d ram_mib=%d is_live=%s secure_boot=%s" % (
    data["firmware"],
    len(data["disks"]),
    data["total_ram_mib"],
    str(data["is_live"]).lower(),
    str(data["secure_boot"]).lower(),
))
PY
	else
		local key
		for key in disks firmware total_ram_mib live_squashfs is_live secure_boot; do
			grep -q "\"$key\"" "$probe_out" || die "--probe JSON sem chave $key"
		done
		log "aviso: python3 ausente; --probe validado apenas por presença de chaves"
	fi
	log "ok --probe: JSON do ProbeResult válido"

	local payload='{"type":"start","version":1,"plan":{"version":1,"mode":"erase_disk","disk":{"path":"/dev/loop-qa-invalid","size_bytes":0,"model":"","serial":""},"firmware":"bios","filesystem":"ext4","encrypt":false,"lvm":false,"swap":"none","partitions":[],"alongside_resize":null,"locale":"","timezone":"","keyboard_layout":"","keyboard_variant":"","hostname":"","full_name":"","username":"Invalid User!","root_policy":"same_as_user"},"password":"QA-NON-SECRET-0001","root_password":null}'

	set +e
	run_timeout 10 "$engine" --stdio </dev/null >"$RUN_DIR/stdio-empty.out" 2>"$RUN_DIR/stdio-empty.err"
	rc=$?
	set -e
	if [ "$rc" -eq 124 ]; then
		die "--stdio com stdin vazio travou (timeout)"
	fi
	[ "$rc" -ne 0 ] || die "--stdio com stdin vazio deveria retornar erro"
	log "ok --stdio stdin vazio rejeitado sem travar (rc=$rc)"

	set +e
	printf '%s\n' '{"type":"start",' | run_timeout 10 "$engine" --stdio >"$RUN_DIR/stdio-bad.out" 2>"$RUN_DIR/stdio-bad.err"
	rc=$?
	set -e
	if [ "$rc" -eq 124 ]; then
		die "--stdio com JSON malformado travou (timeout)"
	fi
	[ "$rc" -ne 0 ] || die "--stdio com JSON malformado deveria retornar erro"
	log "ok --stdio JSON malformado rejeitado sem travar (rc=$rc)"

	local stdio_out="$RUN_DIR/stdio-invalid-plan.out"
	local stdio_err="$RUN_DIR/stdio-invalid-plan.err"
	set +e
	printf '%s\n' "$payload" | run_timeout 15 "$engine" --stdio >"$stdio_out" 2>"$stdio_err"
	rc=$?
	set -e
	if [ "$rc" -eq 124 ]; then
		die "--stdio com Start inválido travou (timeout)"
	fi
	[ "$rc" -eq 1 ] || die "--stdio com Start inválido: esperado rc=1, obtido rc=$rc"
	grep -Eq '"type"[[:space:]]*:[[:space:]]*"error"' "$stdio_out" || \
		die "--stdio com Start inválido não emitiu EngineMessage Error: $(head -c 400 "$stdio_out")"
	if grep -q 'QA-NON-SECRET-0001' "$stdio_out" "$stdio_err" 2>/dev/null; then
		die "senha de teste apareceu na saída do --stdio"
	fi
	log "ok --stdio Start inválido: EngineMessage Error, rc=1, sem travar, sem ecoar segredo"

	ENGINE_STATUS="OK"
}

assert_managed_loop() {
	local dev="$1"
	case "$dev" in
		/dev/loop[0-9]*) ;;
		*) die "dispositivo recusado (não é /dev/loopN): $dev" ;;
	esac
	local found=0
	local created
	if [ "${#CREATED_LOOPS[@]}" -gt 0 ]; then
		for created in "${CREATED_LOOPS[@]}"; do
			if [ "$created" = "$dev" ]; then
				found=1
				break
			fi
		done
	fi
	[ "$found" -eq 1 ] || die "dispositivo recusado (não foi criado por esta execução): $dev"
}

create_loop_disk() {
	log "==> [--loop-plan] criando imagem esparsa de ${SIZE_MIB} MiB em $IMAGE"
	truncate -s "${SIZE_MIB}M" "$IMAGE"
	[ -f "$IMAGE" ] || die "falha ao criar imagem esparsa $IMAGE"

	local loop rc
	set +e
	loop="$(losetup --find --show --partscan "$IMAGE" 2>/dev/null)"
	rc=$?
	set -e
	if [ "$rc" -ne 0 ] || [ -z "$loop" ]; then
		set +e
		loop="$(losetup --find --show "$IMAGE" 2>/dev/null)"
		rc=$?
		set -e
	fi
	[ "$rc" -eq 0 ] && [ -n "$loop" ] || die "losetup não conseguiu associar $IMAGE"
	case "$loop" in
		/dev/loop[0-9]*) ;;
		*)
			losetup -d "$loop" >/dev/null 2>&1 || true
			die "losetup retornou dispositivo inesperado: $loop"
			;;
	esac
	local assoc
	assoc="$(losetup -j "$IMAGE" 2>/dev/null || true)"
	if ! grep -qF "$loop:" <<<"$assoc"; then
		losetup -d "$loop" >/dev/null 2>&1 || true
		die "loop $loop não corresponde à imagem criada"
	fi
	LOOP="$loop"
	CREATED_LOOPS+=("$LOOP")
	assert_managed_loop "$LOOP"
	log "ok loop controlado por esta execução: $LOOP -> $IMAGE"
}

create_partitions() {
	assert_managed_loop "$LOOP"
	log "==> [--loop-plan] criando tabela GPT: EFI 64 MiB + raiz (restante)"
	if command -v sgdisk >/dev/null 2>&1; then
		sgdisk --zap-all "$LOOP" >/dev/null
		sgdisk -n 1:0:+64M -t 1:ef00 -c 1:EFI -n 2:0:0 -t 2:8300 -c 2:ROOT "$LOOP" >/dev/null
	else
		sfdisk --wipe always --wipe-partitions always "$LOOP" >/dev/null <<'SFDISK'
label: gpt
start=2048, size=64M, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="EFI"
start=133120, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="ROOT"
SFDISK
	fi
	partprobe "$LOOP" >/dev/null 2>&1 || true
	udevadm settle >/dev/null 2>&1 || true

	EFI_PART="${LOOP}p1"
	ROOT_PART="${LOOP}p2"
	local i=0
	while [ "$i" -lt 20 ]; do
		if [ -b "$EFI_PART" ] && [ -b "$ROOT_PART" ]; then
			break
		fi
		sleep 0.5
		i=$((i + 1))
	done
	[ -b "$EFI_PART" ] || die "partição EFI $EFI_PART não apareceu"
	[ -b "$ROOT_PART" ] || die "partição raiz $ROOT_PART não apareceu"
	assert_managed_loop "$LOOP"
	case "$EFI_PART" in "$LOOP"p[0-9]*) ;; *) die "partição inesperada: $EFI_PART" ;; esac
	case "$ROOT_PART" in "$LOOP"p[0-9]*) ;; *) die "partição inesperada: $ROOT_PART" ;; esac
	log "ok partições: $EFI_PART (EFI 64 MiB vfat) e $ROOT_PART (raiz, restante)"
}

setup_loop_storage() {
	local key="roseus-qa-$$-not-a-secret"
	local i=0

	log "==> [--loop-plan] formatando EFI como vfat e raiz como LUKS1 + LVM + ext4"
	"${MKFS_VFAT_CMD[@]}" -n ROSEUS_QA_EFI "$EFI_PART" >/dev/null

	# Senha efêmera de teste enviada apenas por stdin (--key-file -).
	if ! printf '%s' "$key" | cryptsetup luksFormat --type luks1 --batch-mode \
		--pbkdf pbkdf2 --cipher aes-xts-plain64 --key-size 512 --hash sha256 \
		--key-file - "$ROOT_PART" >"$RUN_DIR/luks-format.out" 2>"$RUN_DIR/luks-format.err"; then
		die "cryptsetup luksFormat falhou: $(tr '\n' ' ' < "$RUN_DIR/luks-format.err" | head -c 400)"
	fi
	if ! printf '%s' "$key" | cryptsetup open --type luks1 --key-file - \
		"$ROOT_PART" "$MAPPER_NAME" >"$RUN_DIR/luks-open.out" 2>"$RUN_DIR/luks-open.err"; then
		die "cryptsetup open falhou: $(tr '\n' ' ' < "$RUN_DIR/luks-open.err" | head -c 400)"
	fi
	unset key

	MAPPER_DEV="/dev/mapper/$MAPPER_NAME"
	while [ "$i" -lt 20 ] && [ ! -b "$MAPPER_DEV" ]; do
		sleep 0.5
		i=$((i + 1))
	done
	[ -b "$MAPPER_DEV" ] || die "mapper LUKS $MAPPER_DEV não apareceu"

	pvcreate -ff -y "$MAPPER_DEV" >/dev/null
	vgcreate "$VG_NAME" "$MAPPER_DEV" >/dev/null
	lvcreate -y -l 100%FREE -n root "$VG_NAME" >/dev/null

	LV_DEV="/dev/mapper/${VG_NAME}-root"
	if [ ! -b "$LV_DEV" ] && [ -b "/dev/${VG_NAME}/root" ]; then
		LV_DEV="/dev/${VG_NAME}/root"
	fi
	i=0
	while [ "$i" -lt 20 ] && [ ! -b "$LV_DEV" ]; do
		sleep 0.5
		i=$((i + 1))
	done
	[ -b "$LV_DEV" ] || die "LV $VG_NAME/root não apareceu"
	udevadm settle >/dev/null 2>&1 || true

	mkfs.ext4 -F -q -L ROSEUS_QA_ROOT "$LV_DEV" >/dev/null
	log "ok LUKS1 ($MAPPER_NAME), LVM ($VG_NAME/root) e ext4 criados"

	mkdir -p "$RUN_DIR/mnt/root"
	mount "$LV_DEV" "$RUN_DIR/mnt/root"
	MOUNTS+=("$RUN_DIR/mnt/root")

	unsquashfs -f -d "$RUN_DIR/mnt/root" "$SQUASHFS" >/dev/null
	local rel
	for rel in etc/os-release etc/passwd usr/bin/bash usr/bin/apt-get; do
		[ -e "$RUN_DIR/mnt/root/$rel" ] || die "raiz extraída não contém $rel"
	done

	mkdir -p "$RUN_DIR/mnt/root/boot/efi"
	mount "$EFI_PART" "$RUN_DIR/mnt/root/boot/efi"
	MOUNTS+=("$RUN_DIR/mnt/root/boot/efi")
	printf 'roseus-qa-loop\n' > "$RUN_DIR/mnt/root/boot/efi/qa-marker.txt"
	sync
	grep -q 'roseus-qa-loop' "$RUN_DIR/mnt/root/boot/efi/qa-marker.txt" || \
		die "marcador gravado na ESP não pôde ser lido"
	log "ok raiz loop montada com squashfs extraído e ESP vfat gravada"
	lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT "$LOOP" || true
}

print_loop_plan() {
	local disk_bytes=$((SIZE_MIB * 1024 * 1024))
	log ""
	log "== [--loop-plan] plano de teste (informativo; NÃO executado pelo motor) =="
	log "imagem: $IMAGE"
	log "loop: $LOOP"
	log "partições:"
	log "  1: $EFI_PART  64 MiB  GPT ef00  vfat /boot/efi"
	log "  2: $ROOT_PART  restante  GPT 8300  LUKS1 ($MAPPER_NAME) -> LVM $VG_NAME/root -> ext4 /"
	log "squashfs: $SQUASHFS"
	log "InstallPlan JSON equivalente (para quando houver modo loop no motor):"
	cat <<EOF
{"version":1,"mode":"erase_disk","disk":{"path":"$LOOP","size_bytes":$disk_bytes,"model":"loop-qa","serial":"qa-loop"},"firmware":"uefi","filesystem":"ext4","encrypt":true,"lvm":true,"swap":"none","partitions":[{"role":"efi","device":null,"size_mib":64,"filesystem":"vfat","mount_point":"/boot/efi","encrypted":false,"lvm":false,"btrfs_subvolume":null,"format":true},{"role":"root","device":null,"size_mib":null,"filesystem":"ext4","mount_point":"/","encrypted":true,"lvm":true,"btrfs_subvolume":null,"format":true}],"alongside_resize":null,"locale":"pt_BR.UTF-8","timezone":"America/Sao_Paulo","keyboard_layout":"br","keyboard_variant":"abnt2","hostname":"roseus-qa-loop","full_name":"QA Loop","username":"qa-loop","root_policy":"same_as_user"}
EOF
}

prepare_source
build_squashfs
run_engine_checks

if [ "$LOOP_PLAN" -eq 1 ]; then
	create_loop_disk
	create_partitions
	setup_loop_storage
	print_loop_plan
	LOOP_STATUS="OK"
else
	log "==> modo padrão: nenhum loop device criado (use --loop-plan para o teste de armazenamento em loop)"
fi

if ! cleanup_resources; then
	CLEANUP_DONE=1
	die "limpeza pós-teste falhou; verifique loops, LUKS/LVM e montagens manualmente"
fi
CLEANUP_DONE=1

if [ "$KEEP" -eq 1 ]; then
	log "==> artefatos preservados em $RUN_DIR (loops/LUKS/LVM já desmontados, fechados e destacados)"
fi
log "RESULTADO: OK (motor=$ENGINE_STATUS, loop-plan=$LOOP_STATUS)"
exit 0
