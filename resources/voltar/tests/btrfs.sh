#!/bin/bash
# Exercita o roseus-voltar num btrfs de verdade, em loop, com o layout que o
# instalador grava. Precisa de root e de /dev/loop*; não toca no sistema.
#
#   sudo resources/voltar/tests/btrfs.sh <binário roseus-voltar>
set -euo pipefail

BIN="$(readlink -f "$1")"
DIR="$(mktemp -d)"
ROOT="$DIR/raiz"
TOP="$DIR/topo"
LOOP=""
clean() {
	umount "$TOP" 2>/dev/null || true
	umount "$ROOT" 2>/dev/null || true
	[ -z "$LOOP" ] || losetup -d "$LOOP" || true
	rm -rf "$DIR"
}
trap clean EXIT
die() {
	echo "FALHA $*" >&2
	exit 1
}
ok() { echo "ok    $*"; }

truncate -s 12G "$DIR/disco.img"
LOOP="$(losetup --find --show "$DIR/disco.img")"
mkfs.btrfs -q "$LOOP"
mkdir -p "$ROOT" "$TOP"
mount -o subvolid=5 "$LOOP" "$TOP"
btrfs -q subvolume create "$TOP/@"
btrfs -q subvolume create "$TOP/@home"
mkdir -p "$TOP/@"/{etc,home,boot/grub/i386-pc}
UUID="$(blkid -s UUID -o value "$LOOP")"
cat >"$TOP/@/etc/fstab" <<EOF
UUID=$UUID / btrfs subvol=@,compress=zstd:1,noatime 0 0
UUID=$UUID /home btrfs subvol=@home,noatime 0 0
EOF
touch "$TOP/@/boot/vmlinuz-6.12.9-amd64" "$TOP/@/boot/initrd.img-6.12.9-amd64"
echo antigo >"$TOP/@/boot/grub/i386-pc/normal.mod"
echo antes >"$TOP/@/etc/versao"
mount -o subvol=@ "$LOOP" "$ROOT"
mount -o subvol=@home "$LOOP" "$ROOT/home"
echo pessoal >"$ROOT/home/arquivo"

export ROSEUS_VOLTAR_RAIZ="$ROOT"
voltar() { "$BIN" "$@"; }

id="$(voltar criar "antes do 'teste'" | awk '{print $2}')"
[ -d "$TOP/@voltar/$id/raiz" ] || die "criar não gerou o snapshot"
grep -q "subvol=@voltar/$id/raiz," "$TOP/@voltar/$id/raiz/etc/fstab" || die "fstab do ponto"
grep -q 'subvol=@,' "$ROOT/etc/fstab" || die "criar mexeu no fstab em uso"
grep -q "/@voltar/$id/raiz/boot/vmlinuz-6.12.9-amd64" "$ROOT/boot/grub/roseus-voltar.cfg" ||
	die "ponto fora do menu do GRUB"
grub-script-check "$ROOT/boot/grub/roseus-voltar.cfg" || die "menu do GRUB inválido"
[ ! -e "$TOP/@voltar/$id/raiz/home/arquivo" ] || die "a pasta pessoal entrou no ponto"
ok "criar: snapshot, fstab e menu do GRUB"

voltar auto >/dev/null
voltar auto >/dev/null
[ "$(voltar listar | wc -l)" -eq 2 ] || die "auto devia criar só um ponto em dez minutos"
ok "auto: chamadas seguidas do apt geram um ponto só"

# "Atualização" que quebra o sistema e troca o GRUB.
echo depois >"$ROOT/etc/versao"
echo novo >"$ROOT/boot/grub/i386-pc/normal.mod"
echo editado >>"$ROOT/home/arquivo"
voltar voltar "$id" >/dev/null
[ "$(cat "$TOP/@/etc/versao")" = antes ] || die "o próximo boot não é o do ponto"
grep -q 'subvol=@,' "$TOP/@/etc/fstab" || die "fstab do sistema restaurado"
[ "$(cat "$TOP/@/boot/grub/i386-pc/normal.mod")" = novo ] || die "módulos do GRUB voltaram"
[ "$(tail -1 "$TOP/@home/arquivo")" = editado ] || die "voltar mexeu na pasta pessoal"
[ -f "$TOP/@/boot/grub/roseus-voltar.cfg" ] || die "sistema restaurado sem o menu"
[ ! -e "$TOP/@voltar-novo" ] || die "sobrou subvolume temporário"
ok "voltar: sistema do ponto, arquivos pessoais e GRUB mantidos"

# "Reinicia" no sistema restaurado e desfaz a volta.
umount "$ROOT/home" "$ROOT"
mount -o subvol=@ "$LOOP" "$ROOT"
retorno="$(voltar listar | awk '/Antes de voltar para/ {print $1}')"
[ -n "$retorno" ] || die "o sistema anterior não foi guardado"
voltar voltar "$retorno" >/dev/null
[ "$(cat "$TOP/@/etc/versao")" = depois ] || die "não deu para desfazer a volta"
ok "voltar é reversível"

umount "$ROOT"
mount -o "subvol=@voltar/$id/raiz" "$LOOP" "$ROOT"
if voltar apagar "$id" 2>/dev/null; then die "apagou o ponto em uso"; fi
total="$(voltar listar | wc -l)"
voltar auto
[ "$(voltar listar | wc -l)" -eq "$total" ] || die "auto criou ponto dentro de um ponto"
umount "$ROOT"
mount -o subvol=@ "$LOOP" "$ROOT"
voltar apagar "$id"
[ ! -e "$TOP/@voltar/$id" ] || die "apagar deixou restos"
if voltar apagar ../@ 2>/dev/null; then die "aceitou id inválido"; fi
[ -d "$TOP/@" ] || die "o sistema sumiu"
ok "apagar: recusa o ponto em uso e ids inválidos"

# Limite dos automáticos: nove pontos velhos viram seis.
for n in 1 2 3 4 5 6 7 8 9; do
	velho="2020010$n-000000"
	mkdir -p "$TOP/@voltar/$velho"
	btrfs -q subvolume snapshot "$TOP/@" "$TOP/@voltar/$velho/raiz"
	printf '%s\tauto\t157783680%s\tvelho\n' "$velho" "$n" >"$TOP/@voltar/$velho/info"
done
for info in "$TOP"/@voltar/2026*/info "$TOP"/@voltar/202[7-9]*/info; do
	[ -f "$info" ] && awk -F'\t' -v OFS='\t' '$2 == "auto" {$3 = 1} {print}' "$info" >"$info.n" && mv "$info.n" "$info"
done
voltar auto >/dev/null
[ "$(cat "$TOP"/@voltar/*/info | grep -c "$(printf '\tauto\t')")" -eq 6 ] || die "limite de pontos automáticos"
ok "limpeza: ficam seis automáticos"

[ -z "$(findmnt -rno TARGET /run/roseus-voltar/topo || true)" ] || die "o topo ficou montado"
echo "roseus-voltar: tudo certo"
