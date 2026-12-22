#!/usr/bin/env bash
# Atualiza uma imagem da Roseus ja publicada com os .deb desta arvore, como
# faria quem segue o README: `sudo apt update && sudo apt upgrade` e depois
# `sudo apt install pipewire-audio`.
#
#   sudo ./scripts/qa-atualizacao.sh RAIZ DIR_DEBS
#
# RAIZ e o squashfs da versao antiga extraido; DIR_DEBS tem os .deb novos. O
# stdin e fechado de proposito: uma pergunta do dpkg sobre arquivo de
# configuracao derruba o teste, porque a pessoa nao saberia responde-la.
set -euo pipefail

RAIZ="$(realpath "${1:?uso: $0 RAIZ DIR_DEBS}")"
DEBS="$(realpath "${2:?uso: $0 RAIZ DIR_DEBS}")"
VERSAO="$(cat "$(dirname "${BASH_SOURCE[0]}")/../VERSION")"
[ "$RAIZ" != / ] || { echo "erro: RAIZ nao pode ser /" >&2; exit 2; }
[ -x "$RAIZ/usr/bin/apt-get" ] || { echo "erro: $RAIZ nao e um sistema Debian" >&2; exit 2; }

desmontar() { umount -l "$RAIZ/dev/pts" "$RAIZ/dev" "$RAIZ/proc" "$RAIZ/sys" "$RAIZ/run" 2>/dev/null || true; }
trap desmontar EXIT
mount -t proc proc "$RAIZ/proc"
mount -t sysfs sys "$RAIZ/sys"
mount --bind /dev "$RAIZ/dev"
mount --bind /dev/pts "$RAIZ/dev/pts"
mount -t tmpfs run "$RAIZ/run"
rm -f "$RAIZ/etc/resolv.conf"
cp -L /etc/resolv.conf "$RAIZ/etc/resolv.conf"
printf '#!/bin/sh\nexit 101\n' >"$RAIZ/usr/sbin/policy-rc.d"
chmod 755 "$RAIZ/usr/sbin/policy-rc.d"

mkdir -p "$RAIZ/srv/novos"
cp "$DEBS"/*.deb "$RAIZ/srv/novos/"
(cd "$RAIZ/srv/novos" && apt-ftparchive packages . >Packages)
echo "deb [trusted=yes] file:/srv/novos ./" >"$RAIZ/etc/apt/sources.list.d/novos.list"

ch() { chroot "$RAIZ" env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/root LC_ALL=C DEBIAN_FRONTEND=noninteractive "$@" </dev/null; }
pacotes() { ch dpkg-query -W -f '${db:Status-Abbrev} ${Package}\n' | awk '$1=="ii"{print $2}' | sort -u; }
FALHAS=0
ok() { printf 'ok    %s\n' "$*"; }
falha() { printf 'FALHA %s\n' "$*"; FALHAS=1; }

echo "== antes: $(ch sh -c '. /etc/os-release; echo "$PRETTY_NAME"')"
pacotes >/tmp/antes.txt
ch apt-get update
# --with-new-pkgs e o que o comando `apt upgrade` faz por padrao.
echo "== upgrade"
if ch apt-get -y --with-new-pkgs upgrade; then ok "upgrade sem erro nem pergunta"; else falha "upgrade saiu com $?"; fi
pacotes >/tmp/meio.txt
[ -z "$(comm -23 /tmp/antes.txt /tmp/meio.txt)" ] && ok "nenhum pacote removido no upgrade" || falha "upgrade removeu pacotes"
echo "== troca do som"
if ch apt-get -y install pipewire-audio; then ok "pipewire-audio sem erro nem pergunta"; else falha "pipewire-audio saiu com $?"; fi
pacotes >/tmp/depois.txt

echo "== removidos:"; comm -23 /tmp/antes.txt /tmp/depois.txt | paste -sd' '
echo "== novos:"; comm -13 /tmp/antes.txt /tmp/depois.txt | paste -sd' '

[ -z "$(ch dpkg --audit)" ] && ok "dpkg --audit limpo" || { falha "dpkg --audit"; ch dpkg --audit; }
ch apt-get check >/dev/null && ok "dependencias integras" || falha "apt-get check"

for p in cinnamon lightdm slick-greeter network-manager linux-image-amd64 grub-common helium-bin flectar-mail \
	roseus-theme roseus-island roseus-settings roseus-archive-keyring roseus-voltar roseus-ambiente \
	pipewire-audio unattended-upgrades; do
	if grep -qx "$p" /tmp/depois.txt; then ok "$p instalado"
	elif grep -qx "$p" /tmp/antes.txt; then falha "$p foi removido"
	else falha "$p nao chegou"; fi
done
grep -qx pulseaudio /tmp/depois.txt && falha "pulseaudio continua" || ok "pulseaudio saiu"

while read -r p v; do
	case "$v" in "$VERSAO" | "1:$VERSAO") ok "$p $v" ;; *) falha "$p ficou em $v" ;; esac
done < <(ch dpkg-query -W -f '${db:Status-Abbrev} ${Package} ${Version}\n' 'roseus-*' | awk '$1=="ii"{print $2,$3}')

ch grep -q "^VERSION_ID=\"$VERSAO\"" /etc/os-release && ok "os-release diz $VERSAO" || falha "os-release"
sobras="$(find "$RAIZ/etc" -name '*.dpkg-dist' -o -name '*.dpkg-new' -o -name '*.ucf-dist')"
[ -z "$sobras" ] && ok "nenhuma configuracao pendente em /etc" || falha "pendentes: $sobras"
cmp -s "$RAIZ/etc/dconf/db/local.d/00-roseus" "$(dirname "${BASH_SOURCE[0]}")/../overlay/includes.chroot/etc/dconf/db/local.d/00-roseus" &&
	ok "padroes da area de trabalho atualizados" || falha "dconf ficou com os padroes antigos"
ini="$(ls "$RAIZ"/boot/initrd.img-* | tail -1)"
ch lsinitramfs "/boot/$(basename "$ini")" | grep 'plymouth/themes/roseus/' >/dev/null && ok "tela de abertura no initramfs" || { falha "initramfs sem o tema"; ls -l "$RAIZ/boot"; ch plymouth-set-default-theme; ch lsinitramfs "/boot/$(basename "$ini")" | grep -c . ; ch lsinitramfs "/boot/$(basename "$ini")" | grep -m20 plymouth; }

echo "== apt update depois da troca de chaves"
rm "$RAIZ/etc/apt/sources.list.d/novos.list"
ch apt-get update 2>&1 | tee /tmp/update.txt
grep -qE '^(W|E|Err):' /tmp/update.txt && falha "apt update com aviso ou erro" || ok "apt update sem avisos"
resto="$(ch apt-get -s full-upgrade | grep -c '^Inst' || true)"
[ "$resto" = 0 ] && ok "nada mais a atualizar" || falha "$resto pacotes ainda pendentes"
exit "$FALHAS"
