# Metapacotes

Os três metapacotes da distro — `roseus-desktop`, `roseus-dev` e
`roseus-installer` — são **gerados**, não commitados como binários opacos.
`resources/metapackages/` guarda a fonte da verdade; `scripts/build-metapackages.sh`
monta a árvore `DEBIAN/control` e chama `dpkg-deb --build`.

```
resources/metapackages/<pacote>/
├── packages     nomes que viram Depends (um por linha, # comenta)
└── recommends   opcional; nomes que viram Recommends
```

Gerar e instalar na imagem:

```sh
./scripts/build-metapackages.sh          # grava em overlay/packages.chroot/
make metapackages                        # o mesmo, pelo Makefile
./scripts/build-metapackages.sh --check  # valida sem gravar
```

Os `.deb` saem em `overlay/packages.chroot/` ao lado do Roseus Calculator e do
Flectar Mail, e o live-build os publica como repositório `file:` local (origin
`config/packages.chroot`, pin 1001). O estágio `chroot_archives` roda antes de
`chroot_install-packages`, então o apt já resolve os nomes dos metapacotes no
mesmo passo em que os instala.

## Por que gerado

Um metapacote é uma árvore `DEBIAN/control` e um `usr/share/doc`. Commitar o
`.deb` significaria versionar um binário que ninguém consegue revisar num diff.
Gerar a partir de uma lista de nomes deixa o `Depends` legível no repositório e
mantém a `Version` amarrada ao `VERSION` do projeto — os três pacotes sobem
junto com a distro, sem edição manual.

O build é determinístico: `SOURCE_DATE_EPOCH` fixo, dono root, `xz` e
`gzip -n`. Duas execuções seguidas produzem hashes idênticos, o que torna
possível verificar que um `.deb` publicado veio mesmo deste script.

## A divisão de roseus-installer

`roseus-installer` tem os nomes de `20-roseus-live.list.chroot` separados em
dois campos, e a separação não é estética:

| Campo | Pacotes | Por quê |
| --- | --- | --- |
| `Depends` | parted, cryptsetup, lvm2, mdadm, e2fsprogs, xfsprogs, btrfs-progs, f2fs-tools, initramfs-tools, linux-image-amd64, grub-*, shim-signed, efibootmgr, os-prober, sudo, rsync, squashfs-tools, gdisk, dosfstools, mtools | ficam no sistema instalado |
| `Recommends` | roseus-setup, live-boot, live-config, live-config-systemd, live-tools | só existem na sessão live |

O motor do instalador roseus-setup remove os cinco do `Recommends` no sistema
instalado (`LIVE_ONLY_PACKAGES` em
`resources/setup/crates/setup-engine/src/packages.rs`, aplicado com
`apt-get purge -y <nomes>`, sem autoremove; a lista inclui também
`live-boot-initramfs-tools` e nomes legados do Calamares). Se estivessem em
`Depends`, o apt removeria o metapacote junto, deixando o sistema instalado sem
`roseus-installer`. Em `Recommends` a remoção atinge só os pacotes live e o
`roseus-setup`, o metapacote sobrevive com um Recommends não satisfeito (o apt
permite) e não há `autoremove` para purgar kernel, GRUB, parted ou cryptsetup.
A imagem live continua recebendo os cinco porque `auto/config` usa
`--apt-recommends true`.

Verificado com repositório sintético e `apt-get -s`: com `Depends`,
`apt-get purge roseus-setup` purga o metapacote junto; com `Recommends`,
remove só o pacote live e o metapacote permanece instalado.

## Os apps fora do Debian

`roseus-desktop` depende de `roseus-calculator` e `flectar-mail`, que não
existem no trixie. Eles entram em `Depends` mesmo assim porque o live-build
publica `packages.chroot` como repositório local antes de instalar qualquer
coisa, então o apt resolve os dois no mesmo passo. `--verify-index` aceita esses
nomes por ler o `Package:` dos `.deb` de `packages.chroot`.

## Conferir contra as listas

```sh
./scripts/build-metapackages.sh --check --audit-lists
```

Compara o conteúdo de cada metapacote com a package-list correspondente
(`00-roseus-desktop` → `roseus-desktop` + os dois apps, `10-roseus-dev` →
`roseus-dev`, `20-roseus-live` → `roseus-installer`) e falha no diff. É a rede
de segurança da migração 0.2.0: se um pacote entrar numa lista e não no
metapacote, ou o contrário, o script aponta a linha.

As listas `30-roseus-firmware` e `40-roseus-apps` ficam fora: não têm
metapacote por decisão do roadmap.

## Provar que os nomes existem no trixie

O `apt-cache` do host é Ubuntu/Mint e não serve como prova. Baixe o índice do
trixie e aponte o script para ele:

```sh
mkdir -p /tmp/trixie
for c in main contrib non-free non-free-firmware; do
  curl -sSL -o "/tmp/trixie/$c.Packages.gz" \
    "http://deb.debian.org/debian/dists/trixie/$c/binary-amd64/Packages.gz"
done

./scripts/build-metapackages.sh --check --verify-index /tmp/trixie
```

Sem `--verify-index` o script valida só a estrutura; com ele, falha se algum
nome de `Depends`/`Recommends` não estiver no índice nem em `packages.chroot`.
