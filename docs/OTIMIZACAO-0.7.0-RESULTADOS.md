# Roseus Linux 0.7.0 — Resultados da otimização

Execução do plano `docs/OTIMIZACAO-0.7.0.md` em 2026-12-14/15.
Base de estudo: `/home/linuxuser/.Estudo Omarchy/analysis`.
Branch de trabalho: `feat/otimizacao-0.7.0`.

## Resumo executivo

A 0.7.0 ataca o caminho crítico de boot, sessão, memória e instalação, seguindo
a tese do estudo Omarchy: **tirar trabalho do caminho crítico antes de mexer em
tuning de kernel**. Todas as mudanças abaixo são verificáveis estaticamente e
entram na imagem pelo overlay, pelo `auto/config`, pelos metapacotes ou pelo
fonte dos apps. O que depende de execução real (ISO/QEMU/hardware) está na
seção de pendências, com o harness pronto para medir.

Nesta máquina de desenvolvimento (4 núcleos, 3,6 GiB de RAM, sem Roseus
instalado, sem `cargo`/live-build e com `/tmp` em tmpfs quase cheio) não é
possível construir a ISO nem compilar os apps Rust; o CI é o caminho para isso.
A verificação local foi feita por `scripts/verify.sh` e fragmentos de checagem:
**440 itens ok**, com falhas somente nos `.deb` locais antigos (0.5.1) e na
ausência do `.deb` do `roseus-setup` 0.7.0, que o CI compila — ver
`docs/evidencias/otimizacao-0.7.0/verificacao-estatica.txt`.

## Mudanças implementadas

| # | Área | Mudança | Arquivo |
|---|---|---|---|
| 1 | Imagem | Squashfs mantido em xz após medição no CI: zstd nível 6 gerou ISO de 4,13 GB (+13,1%), 3 partes, contra 3,65 GB da 0.6.0; a validação em `scripts/checks/performance.sh` impede a volta sem revisar o split | `auto/config` |
| 2 | Boot | Initramfs zstd nível 3 (trixie usa zstd nível 9 por padrão) | `overlay/includes.chroot/etc/initramfs-tools/conf.d/99-roseus-fast.conf` |
| 3 | Boot | GRUB com `GRUB_TIMEOUT=1` e `GRUB_RECORDFAIL_TIMEOUT=1` (eram 5 s e 30 s) | `overlay/includes.chroot/etc/default/grub.d/10-roseus.cfg` |
| 4 | Memória | `zram-tools` no `roseus-desktop`; `ALGO=zstd`, `PERCENT=50`, `PRIORITY=100`; `zramswap.service` habilitado | `resources/metapackages/roseus-desktop/packages`, `overlay/hooks/normal/9950-roseus-performance.hook.chroot` |
| 5 | Memória | Sysctl de zram/reclaim: swappiness 180, page-cluster 0, vfs_cache_pressure 50, watermarks ajustados | `overlay/includes.chroot/etc/sysctl.d/90-roseus-performance.conf` |
| 6 | Sessão/boot | Máscaras para `NetworkManager-wait-online.service`, `systemd-udev-settle.service` e `cups-browsed.service` | `overlay/hooks/normal/9950-roseus-performance.hook.chroot` |
| 7 | Disco/IO | Journald comprimido e limitado: 64 MiB persistentes, 32 MiB em memória, retenção de 2 semanas | `overlay/includes.chroot/etc/systemd/journald.conf.d/10-roseus-performance.conf` |
| 8 | App Boas-vindas | Leitura de drivers (`lspci`, `dkms`, `fwupdmgr`) só começa quando a página Drivers fica visível; antes rodava em toda abertura do app | `resources/welcome/src/pages/drivers.rs` |
| 9 | Instalador | `unsquashfs -processors N` (1 a 8, conforme CPUs) na extração do squashfs | `resources/setup/crates/setup-engine/src/unpack.rs` |
| 10 | Apps Rust | Perfil release (`opt-level="s"`, LTO, `codegen-units=1`, `strip`, `panic="abort"`) adicionado a `roseus-monitor` e `roseus-disk` | `resources/monitor/Cargo.toml`, `resources/disk/Cargo.toml` |
| 11 | Medição | Harness `scripts/benchmark.sh` (boot, systemd, memória, swap/zram, sysctl, journal, processos, apps; saída com `--out`) | `scripts/benchmark.sh` |
| 12 | Regressão | Checagem estática `scripts/checks/performance.sh` integrada ao `verify.sh` | `scripts/checks/performance.sh` |
| 13 | Versão | Bump unificado para 0.7.0 em `VERSION`, Cargo.toml/locks de primeira parte, fontes/fixtures, docs, site, CHANGELOG, NOVIDADES e ROADMAP | vários |

### Decisões de trade-off

- **zstd no squashfs (revertido)**: o CI mostrou que o nível 6 levava a ISO de
  3.657.433.088 para 4.131.831.808 bytes (+13,0%), virando 3 partes e quebrando
  o layout de 2 partes do workflow de release (o `COMO-JUNTAR.txt` gerado só
  cobre 2 partes). Revertido para xz; o initramfs continua em zstd nível 3, e a
  ISO final ficou em 3.674.210.304 bytes (+0,46%).
- **zram como swap primário**: `PERCENT=50` e prioridade 100; o instalador
  continua podendo criar swap em partição/arquivo. O alerta do estudo Omarchy
  (zram cheio sem transbordo) permanece documentado: em máquinas com pouca RAM,
  escolher swap em disco/arquivo no instalador é a rede de segurança.
- **cups-browsed mascarado**: descoberta automática de impressoras de rede não
  roda mais; impressão local e configuração manual continuam funcionando. É
  reversível removendo o symlink da máscara.
- **Drivers preguiçoso**: a página mostra "Lendo hardware…" ao ser aberta pela
  primeira vez e pode ser relida no botão de atualizar; comportamento visível
  esperado.

## Verificação executada

1. `bash scripts/checks/performance.sh` — 63 itens ok, rc=0.
2. `bash scripts/checks/novidades.sh` — 14 versões, sem jargão, rc=0.
3. `bash scripts/checks/theme.sh`, `icons.sh`, `island.sh`, `secureboot.sh`,
   `flatpak.sh`, `setup-kit.sh` — todos rc=0.
4. `bash -n` em todos os scripts `scripts/`/`auto/config` e `sh -n` em todos os
   hooks do overlay — sem erros.
5. `./scripts/build-metapackages.sh --check --audit-lists` — os três
   metapacotes 0.7.0 consistentes com as listas.
6. `./scripts/build-metapackages.sh --check --verify-index ...` — `zram-tools`
   existe no índice do trixie; a única falha é `roseus-setup` (pacote local
   construído no CI, ausente nesta máquina).
7. `bash scripts/verify.sh` — 440 ok; falhas esperadas apenas nos `.deb`
   locais versionados de 0.5.1 e no `.deb` 0.7.0 ausente do `roseus-setup`
   (o CI compila todos antes de verificar).
8. `scripts/benchmark.sh` — executado neste host Debian 13 como teste de
   fumaça do parser/coleta; amostra em
   `docs/evidencias/otimizacao-0.7.0/benchmark-host-debian-13.txt`. Não é
   baseline oficial do Roseus.

Logs: `docs/evidencias/otimizacao-0.7.0/verificacao-estatica.txt` e
`docs/evidencias/otimizacao-0.7.0/benchmark-host-debian-13.txt`.

## CI (GitHub Actions)

- PR #5, run **49451681318** (primeira versão, squashfs zstd 6) **verde**:
  "Gerar os .deb dos apps Rust" passou em todos os crates (com `unpack` 158
  testes, incluindo `processors_is_within_supported_range`), `verify.sh`,
  geração da ISO e conferência do manifesto (2602 pacotes) e do tema.
  Medição: ISO 0.7.0 = **4.131.831.808 bytes** (4.121.575.989 no artefato zip)
  contra a ISO 0.6.0 = **3.657.433.088 bytes** (soma das partes da release
  v0.6.0; artefato zip 3.652.886.592): +13,0% e 3 partes de 1,8 GiB em vez de
  2. O squashfs foi revertido para xz.
- PR #5, run **49457626536** (versão final, squashfs xz) **verde**:
  `unpack` 158 testes ok, `verify.sh` ok, ISO gerada e conferida com 2602
  pacotes. Medição: ISO 0.7.0 = **3.674.210.304 bytes** (artefato zip
  3.670.218.029) contra 3.657.433.088 da 0.6.0 = **+0,46%**, ainda em duas
  partes de até 1,8 GiB (parte 00 = 1.887.436.800; parte 01 = 1.786.773.504).
- `zram-tools` foi confirmado presente no índice do trixie pelo
  `build-metapackages.sh --verify-index`; os metapacotes 0.7.0 são gerados e
  validados no CI.
- Evidência resumida: `docs/evidencias/otimizacao-0.7.0/ci-green.txt`.

## Pendências (execução real)

- Construir a ISO 0.7.0 no GitHub Actions (o workflow já compila os cinco
  `.deb` e valida o conteúdo do squashfs).
- Rodar `bash scripts/benchmark.sh --out ...` na ISO 0.6.0 (ou baseline
  anterior) e na 0.7.0 em QEMU BIOS e UEFI; anexar os dois resultados em
  `docs/evidencias/otimizacao-0.7.0/`.
- Confirmar no guest: `systemctl status zramswap`, `swapon --show`,
  `sysctl vm.swappiness`, `systemctl is-enabled zramswap`, `systemctl status`
  das unidades mascaradas, tamanho do initramfs e tempo de instalação.
- Rodar a matriz de QA do instalador (`docs/setup/QA.md`) e o teste de
  instalação em loop/QEMU; a validação em hardware real continua limitada à
  disponibilidade de uma máquina com Roseus.
- Reconfirmar no próximo run de CI que a ISO 0.7.0 (xz) segue abaixo de
  3,77 GB (duas partes de 1,8 GiB). Se um dia o layout de release passar a
  suportar 3 partes, reavaliar zstd no squashfs com medição de boot/instalação.

## Rollback

Cada otimização é independente e reversível por arquivo: remover o hook/conf
novo, remover `zram-tools` do metapacote, restaurar as linhas do `auto/config`
ou do `10-roseus.cfg`, e reverter o diff dos dois Cargo.toml e dos fontes Rust
com `git revert`. O harness e a checagem podem ficar mesmo se uma otimização
for revertida, ajustando `scripts/checks/performance.sh`.
