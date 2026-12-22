# setup-engine

Motor privilegiado do instalador Roseus (`roseus-setup-engine`), sem GTK.
Concentra o armazenamento (Onda 2) e a configuração/boot/orquestração (Onda 3).
Todas as ferramentas externas são chamadas com `std::process::Command` e
argumentos em vetor — nunca por shell (`sh -c`/`bash -c`). Senhas de LUKS e de
usuário nunca aparecem em argv, ambiente, arquivos temporários, logs ou
mensagens de erro; a senha do LUKS é enviada por stdin aos helpers de
`crypto`.

## Módulos (`src/lib.rs`)

```rust
pub mod exec;     // execução sem shell: run(cmd,args,stdin)/run_streaming(...,cancel)
pub mod probe;    // sondagem de discos, firmware, RAM, live e Secure Boot
pub mod planner;  // validação do plano contra o probe e resolução de partições
pub mod disk;     // wipe, GPT e redimensionamento
pub mod fs;       // mkfs.* e mkswap
pub mod btrfs;    // subvolumes padrão e opções de montagem btrfs
pub mod crypto;   // LUKS1 (senha por stdin)
pub mod lvm;      // PV/VG/LV simplificado (roseus/root)
pub mod unpack;   // extração do squashfs para /target
pub mod mounts;   // mount/umount, bind mounts do chroot e udev settle
pub mod fstab;    // geração de /etc/fstab e /etc/crypttab
pub mod storage;  // orquestração do armazenamento até /target montado

// Onda 3
pub mod configure;    // locale, timezone, teclado, hostname, rede do alvo
pub mod users;        // contas, senhas via stdin, sudo/lock do root
pub mod system;       // /etc/hosts, configurações básicas do sistema
pub mod boot;         // GRUB/EFI e kernel
pub mod initramfs;    // mkinitramfs/update-initramfs no chroot
pub mod packages;     // remoção/allowed list no chroot
pub mod cleanup;      // limpeza idempotente em sucesso/erro/cancelamento
pub mod orchestrator; // orquestração completa do --stdio
```

## CLI — `roseus-setup-engine`

```
roseus-setup-engine --version     # "roseus-setup-engine <versão>"
roseus-setup-engine --help         # uso curto, exit 0
roseus-setup-engine --probe        # ProbeResult JSON, sem root, exit 0/1
roseus-setup-engine --stdio        # Start em uma linha; emite EngineMessage NDJSON
```

- `--version`/`-V` e `--help`/`-h` não têm efeitos colaterais.
- `--probe` chama `probe::probe()` e imprime `ProbeResult` serializado; erro
  vai para stderr e sai 1.
- `--stdio` lê `UiMessage::Start` na primeira linha do stdin, valida
  `PROTOCOL_VERSION` e exige root efetivo. Depois lança uma thread leitora que
  marca `AtomicBool` ao receber `UiMessage::Cancel`, abre
  `/var/log/roseus-setup.log` (`O_NOFOLLOW|O_CREAT|O_APPEND`, modo `0600`,
  dono root; falha é ignorada) e chama
  `orchestrator::run_install(&plan, &password, root_password, &mut emit, &cancel)`.
- Cada `EngineMessage` é sanitizado/redigido (segredos conhecidos e campos
  `password`/`passphrase`/`key`/`secret`/`token`/`senha`), codificado com
  `encode_engine` e escrito no stdout com flush; erro de pipe quebrado é
  ignorado. No sucesso emite `Finished` e sai 0; em erro emite `Error` (etapa,
  mensagem, detalhe) e sai 1.
- Argumentos desconhecidos ou extras: uso em stderr e exit 2. `--stdio` sem
  root emite `Error` e sai 1.

## `exec`

API pública:

```rust
pub fn run(cmd: &str, args: &[&str], stdin: Option<&str>) -> Result<String, String>
pub fn run_with_stdin(cmd: &str, args: &[&str], input: &str) -> Result<String, String>
pub fn run_streaming(
    cmd: &str,
    args: &[&str],
    stdin: Option<&str>,
    on_line: &mut dyn FnMut(&str),
    cancel: Option<&AtomicBool>,
) -> Result<String, String>
pub fn run_with_log(
    cmd: &str,
    args: &[&str],
    log: &mut dyn FnMut(String),
) -> Result<String, String>
```

- Tudo usa `std::process::Command` com argv separado, sem shell. `stdin` é
  opcional e nunca aparece em logs ou mensagens de erro.
- `run_streaming` lê stdout/stderr em threads, chama `on_line` por linha e,
  quando `cancel` é `Some` e fica verdadeiro durante a leitura, mata o processo
  filho e retorna `Err("cancelado")`.

## `fstab`

```rust
pub fn write_fstab_and_crypttab(
    plan: &InstallPlan,
    mounted: &MountedTarget,
    luks_source_uuid: Option<&str>,
    log: &mut dyn FnMut(String),
) -> Result<(), String>
```

- Em instalação criptografada, usa `luks_source_uuid` (UUID da partição física
  LUKS) quando informado; se for `None` ou vazio, consulta automaticamente o
  UUID de `mounted.luks_source` com `blkid` (`device_uuid`). O mapper
  `/dev/mapper/roseus-crypt` nunca é usado no `crypttab`.
- Sem UUID explícito nem `mounted.luks_source`, falha antes de gravar qualquer
  arquivo.

## `mounts`

API pública:

```rust
pub fn mount(source: &str, target: &str, fstype: Option<&str>, options: Option<&str>) -> Result<(), String>
pub fn umount(target: &str) -> Result<(), String>
pub fn umount_lazy(target: &str) -> Result<(), String>
pub fn bind_mount(source: &str, target: &str) -> Result<(), String>
pub fn mount_chroot_binds(target: &Path) -> Result<(), String>
pub fn unmount_chroot_binds(target: &Path)
pub fn settle_udev()
```

- Todas as chamadas usam `crate::exec::run` com argv separado e sem shell.
- Origem, destino, tipo e opções são validados antes de virar argumentos:
  vazios, caracteres de controle, destinos relativos, argumentos iniciados por
  `-` e opções com caracteres inesperados são recusados. O destino de
  `mount`/`umount` precisa ser absoluto; opções aceitam apenas letras,
  dígitos e `_,=:._-+@`.
- `mount_chroot_binds` cria `dev`, `dev/pts`, `proc`, `sys` e `run` sob
  `target` verificando cada componente com `symlink_metadata` (nunca segue
  symlink nem usa `create_dir_all` cego), e monta com `--bind`:
  `/dev`, `/dev/pts` (quando existe), `/proc`, `/sys` e `/run`.
  Falha parcial desmonta o que já foi montado antes de retornar erro.
- Os bind mounts criados ficam em um registro do processo; `unmount_chroot_binds`
  desmonta somente o que foi registrado para aquele `target`, em ordem inversa
  (`/run`, `/sys`, `/proc`, `/dev/pts`, `/dev`), tentando `umount` e depois
  `umount -l` como fallback. Bind mounts pré-existentes não são tocados.
- `settle_udev` executa `udevadm settle --timeout=30` (best-effort; falha é
  ignorada).

## `storage`

```rust
pub const TARGET: &str = "/target";

pub struct MountEntry {
    pub source: String,
    pub mount_point: String,
    pub fstype: String,
    pub options: String,
}

pub struct MountedTarget {
    pub target_dir: String,
    pub root_source: String,
    pub root_fs: Filesystem,
    pub efi: Option<String>,
    pub swap: Option<String>,
    pub btrfs: bool,
    pub encrypted: bool,
    pub lvm: bool,
    pub squashfs: String,
    pub mounts: Vec<MountEntry>,
    pub luks_mapper: Option<String>,
    pub luks_source: Option<String>,
    pub lvm_device: Option<String>,
    pub created_lvm: bool,
    pub created_luks: bool,
}

pub fn prepare_storage(
    plan: &InstallPlan,
    probe: &ProbeResult,
    password: &str,
    log: &mut dyn FnMut(String),
) -> Result<MountedTarget, String>

pub fn cleanup_storage(mounted: &MountedTarget, log: &mut dyn FnMut(String))
```

### Ordem de `prepare_storage`

1. `planner::validate_storage_plan(plan, probe)` valida o plano, a identidade
   do disco (caminho/tamanho/modelo/série), firmware, squashfs em live e as
   partições; em seguida `planner::resolve_partitions(plan, &probe_disk.partitions)`
   resolve cada dispositivo concreto (`ResolvedPartition`).
2. Localiza o squashfs antes de qualquer operação destrutiva:
   `probe.live_squashfs` se informado e não vazio; caso contrário
   `/run/live/medium/live/filesystem.squashfs`. Precisa existir e ser arquivo
   regular, senão retorna erro claro (guardado em `MountedTarget.squashfs`).
3. Valida senha LUKS (não vazia, sem `\n`/`\r`/`NUL`) antes de tocar no disco
   quando a raiz está criptografada. A senha nunca é registrada em log.
4. **EraseDisk**: `disk::create_gpt_partitions(&plan.disk.path,
   &plan.partitions)`, que valida as partições e chama `disk::wipe_disk`
   internamente. Antes de escrever, `wipe_disk` libera o alvo: desmonta os
   sistemas de arquivos do disco (mais profundos primeiro), desliga swaps
   ativas e desativa holders LUKS/LVM/MD de cima para baixo; montagens do
   sistema/ambiente ao vivo são recusadas e qualquer uso restante aborta
   sem apagar o disco. Depois do `sgdisk --zap-all`, confere que o kernel não
   expõe mais partições antigas. As partições novas são criadas numa única
   chamada ao `sgdisk` (uma escrita de tabela) e o resultado é conferido em
   `/sys/class/block` contra o `sfdisk -J` antes de continuar; `partprobe` é
   apenas o gatilho de releitura, e a falha dele não é ignorada se o kernel
   ainda mostrar a tabela antiga. `disk::wipe_disk` não é chamado duas vezes.
   **Manual**: usa os dispositivos existentes resolvidos.
   **Alongside**: se `plan.alongside_resize` for `Some`, chama
   `disk::resize_existing_partition(plan)` (`ntfsresize` ou `resize2fs`; erro
   aborta antes de formatar); depois cria swap e raiz no maior espaço contíguo e
   confere se os dispositivos criados são os planejados.
5. Formata as partições não-raiz que têm `format == true` ou são novas
   (`is_new`), ignorando `BiosGrub`. A partição `Efi` é sempre formatada como
   `vfat` (`Filesystem::Vfat`) quando formatada; `Swap` usa `mkswap` via
   `fs::make_filesystem`.
6. Raiz, nesta ordem:
   - se criptografada: quando a raiz será formatada, `crypto::format_luks1`;
     quando já existe (`format == false`), exige um cabeçalho LUKS existente
     (`crypto::is_luks`); depois `crypto::open_luks(..., crypto::LUKS_MAPPER,
     password)` devolve `/dev/mapper/roseus-crypt`;
   - se LVM: `lvm::create_lvm(&fs_device)` sobre o mapper LUKS (ou sobre a
     partição) devolve `/dev/mapper/roseus-root`; LVM existente sem formatar é
     recusado;
   - formata a raiz com `fs::make_filesystem(&fs_device, root_fs)` quando
     `format == true` ou a partição é nova.
   `root_source` é o dispositivo final do sistema de arquivos (`fs_device`):
   partição bruta, mapper LUKS ou LV LVM, conforme o caso — pronto para o
   `blkid`/UUID do `fstab`.
7. Monta a raiz em `/target`:
   - btrfs: monta o top-level em `/target`, chama
     `btrfs::create_subvolumes("/target")` (cria `@`, `@home`, `@cache`,
     `@log`, `@docker`, `@libvirt`), desmonta e monta o subvolume raiz (`plan.btrfs_subvolume`,
     padrão `@`) com as opções de `btrfs::mount_options_for`
     (`subvol=...,compress=zstd:1,noatime`). Em seguida monta `@home` em
     `/home`, `@cache` em `/var/cache` e `@log` em `/var/log` (a partir de
     `btrfs::SUBVOLS`), criando cada diretório sob `/target` sem seguir
     symlink. Se uma partição do plano já monta o mesmo ponto (ex.: `/home`
     separado), o subvolume correspondente é ignorado.
   - demais sistemas: `mount` direto em `/target` com `defaults`.
8. Monta `Efi` (padrão `/boot/efi`, `vfat`,
   `umask=0077,shortname=mixed`) e as demais partições com `mount_point`
   (ex.: `/boot`, `/home`), ordenadas por profundidade do caminho para que
   `/boot` seja montado antes de `/boot/efi`. Cada diretório é criado sob
   `/target` com verificação de symlink por componente.
9. Se houver partição `Swap`, abre-a cifrada em `/dev/mapper/roseus-swap` quando
   a raiz é cifrada (chave derivada dela, sem segunda senha) e ativa com `swapon <dev>` (o `mkswap` já foi
   feito na formatação) e registra a entrada de swap.

Em qualquer falha depois de efeitos parciais, `prepare_storage` chama
`cleanup_storage` nos recursos já registrados e devolve o erro original.

### `MountedTarget` e `MountEntry`

- `mounts` está na ordem de montagem: raiz (`/`), subvolumes btrfs
  (`/home`, `/var/cache`, `/var/log`), EFI (`/boot/efi`), outras partições
  (ordenadas por profundidade) e, por fim, swap.
- Em btrfs, `root_source` e `entry.source` são o dispositivo btrfs
  (`fs_device`), e as opções incluem `subvol=...`; em LUKS/LVM,
  `root_source`/origens são o mapper/LV final (UUID do sistema de arquivos).
- Entrada de swap: `mount_point = "swap"`, `fstype = "swap"`,
  `options = "sw"`; `fstab` converte para `UUID=... none swap sw 0 0`.
- `efi`/`swap` guardam o dispositivo da partição EFI/swap (swap só é
  preenchido depois de `swapon` bem-sucedido).
- `luks_mapper` é o nome do mapper aberto (`roseus-crypt`),
  `luks_source` é o dispositivo físico da partição LUKS (ex.: `/dev/sda2`),
  `lvm_device` é o dispositivo do LV criado, `created_luks` indica que este
  processo abriu o mapper e `created_lvm` que criou o VG/LV.
- `btrfs`, `encrypted` e `lvm` refletem as opções efetivas da raiz;
  `root_fs` é o sistema de arquivos da raiz; `squashfs` é o caminho validado
  da imagem live.

### `cleanup_storage`

Best-effort e idempotente, sem destruir sistemas de arquivos:

1. `mounts::unmount_chroot_binds("/target")` (se houver binds registrados);
2. desmonta `mounted.mounts` em ordem inversa (ignora a entrada de swap),
   conferindo que o caminho fica sob `target_dir` (nunca usa prefixo ingênuo);
   em falha tenta `umount -l`;
3. `swapoff` se `mounted.swap` foi ativado por este processo;
4. se `created_lvm`: quando `/target/etc/fstab` já existe (sistema
   instalado configurado), apenas desativa o VG criado com
   `vgchange -an roseus` para preservar os metadados LVM necessários ao boot;
   caso contrário (falha antes da configuração), remove o VG/LV criado com
   `lvm::remove_lvm`. Sempre antes de fechar o LUKS, porque o LVM fica sobre o
   mapper LUKS;
5. se `created_luks`, fecha o mapper com `crypto::close_luks`.

Falhas de limpeza são registradas via `log` e não interrompem as etapas
seguintes. Nenhuma montagem, swap ou mapeamento pré-existente é alterado.
