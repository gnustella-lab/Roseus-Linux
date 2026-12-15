# Roseus Linux 0.7.0 — Resultados da otimização

Execução do plano `docs/OTIMIZACAO-0.7.0.md` em 2026-12-14/15.
Base de estudo: `/home/linuxuser/.Estudo Omarchy/analysis`.
Branch de trabalho: `feat/otimizacao-0.7.0`.

## Resumo executivo

A 0.7.0 ataca o caminho crítico de boot, sessão, memória e instalação, seguindo
a tese do estudo Omarchy: **tirar trabalho do caminho crítico antes de mexer em
tuning de kernel**. Todas as mudanças abaixo são verificáveis estaticamente e
entram na imagem pelo overlay, pelo `auto/config`, pelos metapacotes ou pelo
fonte dos apps. A Fase 3 foi executada em QEMU BIOS e UEFI (5 repetições por
combinação); os dados brutos estão em `docs/evidencias/otimizacao-0.7.0/qemu/`.
O que ainda depende de hardware real está listado no fim.

Nesta máquina de desenvolvimento (4 núcleos, 3,6 GiB de RAM, sem Roseus
instalado, sem `cargo`/live-build e com `/tmp` em tmpfs quase cheio) não é
possível construir a ISO nem compilar os apps Rust; o CI é o caminho para isso.
A verificação local foi feita por `scripts/verify.sh` e fragmentos de checagem:
**437 itens ok**, com falhas somente nos `.deb` locais antigos (0.5.1) e na
ausência do `.deb` do `roseus-setup` 0.7.0, que o CI compila — ver
`docs/evidencias/otimizacao-0.7.0/verificacao-estatica.txt`.

## Mudanças implementadas

| # | Área | Mudança | Arquivo |
|---|---|---|---|
| 1 | Imagem | Squashfs mantido em xz após medição no CI: zstd nível 6 gerou ISO de 4,13 GB (+13,1%), 3 partes, contra 3,65 GB da 0.6.0; a validação em `scripts/checks/performance.sh` impede a volta sem revisar o split | `auto/config` |
| 2 | Boot | Initramfs nível 3 testado e revertido; o trixie já usa zstd nível 9 e o nível 3 não provou ganho no QEMU e aumentava o initrd | `scripts/checks/performance.sh` (guarda a regressão) |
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
  cobre 2 partes). Revertido para xz; após remover também o override de
  initramfs, a ISO final ficou em 3.657.433.088 bytes (0,0% vs 0.6.0).
- **initramfs em zstd nível 3 (revertido)**: o QEMU não mostrou ganho de boot e
  o initrd de teste ficou em 155,8 MB contra 147,0 MB da 0.6.0. Removido o
  override; o padrão zstd nível 9 do trixie fica. A checagem
  `scripts/checks/performance.sh` falha se o override voltar.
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

1. `bash scripts/checks/performance.sh` — 61 itens ok, rc=0.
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
7. `bash scripts/verify.sh` — 437 ok; falhas esperadas apenas nos `.deb`
   locais versionados de 0.5.1 e no `.deb` 0.7.0 ausente do `roseus-setup`
   (o CI compila todos antes de verificar).
8. `scripts/benchmark.sh` — testado no host Debian 13 (fumaça) e executado
   dentro das ISOs 0.6.0/0.7.0 em QEMU BIOS e UEFI: 5 repetições por
   combinação, no total **20 execuções**.
9. QEMU: zram ativo e sysctl aplicado em 5/5 execuções da 0.7.0; Monitor caiu
   de 1.140.104 para 649.736 bytes (-43,0%) e Uso de Disco de 848.464 para
   473.608 bytes (-44,2%). O boot total não mostrou ganho: nas medianas, BIOS
   22,04 s → 22,35 s (+0,31 s) e UEFI 20,74 s → 21,33 s (+0,59 s), dentro da
   variação do QEMU. Ver `docs/evidencias/otimizacao-0.7.0/qemu/RESUMO.md`.

Logs: `docs/evidencias/otimizacao-0.7.0/verificacao-estatica.txt`,
`docs/evidencias/otimizacao-0.7.0/benchmark-host-debian-13.txt` e
`docs/evidencias/otimizacao-0.7.0/qemu/RESUMO.md`.

## CI (GitHub Actions)

- PR #5, run **49451681318** (primeira versão, squashfs zstd 6) **verde**:
  "Gerar os .deb dos apps Rust" passou em todos os crates (com `unpack` 158
  testes, incluindo `processors_is_within_supported_range`), `verify.sh`,
  geração da ISO e conferência do manifesto (2602 pacotes) e do tema.
  Medição: ISO 0.7.0 = **4.131.831.808 bytes** (4.121.575.989 no artefato zip)
  contra a ISO 0.6.0 = **3.657.433.088 bytes** (soma das partes da release
  v0.6.0; artefato zip 3.652.886.592): +13,0% e 3 partes de 1,8 GiB em vez de
  2. O squashfs foi revertido para xz.
- PR #5, run **49457626536** (pré-Fase 3, squashfs xz e initramfs nível 3)
  **verde**: `unpack` 158 testes ok, `verify.sh` ok, ISO gerada e conferida
  com 2602 pacotes. ISO de 3.674.210.304 bytes; esta é a ISO usada no QEMU.
- PR #5, run **49485473674** (commit final 6c614cc, initramfs revertido) e
  main run **49489158960** **verdes**: ISO final = **3.657.433.088 bytes**
  (0,0% vs 0.6.0), duas partes de 1,8 GiB (part00 = 1.887.436.800; part01 =
  1.769.996.288). O run da tag **49492942160** publicou a release v0.7.0 com
  esses dois assets.
- PR #5, run **49461975684** (commit de docs sobre o código verde) **verde**:
  mais uma construção completa da ISO com 2602 pacotes, confirmando o estado
  do PR antes da Fase 3.
- `zram-tools` foi confirmado presente no índice do trixie pelo
  `build-metapackages.sh --verify-index`; os metapacotes 0.7.0 são gerados e
  validados no CI.
- Evidência resumida: `docs/evidencias/otimizacao-0.7.0/ci-green.txt`.

## QEMU (Fase 3)

Método: QEMU com KVM, `-machine q35`, 1536 MiB, 2 vCPUs e disco ext4 para
saída. O benchmark foi injetado no initramfs e disparado por timer 25 s após o
boot. A ISO 0.6.0 veio das duas partes da release; a 0.7.0 do QEMU veio do
artefato do run 49457626536 (antes da reversão do initramfs); a ISO final da
release ficou em 3.657.433.088 bytes. Para o UEFI, a ISO modificada foi iniciada pelo OVMF/GRUB; no
BIOS, o kernel/initrd foi iniciado diretamente pelo QEMU. O `systemd-analyze`
mede kernel + userspace (não firmware/GRUB).

| Modo | Versão | Boot (mediana) | zram | Máscaras | Monitor | Disco |
|---|---|---:|---|---|---:|---:|
| BIOS | 0.6.0 | 22,04 s | ausente | 9 | 1.140.104 B | 848.464 B |
| BIOS | 0.7.0 | 22,35 s | ativo | 12 | 649.736 B | 473.608 B |
| UEFI | 0.6.0 | 20,74 s | ausente | 9 | 1.140.104 B | 848.464 B |
| UEFI | 0.7.0 | 21,33 s | ativo | 12 | 649.736 B | 473.608 B |

Conclusão: memória comprimida, sysctl, máscaras e apps menores estão provados;
**ganho de tempo de boot não está provado** neste harness. As duas otimizações
de compressão que não se pagaram (squashfs zstd e initramfs nível 3) foram
revertidas e têm guarda de regressão.

## Pendências (execução real)

- Rodar a matriz de QA do instalador (`docs/setup/QA.md`) e o teste de
  instalação em loop/QEMU; a validação em hardware real continua limitada à
  disponibilidade de uma máquina com Roseus. O QEMU de boot (BIOS/UEFI) já foi
  feito.
- Confirmar no CI do commit final que a ISO 0.7.0 (xz, initramfs padrão) segue
  abaixo de 3,77 GB (duas partes de 1,8 GiB) e que todos os testes passam.
- Se um dia o layout de release suportar 3 partes, reavaliar zstd no squashfs
  com medição de boot/instalação; o harness está pronto.

## Rollback

Cada otimização é independente e reversível por arquivo: remover o hook/conf
novo, remover `zram-tools` do metapacote, restaurar as linhas do `auto/config`
ou do `10-roseus.cfg`, e reverter o diff dos dois Cargo.toml e dos fontes Rust
com `git revert`. O harness e a checagem podem ficar mesmo se uma otimização
for revertida, ajustando `scripts/checks/performance.sh`.
