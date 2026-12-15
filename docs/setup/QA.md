# QA — instalador Roseus (`roseus-setup`)

Plano de testes da branch `feat/instalador-roseus`. Cobre o que pode ser
provado sem QEMU/ISO (`scripts/checks/setup.sh`, testes de unidade), o que
exige loop devices e o que só a ISO live em QEMU prova. Evidências ficam em
`docs/evidencias/setup/` (estrutura em `docs/evidencias/setup/README.md`).

## 1. Matriz de testes

### 1.1 Unidade (sem root, sem disco real)

Comandos (rodam no CI com toolchain; neste host sem Rust, apenas leitura):

```bash
cd resources/setup
cargo test --release --workspace
cargo clippy --release --workspace -- -D warnings   # se disponível no CI
```

| ID | Alvo | Caso | Esperado |
|---|---|---|---|
| U-01 | `setup-plan` | `InstallPlan::canonical_json` com campos em ordem fixa | JSON canônico estável entre execuções |
| U-02 | `setup-plan` | `confirmation_hash` muda quando qualquer campo do plano muda | hash diferente; igual para plano idêntico |
| U-03 | `setup-plan` | `validate` aceita plano EraseDisk válido (BIOS e UEFI) | `Ok(())` |
| U-04 | `setup-plan` | username/hostname inválidos, locale/timezone vazios, `version != 1` | `Err` com mensagem específica |
| U-05 | `setup-plan` | UEFI sem partição EFI; EraseDisk com `device: Some`; Manual sem `device: Some` | `Err` |
| U-06 | `setup-plan` | soma de `size_mib` excede o disco conhecido | `Err` |
| U-07 | `setup-plan` | `partition_device` para `/dev/sda`/`/dev/nvme0n1`/`/dev/mmcblk0` | `/dev/sda1`, `/dev/nvme0n1p1`, `/dev/mmcblk0p1` |
| U-08 | `setup-plan` | `default_erase_partitions` UEFI+BIOS, com/sem LUKS, LVM e swap | partições coerentes com firmware/opções |
| U-09 | `setup-ipc` | round-trip NDJSON de `UiMessage::Start`, `Cancel`, todos os `EngineMessage` | JSON de uma linha, UTF-8, sem quebra interna |
| U-10 | `setup-ipc` | linha inválida / campo faltando | erro claro, sem panic |
| U-11 | `setup-i18n` | todas as chaves existem em `pt_BR` e `en_US` | paridade de chaves, sem string vazia |
| U-12 | `setup-ui-kit` | tokens de tema carregam as 22 cores do contrato | todas definidas; nenhum hex fora de theme/tokens |
| U-13 | `setup-engine` | `run()` sem shell; ausência de `sh -c`/`bash -c` | comando executado via argv; `scripts/checks/setup.sh` passa |
| U-14 | `setup-engine` | `--version` imprime `roseus-setup-engine <VERSION>` | sai 0, versão == `VERSION` |
| U-15 | `setup-engine` | plano inválido via `--stdio` | emite `Error` e sai 1 |
| U-16 | `setup-engine` | log em `/var/log/roseus-setup.log` sem senhas | arquivo 0600; senha nunca aparece |
| U-17 | `setup-ui` | strings localizadas pt_BR/en_US presentes | sem texto placeholder/lorem; sem emoji |

### 1.2 Loop device (root, máquina/runner descartável)

Executar dentro de container/VM descartável com `losetup`, `sgdisk`,
`partprobe`, `cryptsetup`, `lvm2`, `squashfs-tools`. Nunca em disco físico.

```bash
truncate -s 8G /var/tmp/qa-disk.img
LOOP=$(losetup --find --show /var/tmp/qa-disk.img)
# rodar cenários com plano apontando para $LOOP; sempre limpar no trap
```

| ID | Caso | Esperado |
|---|---|---|
| L-01 | EraseDisk BIOS + ext4, EFI legada/GRUB BIOS | tabela GPT/MSDOS conforme firmware, partições criadas no `$LOOP` |
| L-02 | EraseDisk UEFI + ext4 + ESP | ESP 512 MiB FAT32 + raiz ext4 montada em `/target` |
| L-03 | EraseDisk UEFI + btrfs + subvolumes | `@`/`@home` criados e montados; `fstab` com `subvol=` |
| L-04 | `Filesystem` Xfs e F2fs (se kernel suportar) | mkfs correto; montagem ok |
| L-05 | Swap `None`/`Small`/`Suspend`/`File` | partição ou arquivo swap conforme escolha; `swapon` ok |
| L-06 | LUKS1 em raiz (`encrypt=true`) | `cryptsetup luksFormat --type luks1`/open; `/target/etc/crypttab` e initramfs configurados |
| L-07 | LVM sobre LUKS (`lvm=true`) | PV/VG/LV criados, montados e persistidos no boot |
| L-08 | Alongside (redimensionar partição existente) — **não oferecido na UI nesta entrega** | `ResizePlan` aplicado sem corromper dados; nova partição criada (teste futuro; hoje a UI só oferece EraseDisk e Manual com partições existentes) |
| L-09 | Manual com `format: false` | não formata partição existente; monta e preserva dados |
| L-10 | `unsquashfs` do squashfs de origem | raiz extraída em `/target`, permissões preservadas |
| L-11 | Chroot configure: usuário, hostname, locale, teclado, timezone | arquivos corretos em `/target/etc` e `/home` |
| L-12 | Boot: `grub-install`/`update-initramfs` em BIOS e UEFI | sem erro; entradas apontam para UUIDs corretos |
| L-13 | Cancelamento antes do commit | `Cancel` interrompe em ponto seguro; sai com `Error` ou estado limpo |
| L-14 | Falha de I/O simulada (disco cheio/readonly) | `Error` com detalhe; sem panic; `/target` desmontado |
| L-15 | Limpeza pós-execução | `/target` desmontado, LUKS fechado, loop detach, sem processos órfãos |

### 1.3 QEMU BIOS e UEFI (ISO live)

| ID | Caso | Esperado |
|---|---|---|
| Q-01 | Boot da ISO em QEMU BIOS (SeaBIOS) | sessão live sobe até o desktop; `roseus-setup` disponível no menu/boas-vindas |
| Q-02 | Fluxo completo BIOS: boas-vindas → idioma → disco → conta → resumo → instalar → fim | instalação conclui; reinício no disco instalado funciona |
| Q-03 | Boot da ISO em QEMU UEFI (OVMF) | live sobe em UEFI; motor reporta `firmware: Uefi` |
| Q-04 | Fluxo completo UEFI (ext4 e btrfs) | ESP criada; GRUB UEFI instalado; sistema instalado inicia |
| Q-05 | UEFI + Secure Boot (OVMF com MS certs) | UI mostra aviso de Secure Boot no resumo (não bloqueia indevidamente) |
| Q-06 | Disco muito pequeno (ex.: 4 GiB) | UI/motor recusam com mensagem clara antes de apagar |
| Q-07 | Dois discos (virtio + USB simulado) | seletor lista ambos com modelo/tamanho; só o escolhido é alterado |
| Q-08 | Cancelar antes do commit / tentar cancelar durante | botão só ativo antes do commit; aviso durante/após partição |
| Q-09 | Falha de senha do `pkexec` | UI mostra erro, não trava, permite tentar de novo |
| Q-10 | Offline (sem rede no QEMU) | instalação completa sem baixar nada |
| Q-11 | Log de instalação | `/var/log/roseus-setup.log` no live e no instalado; sem senhas |
| Q-12 | Fluxo pt_BR e en_US | todos os textos traduzidos, sem chaves faltando |

Comandos base (adaptar caminhos/ISO):

```bash
# BIOS
qemu-system-x86_64 -m 2048 -smp 2 -enable-kvm \
  -drive file=roseus.iso,media=cdrom -drive file=disk.qcow2,format=qcow2 \
  -boot d

# UEFI (OVMF)
qemu-system-x86_64 -m 2048 -smp 2 -enable-kvm \
  -bios /usr/share/OVMF/OVMF_CODE.fd \
  -drive file=roseus.iso,media=cdrom -drive file=disk.qcow2,format=qcow2 \
  -boot d
```

### 1.4 Visual: 4 resoluções × 2 temas × 2 idiomas

Matriz obrigatória (16 combinações, todas as telas do fluxo):

| Resolução | Tema | Idiomas | Foco |
|---|---|---|---|
| 1024×600 | claro e escuro | pt_BR, en_US | tamanho mínimo; nada cortado/sobreposto; rolagem quando necessário |
| 1280×800 | claro e escuro | pt_BR, en_US | layout padrão de notebook |
| 1366×768 | claro e escuro | pt_BR, en_US | comum em máquinas de entrada |
| 1920×1080 | claro e escuro | pt_BR, en_US | escala/centralização, não esticar conteúdo sem limite |

Telas a capturar em cada combinação: Boas-vindas, Idioma/Região/Teclado,
Disco, Opções avançadas, Conta, Resumo/Confirmar, Instalação (progresso),
Fim e Erro (simulado).

Critérios visuais:
- Nenhum texto cortado, sobreposto ou fora da janela em 1024×600.
- Rosa (#E978A0) apenas em assinatura/CTA (~2%); texto sobre rosa em tinta
  escura; superfícies escuras em grafite.
- Inter na UI; JetBrains Mono só em dados técnicos (disco, tamanho, log).
- Sem emoji, sem exclamações, sentence case, sem lorem ipsum.
- Espaçamento 4/8/12/16/24/32; cartões 10–12; botões 6–8.
- Tema claro e escuro com contraste legível (≥ 4.5:1 para texto normal).
- Transições curtas (120–180 ms) e respeito a redução de movimento.
- Ícone e `.desktop` com nome `roseus-setup`; janela única, sem dock/pill
  decorativos.

Captura automatizada por passo (executar na sessão live):

```bash
scripts/qa-setup-capture.py --name 01-boas-vindas-1024x600-light-pt_BR \
  --out docs/evidencias/setup/visual/1024x600/light/pt_BR \
  --log-file /var/log/roseus-setup.log --note "tela inicial"
```

Para forçar resolução no QEMU: `-device virtio-vga,xres=1024,yres=600` ou
`xrandr --output Virtual-1 --mode 1024x600` (X11/Cinnamon). Alternar tema
claro/escuro pelos ajustes do Cinnamon/Gtk ou `gsettings set
org.gnome.desktop.interface color-scheme prefer-dark`. Idioma na própria UI.

### 1.5 Acessibilidade

| ID | Caso | Esperado |
|---|---|---|
| A-01 | Navegação 100% por teclado (Tab/Shift+Tab/Enter/Espaço/Esc) | todos os controles alcançáveis; foco visível; ordem lógica |
| A-02 | Sem mouse: preencher idioma, disco, conta, confirmar e instalar | fluxo completo concluível |
| A-03 | Leitor de tela (Orca) nos títulos, rótulos e botões | nomes acessíveis presentes; sem controles sem rótulo |
| A-04 | Contraste alto / tema escuro | texto e foco legíveis; não depende só de cor para estado |
| A-05 | Redução de movimento ativada | animações desativadas ou reduzidas; nenhuma informação perdida |
| A-06 | Fonte ampliada / escala 125–150% | sem corte em 1024×600 ou rolagem quebrada |
| A-07 | Mensagens de erro | associadas ao campo/etapa; detalhe técnico copiável |
| A-08 | Diálogo de confirmação destrutiva | foco inicial seguro (não confirma apagar disco com Enter acidental) |

### 1.6 Segurança

| ID | Verificação | Esperado |
|---|---|---|
| S-01 | UI roda sem privilégio; motor só via `pkexec` | `pkexec /usr/libexec/roseus-setup-engine --stdio` |
| S-02 | Senhas trafegam só por stdin (JSON em uma linha) | ausentes de argv (`ps`), ambiente e arquivos temporários |
| S-03 | Log `/var/log/roseus-setup.log` | modo 0600, root, sem senhas; redigir se necessário |
| S-04 | `scripts/checks/setup.sh` | proíbe `sh -c`/`bash -c` em `setup-engine/src`; sem hex solto na UI |
| S-05 | Comandos externos | invocados por argv (sem shell), caminhos/argumentos validados; sem interpolação de entrada do usuário |
| S-06 | Plano e confirmação | `validate()` antes de qualquer escrita; hash de confirmação corresponde ao resumo mostrado |
| S-07 | Ausência de rede | instalação offline; nenhum download obrigatório |
| S-08 | Montagem/desmontagem | só `/target`; recusa disco live/sistema em uso; `umount` antes de sair |
| S-09 | Permissões do pacote | binários 0755, arquivos de dados 0644; nada setuid |
| S-10 | `pkexec` ausente ou usuário cancela | UI não prossegue; mensagem clara, sem queda |
| S-11 | Injeção em campos (hostname/usuário/nome) | rejeitados por `validate`; nunca passam por shell |
| S-12 | Logs/evidências | nenhuma senha em screenshots, logs ou arquivos de QA |

### 1.7 Falhas e recuperação

| ID | Cenário | Esperado |
|---|---|---|
| F-01 | `--probe` falha (lsblk ausente/erro) | UI mostra erro e permite tentar de novo; não lista disco falso |
| F-02 | Squashfs de origem ausente/corrompido | motor emite `Error` com detalhe; sai 1; não deixa `/target` montado |
| F-03 | Espaço insuficiente | validação/execução recusam antes de apagar; mensagem com tamanho necessário |
| F-04 | Disco somente leitura / I/O error | `Error` claro; estado limpo; sem panic |
| F-05 | `mkfs`/`cryptsetup`/`grub-install` falha | `Error` aponta etapa (`step`) e detalhe técnico; botão copiar log |
| F-06 | Queda de energia/interrupção durante instalação | próxima inicialização live permite reinstalar; UI não diz "fim" indevidamente |
| F-07 | Fechar janela durante instalação | bloqueia ou avisa; não deixa motor órfão |
| F-08 | Plano inválido enviado ao motor | protocolo rejeita antes de escrever no disco |
| F-09 | Ferramenta obrigatória ausente no live | erro explícito antes de particionar |
| F-10 | Cancelamento em etapa não cancelável | motor ignora/avisa; operação termina consistente |
| F-11 | Erro de tradução/chave ausente | chave visível não quebra layout; teste U-11 cobre paridade |

## 2. Checks estáticos e CI

```bash
# Rápido, sem toolchain (roda na Onda 0 e em qualquer host)
./scripts/checks/setup.sh
bash -n scripts/checks/setup.sh
bash -n scripts/build-setup-deb.sh   # quando existir
sh -n overlay/hooks/normal/*.hook.chroot* 2>/dev/null || true
python3 -c 'compile(open("scripts/qa-setup-capture.py").read(), "qa", "exec")'

# Verificação completa do repo (inclui scripts/checks/setup.sh via verify.sh na T5)
make verify
make release-check          # não publica nada
```

No CI (`.github/workflows`), os passos esperados para o instalador são:
1. `cargo test --release --workspace` em `resources/setup` quando
   `GITHUB_ACTIONS=true` (dentro de `scripts/build-setup-deb.sh`).
2. `./scripts/build-setup-deb.sh` antes de `make metapackages verify`.
3. `./scripts/checks/setup.sh` (e integração no `scripts/verify.sh` pela T5).
4. Build da ISO e, quando houver runner com KVM, roteiro QEMU BIOS/UEFI.

O `scripts/checks/setup.sh` valida estaticamente:
- arquivos-chave do workspace/contrato;
- workspace Rust (`resources/setup/Cargo.toml` e membros, quando existirem);
- ausência de hex solto (`#rrggbb`) em `setup-ui/src` e
  `setup-ui-kit/src`, exceto `theme.rs` e `tokens*`;
- desktop com `Exec=roseus-setup` e `Icon=roseus-setup` (no `resources/setup/data`
  e no overlay; legado Calamares no overlay é aviso até o cutover);
- presença de `pkexec` no build script ou na UI;
- proibição de `sh -c`/`bash -c` em `setup-engine/src`;
- `bash -n` em `scripts/build-setup-deb.sh`;
- `.deb` de `roseus-setup` (control, Depends mínimo, conteúdo, versão do
  marcador e desktop interno), quando existir.

## 3. Critérios de aceite

A entrega do instalador só é aceita quando:

1. `./scripts/checks/setup.sh` sai 0 sem `FALHA` (avisos só para artefatos de
   ondas futuras ou `.deb` não construído localmente).
2. `make verify` e `make release-check` passam em CI.
3. Todos os testes de unidade (U-01..U-17) passam em `cargo test --release`.
4. Loop device: L-01..L-15 executados em runner descartável com evidência de
   log (`loop/<caso>.log`), sem sobras de loop/LUKS/montagem.
5. QEMU BIOS e UEFI: fluxo completo instala e o sistema instalado inicia;
   Q-01..Q-12 com screenshots/logs.
6. Matriz visual 4×2×2 completa capturada, sem corte/sobreposição em 1024×600,
   sem hex solto na UI, sem emoji.
7. Acessibilidade A-01..A-08 verificada; fluxo teclado-only concluído.
8. Segurança S-01..S-12 verificada, incluindo ausência de senha em argv/log/tmp.
9. Falhas F-01..F-11 cobertas com logs e comportamento limpo.
10. `docs/evidencias/setup/README.md` preenchido com os arquivos reais e
    nenhuma evidência contendo senha.
