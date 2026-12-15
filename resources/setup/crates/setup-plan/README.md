# setup-plan

Crate puro do instalador Roseus (roseus-setup) com:

- os tipos congelados do contrato (InstallPlan, PartitionPlan, DiskIdentity,
  ResizePlan, ProbeResult, enums e constantes);
- InstallPlan::canonical_json() — JSON compacto do serde_json, campo na ordem
  declarada na struct;
- InstallPlan::confirmation_hash() — SHA-256 em hexadecimal minúsculo do JSON
  canônico (usado na confirmação do resumo);
- InstallPlan::validate() — validação pura com mensagens em português;
- default_erase_partitions(firmware, filesystem, encrypt, lvm, swap);
- partition_device(disk, index).

## Dependências

Somente serde (derive), serde_json e sha2, nas versões fixadas pelo contrato
(=1.0.219, =1.0.140, =0.10.8).

## Partições padrão do modo apagar disco

- **BIOS**: BiosGrub com 8 MiB, sem ponto de montagem e format = false
  (partição bios_grub não recebe sistema de arquivos).
- **UEFI**: Efi com 512 MiB, sistema de arquivos vfat, montada em /boot/efi.
- **Swap**: SwapKind::Small e SwapKind::Suspend criam uma partição Swap de
  **2048 MiB** com Filesystem::Swap. SwapKind::None e SwapKind::File não criam
  partição swap (o swap em arquivo é criado depois pelo motor).
- **Root**: ocupa o restante (size_mib = None), montada em /, com o sistema de
  arquivos informado, encrypted = plan.encrypt, lvm = plan.lvm e
  btrfs_subvolume = Some("@") quando o sistema é btrfs (None nos demais).
- Não há partição Boot separada; /boot fica na raiz.

> **Nota sobre vfat:** o enum congelado Filesystem do contrato lista apenas
> Ext4, Btrfs, Xfs, F2fs e Swap. Para representar o formato vfat exigido para a
> partição EFI, o enum recebeu a variante adicional Vfat (serializada como
> "vfat"). O motor deve formatar a partição Efi como vfat/fat32
> independentemente do campo, e o campo filesystem de BiosGrub é apenas um
> marcador estrutural (não deve ser formatado).

## Nomes de dispositivo

partition_device("/dev/nvme0n1", 1) == "/dev/nvme0n1p1",
partition_device("/dev/mmcblk0", 1) == "/dev/mmcblk0p1",
partition_device("/dev/loop0", 1) == "/dev/loop0p1" e
partition_device("/dev/sda", 1) == "/dev/sda1". A regra é: se o nome do disco
termina em dígito, insere-se p antes do índice.

## Regras de validação

- version == PLAN_VERSION (1).
- Disco começa com /dev/, sem espaços, e size_bytes > 0.
- Campos obrigatórios não vazios: nome completo, layout de teclado, locale,
  timezone, hostname e username (variante de teclado pode ser vazia).
- username: ^[a-z_][a-z0-9_-]{0,31}$.
- hostname: 1–63 caracteres ASCII alfanuméricos ou -, sem começar/terminar
  com -.
- locale: C, POSIX ou idioma (2–3 letras minúsculas) + país (2 letras
  maiúsculas), com .codeset e @modificador opcionais (ex.: pt_BR.UTF-8,
  en_US.UTF-8).
- timezone: UTC, GMT ou caminho IANA Área/Local sem ./...
- Partições: pelo menos uma; exatamente uma Root montada em /; partição Root
  não pode ser Swap; partição Swap exige Filesystem::Swap.
- EraseDisk: todas as partições têm device: None e não há alongside_resize.
- Manual/Alongside: todas as partições exigem device: Some("/dev/...");
  dispositivos devem ser válidos e únicos.
- Firmware Uefi exige ao menos uma partição Efi.
- Pontos de montagem, quando presentes, são absolutos (/), sem espaços,
  ./..., e únicos.
- A soma dos tamanhos das partições com size_mib conhecido não pode exceder
  disk.size_bytes (cálculo em u128, sem overflow).
- SwapKind::File não exige partição Swap; nenhum SwapKind exige partição swap
  para validar (a consistência é responsabilidade do planejador).
- alongside_resize, quando presente, exige partição /dev/..., tamanho maior
  que zero e não maior que o disco.

## Testes

Os testes unitários ficam em src/lib.rs (#[cfg(test)] mod tests) e cobrem
hash determinístico, nomes de dispositivo, partições padrão UEFI/BIOS/btrfs/LUKS,
swap pequeno/arquivo e validações negativas. Rodar no CI com
cargo test --release.
