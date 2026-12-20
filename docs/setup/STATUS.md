# Estado da entrega — instalador Roseus (`roseus-setup`)

Documento da validação que antecedeu o bump de versão para 0.6.0 (as evidências
abaixo foram coletadas sobre a base 0.5.1, com o código do instalador já
presente). A release 0.6.0 está registrada em `CHANGELOG.md` e
`docs/NOVIDADES.md`; a publicação do repositório APT era manual até 2026-12-20 e agora é feita
pelo workflow `apt-publish`.

## Evidência de CI

- Run: https://github.com/gnustella-lab/Roseus-Linux/actions/runs/49409531240
- Resultado: **success** em `workflow_dispatch` da branch.
- Workspace `resources/setup`: **223 testes passando, 0 falhas**
  (157 `setup-engine` lib + 15 `config_tests` + 8 `storage_tests` + 8
  `setup-i18n` + 9 `setup-ipc` + 22 `setup-plan` + 4 `setup-ui`).
  Os testes dos demais apps (welcome/monitor/disk) também passaram.
- Pacote gerado: `overlay/packages.chroot/roseus-setup_0.5.1_amd64.deb`
  (build determinístico; binários `roseus-setup` e `roseus-setup-engine`,
  desktop, ícone, marcador de versão).
- `scripts/verify.sh` passou no CI, incluindo `scripts/checks/setup.sh`.
- ISO gerado: `dist/roseus-0.5.1-amd64.iso` (3.657.433.088 bytes).
- Manifesto da imagem (artefato `image-packages`, 2601 pacotes):
  - `roseus-setup 0.5.1` presente;
  - `roseus-installer 0.5.1` presente;
  - `calamares` **ausente** (0 pacotes);
  - `live-boot`/`live-config`/`live-tools` presentes no live.

## O que foi implementado

- **Produto/design**: snapshot do Roseus Design Pack em
  `resources/setup/design/` (tokens, licenças, ícones Lucide), gerador
  `scripts/gen-setup-tokens.py`, tema GTK4/libadwaita claro/escuro com
  contraste AA corrigido, kit de widgets, copy deck e guia de acessibilidade.
- **UI `roseus-setup`** (Rust 1.85 + GTK4 0.10.3 + libadwaita 0.8.1):
  boas-vindas, idioma/região/teclado, disco (apagar disco ou partições
  existentes), opções avançadas (ext4/btrfs/xfs/f2fs, LUKS1, LVM, swap),
  conta, resumo com hash do plano e confirmação, progresso com log e
  cancelamento seguro, fim/erro com cópia de log. Janela protegida contra
  fechamento durante instalação.
- **Motor `roseus-setup-engine`** (executado via `pkexec ... --stdio`,
  sem shell): probe `lsblk`, validação de plano e identidade estrita do disco
  (inclui re-sonda imediatamente antes da escrita), partições GPT, ext4/btrfs/
  xfs/f2fs/vfat/swap, subvolumes btrfs, LUKS1, LVM, montagem do target,
  `unsquashfs`, fstab/crypttab, locale/fuso/teclado, usuários/root/sudo,
  machine-id, LightDM, cópia de rede, GRUB BIOS/UEFI com tema, initramfs,
  remoção allowlist de pacotes live sem autoremove e proteção de pacotes
  essenciais, limpeza de atalhos/autostart/Calamares legado.
- **Cutover**: Calamares, branding, configs, slideshow e gerador removidos do
  overlay/repositório; `roseus-setup` é o instalador padrão; Welcome o abre
  sem `pkexec`; metapacote `roseus-installer` recomenda `roseus-setup` +
  live-*.
- **Build/CI**: `scripts/build-setup-deb.sh`, alvo `make setup`,
  integração em `scripts/build-disk-deb.sh` (workflow inalterado), ícone no
  tema Roseus, checks no `verify.sh`.
- **QA/docs**: relatórios em `docs/setup/AUDIT-SECURITY.md`,
  `AUDIT-FINAL.md`, `QA-VISUAL.md`, `QA-A11Y-I18N.md`, `QA-E2E.md`,
  `QA-QEMU.md`, `PARITY.md`, `UX.md`, `SECURITY.md`, `ADR.md`;
  documentação do projeto atualizada (README, ARCHITECTURE, BUILDING,
  CUSTOMIZING, RUST-MIGRATION, ROADMAP, SECURE-BOOT, NOVIDADES, CHANGELOG).

## Achados das auditorias já corrigidos após o relatório

- `gen-assets.py` não recria mais o branding do Calamares.
- Welcome sem textos/fallback do Calamares; `Suggests: calamares` removido.
- Contraste AA no tema claro para títulos, estados, callouts, foco e
  progresso; aliases de acessibilidade gerados por `gen-setup-tokens.py`.
- Re-sonda de disco antes da primeira escrita e comparação estrita de
  modelo/serial; disco removível rejeitado.
- Lista de pacotes protegidos ampliada (grub-pc-bin, grub-efi-amd64-bin,
  shim-signed, efibootmgr, parted, lvm2).
- UI ignora overrides de ambiente do motor/pkexec em builds release.
- Cancelamento bloqueado apenas a partir da etapa `partition`; janela não
  fecha durante instalação em andamento.
- Docs de segurança alinhados ao uso real de `apt-get purge` com allowlist
  explícita e sem autoremove; QA `L-06` corrigido para LUKS1.
- Limitação de Alongside registrada em PARITY/QA/ARCHITECTURE.

## Limitações e QA ainda não executados

- **Não houve instalação real de ponta a ponta** em QEMU/hardware nesta
  entrega (sem KVM/recursos locais): a matriz `QA.md`/`QA-E2E.md` (BIOS,
  UEFI, btrfs, LUKS, LVM, MKFS, boot do sistema instalado, falhas injetadas)
  permanece pendente de execução em runner privilegiado/hardware. Os scripts
  `scripts/qa-setup-qemu.sh` e `scripts/qa-setup-loop.sh` preparam essa
  execução.
- **Alongside** (redimensionamento automático) não é oferecido na UI; a UI
  oferece apagar o disco inteiro e usar partições existentes. O motor mantém
  suporte parcial a `alongside_resize` apenas para ext4 desmontado.
- Capturas visuais reais (Xvfb) e teste com leitor de tela (Orca) não foram
  executados; auditorias de contraste/layout são estáticas.
- `Cargo.lock` do workspace `resources/setup` ainda não está versionado; o CI
  compila sem `--locked` e usa versões fixadas nos `Cargo.toml`.
- Itens P1/P2 residuais de `AUDIT-SECURITY.md` (ex.: timeout/allowlist
  absoluta em `exec.rs`, symlink em fstab/swapfile, D-Bus não usado) exigem
  endurecimento adicional antes de release de produção.
