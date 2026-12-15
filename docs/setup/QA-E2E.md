# QA E2E — armazenamento em loop e matriz de paridade

Documento de execução da Equipe 5 (T5-05) na branch `feat/instalador-roseus`.
Fontes de verdade: [CONTRACT.md](CONTRACT.md), [QA.md](QA.md),
[PARITY.md](PARITY.md) e [UX.md](UX.md). Script de apoio:
`scripts/qa-setup-loop.sh`. Evidências finais devem ir para
`docs/evidencias/setup/` conforme `docs/evidencias/setup/README.md`.

Última revisão: 2026-12-14.

## 1. Estado honesto desta execução

Nesta máquina de desenvolvimento (3,6 GB de RAM, sem toolchain Rust, usuário
sem privilégio root, `/tmp` em tmpfs com ~186 MB livres) **não foi executada
nenhuma instalação real, nenhum QEMU/ISO e nenhum teste em loop device**. Os
workers da branch não rodam `cargo`, `make`, `lb`, QEMU nem `pkexec`/
`sudo`; também não há `losetup`, `sgdisk`, `sfdisk`, `mkfs.*`,
`cryptsetup`, `lvm2` nem `squashfs-tools` instalados neste host.

O que foi efetivamente validado para o escopo T5-05:

| Verificação | Resultado |
| --- | --- |
| `bash -n scripts/qa-setup-loop.sh` | OK |
| `scripts/qa-setup-loop.sh --help` | OK, sai 0 sem exigir root |
| Execução sem root | Recusa com mensagem clara e sai 1 antes de criar arquivos |
| JSON do `InstallPlan` impresso por `--loop-plan` | Sintaxe validada com `python3` sobre o template expandido |
| Execução real do script (padrão ou `--loop-plan`) | **NÃO EXECUTADA** neste host (falta root e ferramentas de armazenamento) |
| Instalação real em QEMU BIOS/UEFI | **NÃO EXECUTADA** (exige ISO live e runner com KVM) |
| Loop E2E completo L-01..L-15 | **NÃO EXECUTADO** (bloqueado também por limitação do motor, seção 3) |

O script `--loop-plan` foi escrito para ser executado em VM/container
descartável com root; ele não toca em discos reais e limpa loops, montagens,
LUKS e LVM em `trap`.

## 2. Evidência de testes unitários no CI

Comando previsto no contrato e no `scripts/build-setup-deb.sh`:

```bash
cd resources/setup
cargo test --release --workspace
```

Run consultado com `gh run view`: **49401098182** (workflow `build-iso`,
branch `feat/instalador-roseus`, commit `190e1f4`, execução em 2026-12-14,
job `build`, etapa "Gerar os .deb dos apps Rust"). Saída observada:

| Binário de teste | Resultado |
| --- | --- |
| `setup_engine` (unittests `src/lib.rs`) | **157 passed**, 0 failed |
| `roseus_setup_engine` (`src/main.rs`) | 0 passed |
| `config_tests` (integração `setup-engine`) | **15 passed**, 0 failed |
| `storage_tests` (integração `setup-engine`) | **8 passed**, 0 failed |
| `setup_plan` | 22 passed |
| `setup_ipc` | 9 passed |
| `setup_i18n` | 8 passed |
| `setup_ui_kit` | 0 passed |
| `roseus_setup` (`setup-ui`) | 0 passed |
| Doc-tests `setup_engine` | 0 passed, 1 ignored (`src/fstab.rs`) |
| Apps: welcome / calculator / monitor / disk | 21 / 14 / 20 / 0 passed |

Total do `setup-engine` naquele run: **157 + 15 + 8 = 180 testes passando**
(o pedido citava "97+"; o run comprova 180). Total do workspace
`resources/setup`: **219 testes passando** (180 + 22 + 9 + 8). O mesmo log
registra os checks estáticos passando (`scripts/build-setup-deb.sh` sintaxe,
membro do workspace, `setup-engine/src` sem `sh -c`/`bash -c`, `.deb`
contendo `/usr/libexec/roseus-setup-engine`).

Ressalvas importantes:

- Esse run **falhou depois**, na etapa "Gerar ISO", no hook
  `9930-roseus-icons.hook.chroot`, ou seja, o workflow não está verde; a
  evidência acima é apenas dos testes de unidade/checks anteriores.
- O run mais recente **49405042001** (commit `dc6acee`, Equipe 4, interface
  GTK4) **falhou na compilação de `setup-ui`** (`E0308`, `E0382`,
  `E0507`) antes de concluir os testes do workspace. Portanto a evidência de
  180 testes do motor é do run 49401098182 (commit `190e1f4`), não do commit
  mais novo; `setup-ui` e `setup-ui-kit` têm 0 testes no CI e precisam de
  correção/validação antes do cutover.
- Os testes de unidade provam lógica pura, validação de plano, serialização
  IPC, argv das ferramentas e pedaços de configuração; **não** provam
  particionamento real, `mkfs`, LUKS/LVM, chroot, GRUB ou boot. A matriz
  U-01..U-17 de `QA.md` deve ser conferida caso a caso contra os nomes dos
  testes; U-12 e U-17 (UI/tema) não têm evidência de execução no run citado.

## 3. Limitação atual do motor para executar em loop

O `roseus-setup-engine` **não tem modo CLI de instalação em loop device** e
não deve ser apontado para um loop por `--stdio` hoje. Motivos no código:

1. `probe.rs` ignora explicitamente dispositivos `loop`
   (`is_ignored_type`), então o `--probe` nunca lista `/dev/loopN`.
2. `planner::validate_storage_plan` chama `verify_disk_identity`, que exige
   que o disco do plano exista no `ProbeResult`; um plano com `/dev/loopN`
   é recusado na etapa `prepare`.
3. A origem do sistema é fixa: `storage::locate_squashfs` usa o caminho do
   probe ou `/run/live/medium/live/filesystem.squashfs`; não há argumento
   para injetar o squashfs de teste.
4. O destino de montagem é fixo em `/target` (`storage::TARGET`,
   `orchestrator::TARGET_DIR`); não há flag de alvo alternativo/loop.
5. O fluxo completo chama `chroot`, `grub-install`, `update-initramfs`,
   `apt-get` etc. no sistema alvo; validar isso de verdade exige um chroot
   funcional ou QEMU/VM, não apenas um loop com árvore mínima.

Por isso o script **não envia um `StartRequest` válido** ao motor. Ele testa
somente o contrato seguro de CLI/protocolo (incluindo `Start` inválido no
`--stdio`, que deve emitir `Error` e sair 1 sem travar) e, com
`--loop-plan`, exercita as ferramentas de armazenamento no loop.

Quando o motor ganhar um modo de desenvolvimento/loop (por exemplo, aceitar
loop no probe ou receber `--plan`/`--squashfs`/`--target-root`), o script
pode ser estendido para enviar um `StartRequest` real ao `--stdio` e
executar L-01..L-15 de ponta a ponta.

## 4. `scripts/qa-setup-loop.sh`

### 4.1 Modos e opções

```bash
scripts/qa-setup-loop.sh --help
sudo scripts/qa-setup-loop.sh --workdir /home/roseus-qa
sudo scripts/qa-setup-loop.sh --loop-plan --workdir /home/roseus-qa \
  --engine resources/setup/target/release/roseus-setup-engine
```

- **Modo padrão (sem `--loop-plan`)**: exige root e as ferramentas;
  gera/valida a árvore squashfs mínima (ou usa `--source DIR`); se o binário
  `roseus-setup-engine` existir (em `--engine`, `ROSEUS_SETUP_ENGINE`,
  `resources/setup/target/{release,debug}`, `/usr/libexec` ou `PATH`),
  valida `--version` contra `VERSION`, `--help`, `--probe` (JSON do
  `ProbeResult` com chaves e tipos) e três casos de erro do `--stdio`
  (stdin vazio, JSON malformado e `StartRequest` com plano inválido), todos
  com `timeout` para provar que não travam. Não cria loop devices.
- **`--loop-plan`**: além do acima, cria imagem esparsa
  (`truncate -s <N>M`, padrão 1024 MiB) em `<workdir>/run-<data>-<pid>/`,
  associa um loop novo com `losetup --find --show --partscan`, cria GPT com
  `sgdisk` (ou `sfdisk`) — EFI 64 MiB `ef00` + raiz `8300` — formata a
  EFI em vfat, cria **LUKS1** com senha efêmera via stdin
  (`--key-file -`), abre o mapper, cria PV/VG/LV no LVM, formata ext4 no LV,
  monta raiz e ESP, extrai o squashfs mínimo com `unsquashfs` para a raiz
  montada, grava um marcador na ESP vfat, imprime o plano de partições e um
  `InstallPlan` JSON **informativo** e limpa tudo. **Não executa o instalador
  real nem chama `grub-install`/`chroot`.**
- `--workdir DIR`: padrão `/home/roseus-qa-loop`. Recusa `/tmp` e
  `/dev/shm` (inclusive via symlink, após resolver o caminho) para nunca
  colocar imagem grande em tmpfs.
- `--source DIR`: árvore fonte para o squashfs; exige
  `etc/os-release`, `etc/passwd`, `usr/bin/bash` e `usr/bin/apt-get`
  executáveis. Sem `--source`, gera uma árvore mínima com
  `etc/os-release`, `etc/passwd`, `etc/group`, `etc/hostname`,
  `etc/hosts`, `etc/debian_version`, `etc/apt/sources.list` vazio,
  stubs executáveis de `usr/bin/bash` e `usr/bin/apt-get` e diretórios
  básicos; é uma árvore de teste, não um sistema inicializável.
- `--engine PATH`: binário do motor a validar.
- `--size-mib N`: tamanho aparente da imagem esparsa (mínimo 256; padrão
  1024). O uso real em disco é pequeno (esparsa; só cabeçalhos/GPT/LUKS/LVM/
  squashfs mínimo são escritos).
- `--keep`: preserva imagem/squashfs/árvore do run para inspeção; ainda
  desmonta, fecha LUKS/LVM e destaca os loops.

### 4.2 Pré-requisitos verificados pelo script

`losetup`, `truncate`, `lsblk`, `blkid`, `wipefs`, `partprobe`,
`udevadm`, `mount`, `umount`, `mountpoint`, `mksquashfs`, `unsquashfs`,
`cryptsetup`, `pvcreate`, `vgcreate`, `lvcreate`, `vgchange`,
`vgremove`, `pvremove`, `vgs`, `mkfs.ext4`, e um de `sgdisk`/`sfdisk` e um de
`mkfs.vfat`/`mkfs.fat`. Em Debian 13 (trixie) vêm de:
`util-linux`, `gdisk`, `parted`, `dosfstools`, `e2fsprogs`,
`cryptsetup`, `lvm2`, `squashfs-tools`. `timeout` (coreutils) e
`python3` são opcionais (sem eles o script usa fallback mais simples).

### 4.3 Segurança implementada

- Exige `id -u` = 0 antes de criar qualquer arquivo/sonda.
- Só usa caminhos derivados de `losetup --find --show` desta execução;
  `assert_managed_loop` recusa qualquer dispositivo fora de `/dev/loopN` ou
  que não esteja em `CREATED_LOOPS`. Nunca aceita um disco/dispositivo como
  argumento para formatar.
- Confere que o loop retornado pertence à imagem criada via
  `losetup -j "$IMAGE"`.
- `trap` em `EXIT`, `INT`, `TERM` e `HUP`: desmonta os pontos de
  montagem registrados (em ordem reversa), remove o VG/LV, tenta
  `pvremove`, fecha o mapper LUKS, destaca os loops (com retentativas) e só
  remove o diretório do run se a limpeza não falhou (para não apagar imagem
  ainda presa a um loop). Se a limpeza falhar, o script retorna exit != 0 e
  emite aviso.
- Senha de teste do LUKS é efêmera, passa só por stdin em
  `cryptsetup ... --key-file -`, nunca aparece em argv, ambiente, `set -x`,
  arquivo de log ou saída. O teste de `--stdio` verifica que a senha dummy
  não é ecoada em stdout/stderr.
- Não usa `/tmp` nem `/dev/shm` para imagens; logs/artefatos ficam em
  `--workdir` ou em `docs/evidencias/setup/`.

### 4.4 Cobertura do script frente a `QA.md` (loop)

| ID | Caso | Cobertura atual do script / status |
| --- | --- | --- |
| L-01 | EraseDisk BIOS + ext4 | Não coberto pelo script (sem modo loop no motor); pendente de E2E |
| L-02 | EraseDisk UEFI + ext4 + ESP | `--loop-plan` prepara GPT EFI+raiz, vfat e ext4 sobre LUKS1+LVM e monta; não executa o orquestrador nem foi rodado neste host; E2E pendente |
| L-03 | btrfs + subvolumes | Não coberto; pendente de motor em loop/QEMU |
| L-04 | XFS e F2FS | Não coberto (script usa ext4/vfat); pendente |
| L-05 | Swap None/Small/Suspend/File | Não coberto; pendente |
| L-06 | LUKS em raiz | `--loop-plan` exercita `luksFormat --type luks1`/open/close; ver divergência de versão na seção 5; sem crypttab/initramfs/boot |
| L-07 | LVM sobre LUKS | `--loop-plan` cria PV/VG/LV ext4 sobre mapper LUKS1 e desmonta/remove no trap; sem boot/initramfs; pendente de execução real |
| L-08 | Alongside resize ext4 | Não coberto pelo script; há testes unitários de armazenamento; sem disco real |
| L-09 | Manual `format:false` | Não coberto pelo script; unidade de planner/storage; sem loop E2E |
| L-10 | `unsquashfs` do squashfs de origem | Script extrai squashfs mínimo (próprio ou `--source`) na raiz loop e valida arquivos; não usa squashfs real da ISO |
| L-11 | Chroot configure | Não coberto; exige alvo instalado/QEMU (config_tests cobrem lógica) |
| L-12 | Boot BIOS/UEFI | Não coberto; exige QEMU/VM |
| L-13 | Cancelamento antes do commit | Script testa apenas rejeição de `Start` inválido no `--stdio`; cancelamento real não executado |
| L-14 | Falha de I/O | Não coberto; pendente |
| L-15 | Limpeza pós-execução | Trap implementado e verificação de loops/LUKS/LVM/mounts no próprio script; execução real e evidência `loop/L-15-*.log` pendentes |

### 4.5 Divergência detectada em `QA.md`

`QA.md` (L-06) diz "LUKS2 em raiz", mas `PARITY.md` (PAR-LUKS1, P0),
`CONTRACT.md` e `resources/setup/crates/setup-engine/src/crypto.rs` usam
**LUKS1** (compatibilidade com GRUB do Debian); LUKS2/TPM estão fora de
escopo em `PARITY.md`. O script usa LUKS1 de propósito. A linha L-06 de
`QA.md` deve ser alinhada por quem editar aquele arquivo (fora do escopo
desta tarefa).

## 5. Matriz P0/P1 de `PARITY.md`

Status nesta entrega: **não houve execução E2E de instalação** (nem QEMU nem
loop completo). "Unidade/estática" significa que existem testes unitários ou
checks estáticos passando no CI (seção 2), não que o caminho real foi
provado. Nenhuma linha P0 pode ser considerada aceita para o cutover sem as
evidências de QEMU/loop/hardware correspondentes.

| ID | Prioridade | Evidência atual | Status / pendência |
| --- | --- | --- | --- |
| PAR-ERASE-UEFI | P0 | Unidade de plano/partições/estática; sem QEMU UEFI | **Não executado E2E** — pendente Q-03/Q-04 |
| PAR-ERASE-BIOS | P0 | Unidade de plano/partições/estática; sem QEMU BIOS | **Não executado E2E** — pendente Q-01/Q-02 |
| PAR-FS-EXT4 | P0 | Unidade/estática; `--loop-plan` prepara ext4 sobre LVM (não rodou neste host) | **Não executado E2E** |
| PAR-FS-BTRFS | P0 | Unidade/estática (`btrfs.rs`); script não cobre btrfs | **Não executado E2E** |
| PAR-FS-XFS | P0 | Unidade/estática; script não cobre XFS | **Não executado E2E** |
| PAR-FS-F2FS | P0 | Unidade/estática; script não cobre F2FS | **Não executado E2E** |
| PAR-SWAP-PART | P0 | Unidade/estática; script não cobre swap | **Não executado E2E** |
| PAR-SWAP-FILE | P0 (ext4/xfs) / P1 (btrfs) | Unidade/estática; script não cobre swap arquivo | **Não executado E2E**; limitação btrfs conhecida |
| PAR-LUKS1 | P0 | Unidade/estática; `--loop-plan` exercita LUKS1 (não rodou); divergência LUKS2 em QA.md L-06 | **Não executado E2E** — sem boot/unlock |
| PAR-LVM | P0 | Unidade/estática; `--loop-plan` exercita LVM sobre LUKS1 (não rodou) | **Não executado E2E** |
| PAR-LOCALE-TZ | P0 | `config_tests` (15 no CI) + estática; sem chroot/boot | **Não executado E2E** |
| PAR-KEYBOARD | P0 | `config_tests`/estática; sem console/X11 reais | **Não executado E2E** |
| PAR-USER-SUDO | P0 | Unidade/config; sem chroot real | **Não executado E2E** |
| PAR-ROOT-POLICY | P0 | Unidade/config; sem chroot/login real | **Não executado E2E** |
| PAR-HOSTNAME | P0 | Validação unitária; sem boot instalado | **Não executado E2E** |
| PAR-LIGHTDM | P0 | Estática/config; sem boot gráfico | **Não executado E2E** |
| PAR-GRUB-THEME | P0 | Unidade/estática; sem `grub-install` real | **Não executado E2E** |
| PAR-INITRAMFS | P0 | Unidade/estática; sem `update-initramfs`/boot | **Não executado E2E** |
| PAR-LIVE-PKG-REMOVE | P0 | Unidade/estática (`packages.rs`); sem `dpkg-query` no alvo | **Não executado E2E** |
| PAR-CLEANUP | P0 | Unidade/estática (`cleanup.rs`); limpeza de loop do script preparada, não executada | **Não executado E2E** |
| PAR-ALONGSIDE-EXT4 | P0 | `storage_tests`/unidade; sem resize real | **Não executado E2E** |
| PAR-OFFLINE | P0 | Revisão estática; árvore mínima offline no script; sem QEMU sem rede | **Não executado E2E** |
| PAR-CANCEL-PRE | P0 | Protocolo/unitário; script cobre rejeição de `Start` inválido, não cancelamento real | **Não executado E2E** |
| PAR-CANCEL-POST | P0 | Revisão/unitário; sem instalação real | **Não executado E2E**; limitação sem rollback |
| PAR-ERROR | P0 | Protocolo/unitário; `--stdio` com `Start` inválido preparado no script (não rodou aqui) | **Parcial (protocolo)**; falhas F-01..F-11 pendentes |
| PAR-SEC-PRIVSEP | P0 | Checks estáticos do CI (sem `sh -c`/`bash -c`, pkexec), unidade de redação; `--stdio` inválido não ecoa senha no script | **Parcial**; inspeção live S-01..S-12 pendente |
| PAR-SEC-SB-WARN | P0 | Copy/i18n/estática; `setup-ui` com 0 testes e sem captura visual/QEMU | **Não executado E2E** |
| PAR-LUKS1-LVM | P1 | Unidade/estática; `--loop-plan` prepara LUKS1+LVM (não rodou); layout simplificado | **Não executado E2E**; limitação conhecida |
| PAR-SYSTEM-BASE | P1 | Unidade/estática (`system.rs`); sem boot instalado | **Não executado E2E** |
| PAR-ALONGSIDE-NTFS | P1 | Unidade/estática; sem disco NTFS/Windows virtual | **Não executado E2E**; limitação conhecida (shrink NTFS sem `ntfsresize`) |
| PAR-MANUAL-EXISTING | P1 | Unidade de planner/storage; sem loop E2E | **Não executado E2E**; limitação conhecida de escopo |
| PAR-SEC-SB-INSTALLED | P1 | Não suportado na 0.7.0; apenas documentação/estática; sem hardware | **Não testado**; limitação conhecida |
| PAR-SEC-MEMORY | P1 | Revisão de código; sem teste de zeroização (Rust `String`) | **Não testado**; limitação conhecida |
| PAR-SEC-WIPE | P1 | Revisão/estática; sem teste forense de recuperação | **Não testado**; limitação conhecida (limpeza lógica) |

## 6. O que ainda não foi executado (lista explícita)

- Instalação real em QEMU BIOS (SeaBIOS) e UEFI (OVMF): Q-01..Q-12 de
  `QA.md`, incluindo boot do sistema instalado, offline, Secure Boot e
  disco pequeno.
- Loop E2E do instalador L-01..L-15: o script cobre apenas o smoke de
  armazenamento (partições, vfat, LUKS1, LVM, ext4, mount, unsquashfs,
  cleanup) em `--loop-plan`, e essa execução ainda não ocorreu em runner
  privilegiado.
- Matriz visual 4 resoluções × 2 temas × 2 idiomas (16 combinações),
  acessibilidade A-01..A-08, segurança live S-01..S-12 (incluindo inspeção
  de `/proc/<pid>/cmdline`, ambiente e log), falhas F-01..F-11 e testes em
  hardware real (Secure Boot, Wi-Fi, suspensão).
- Correção dos erros de compilação de `setup-ui` vistos no run 49405042001
  e validação de testes da UI (hoje 0 testes no CI).

## 7. Comandos para runner privilegiado / ISO

### 7.1 Preparar VM/container descartável (Debian 13)

Nunca execute isso em disco físico. Use VM/container descartável com root:

```bash
sudo apt-get update
sudo apt-get install -y \
  util-linux gdisk parted dosfstools e2fsprogs cryptsetup lvm2 \
  squashfs-tools rsync python3 cargo rustc
```

### 7.2 Compilar o motor e validar o script

```bash
cd resources/setup
cargo build --release -p setup-engine
cd ../..
bash -n scripts/qa-setup-loop.sh
scripts/qa-setup-loop.sh --help
```

### 7.3 Executar o script (modo seguro e `--loop-plan`)

```bash
mkdir -p docs/evidencias/setup/loop
sudo scripts/qa-setup-loop.sh \
  --workdir /home/roseus-qa \
  --engine resources/setup/target/release/roseus-setup-engine \
  2>&1 | tee docs/evidencias/setup/loop/qa-setup-loop-safe-$(date +%Y%m%d).log

sudo scripts/qa-setup-loop.sh \
  --loop-plan \
  --workdir /home/roseus-qa \
  --engine resources/setup/target/release/roseus-setup-engine \
  2>&1 | tee docs/evidencias/setup/loop/qa-setup-loop-plan-$(date +%Y%m%d).log
```

Opções úteis: `--size-mib 512`, `--source /caminho/arvore` (precisa ter
`etc/os-release`, `etc/passwd`, `usr/bin/bash`, `usr/bin/apt-get`
executáveis) e `--keep` (preserva a imagem/squashfs para inspeção; ainda
desmonta e destaca os loops).

Depois de cada execução, conferir que não sobrou nada:

```bash
losetup -a
vgs
cryptsetup status roseusqa* 2>/dev/null || true
mount | grep -F /home/roseus-qa || true
ls -lh /home/roseus-qa 2>/dev/null || true
```

Salvar os logs em `docs/evidencias/setup/loop/` (sem senhas; o script não
grava a senha efêmera). Para o L-15, anexar a saída dos comandos de conferência
acima no mesmo log.

### 7.4 QEMU BIOS e UEFI (quando houver ISO live)

Adaptar o caminho da ISO e do disco virtual (ver `docs/setup/QA.md`):

```bash
# BIOS (SeaBIOS)
qemu-system-x86_64 -m 2048 -smp 2 -enable-kvm \
  -drive file=roseus.iso,media=cdrom \
  -drive file=disk-bios.qcow2,format=qcow2,if=virtio \
  -boot d

# UEFI (OVMF, Secure Boot desligado no firmware)
qemu-system-x86_64 -m 2048 -smp 2 -enable-kvm \
  -bios /usr/share/OVMF/OVMF_CODE.fd \
  -drive file=roseus.iso,media=cdrom \
  -drive file=disk-uefi.qcow2,format=qcow2,if=virtio \
  -boot d
```

Dentro do live, executar o fluxo completo da UI, extrair
`/var/log/roseus-setup.log` (modo 0600, sem senhas), capturar as telas com
`scripts/qa-setup-capture.py` e guardar em
`docs/evidencias/setup/qemu-bios/` e `docs/evidencias/setup/qemu-uefi/`.
Para os casos de loop E2E completos, primeiro é necessário o modo loop no
motor descrito na seção 3; depois disso, estender `scripts/qa-setup-loop.sh`
para enviar um `StartRequest` real ao `--stdio` com o plano do loop e o
squashfs de teste, mantendo o trap e as guardas de dispositivo.
