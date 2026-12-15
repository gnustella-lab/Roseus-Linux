# Auditoria final independente — instalador Roseus (`roseus-setup`)

**Data do snapshot:** 2026-12-14 ~22:18 UTC
**Branch:** `feat/instalador-roseus`
**HEAD commitado auditado:** `dc6acee` (`setup: equipe 4 (interface GTK4 completa) e icone do instalador`)
**Escopo:** auditoria somente leitura (T5-10); nenhum build local (`cargo`/`make`/`lb`/`qemu`) foi executado, conforme o contrato.

> **Nota de snapshot (árvore volátil):** durante a auditoria, outros workers T5
> estavam editando a árvore de trabalho. Além do diff `main...HEAD` (108
> arquivos), havia alterações e arquivos **não commitados** (cutover do
> Calamares em `overlay/`, `resources/welcome/`, `scripts/`,
> `docs/`, correções de compilação da UI e os novos `docs/setup/QA-QEMU.md`,
> `docs/setup/QA-VISUAL.md`, `scripts/qa-setup-qemu.sh` e
> `scripts/qa-setup-loop.sh`). O CI mais recente rodou sobre `dc6acee` sem
> essas alterações. Este relatório distingue **[HEAD/CI]** de **[worktree]**;
> itens marcados como “em atualização” precisam ser revalidados no commit final.

---

## Veredito final

## **BLOQUEADO**

O instalador novo está substancialmente implementado (seis crates, UI,
motor, empacotamento e cutover em progresso). Os checks estáticos do
worktree passam no que não depende de `.deb` construído. Porém **não há
evidência de um CI verde nem de uma ISO construída com o instalador novo**:
o HEAD commitado **não compila a UI** (o worktree tem a correção, ainda não
compilada nem commitada), falta uma capacidade **P0** da matriz de paridade
(`Alongside`), o cutover ainda tem um bug que **recria os assets do
Calamares** no build, há resíduos de Calamares no welcome e a matriz de QA
obrigatória (QEMU/loop/hardware/visual/acessibilidade/segurança) **não foi
executada**. O inventário de evidências está vazio.

Só é possível dizer **APROVADO PARA REVISÃO** depois de fechar os bloqueadores
P0/P1 abaixo, commitar a árvore T5, obter um run de `build-iso` verde com
`.deb` + ISO + testes unitários, e executar/registrar a matriz de QA em
ambiente descartável (QEMU/loop/VM) com as evidências em
`docs/evidencias/setup/`.

---

## 1. Critérios de aceite — tentativa de refutação

| # | Critério | Situação no snapshot | Evidência principal |
|---|---|---|---|
| 1 | Instalador novo completo (UI, estado, páginas, motor, build `.deb`) | **FALHA/PARCIAL** | Código existe (`resources/setup/crates/` com 6 crates; `scripts/build-setup-deb.sh`; `Makefile` alvo `setup`; `scripts/build.sh`; `scripts/build-disk-deb.sh`). Mas **[HEAD/CI]** `setup-ui` não compila: run `49405042001` falhou em “Gerar os .deb dos apps Rust” com E0308 (`pages/disk.rs:125`), E0382 (`pages/summary.rs:271`) e E0507 (`state.rs:234`). O worktree já contém as 3 correções (`gtk::pango::WrapMode`, empréstimo/clone de `mode`), mas sem compilação/CI. Além disso, `Alongside` está desabilitado na UI (`pages/disk.rs:183-190,486-493`; `state.rs:161-162`) — ver P0-3. |
| 2 | Privilégio `pkexec`/stdio e ausência de senha em argv/log | **APROVADO estático / PARCIAL em runtime** | UI monta `Start` em memória e escreve no stdin do filho; argv do `pkexec` é só motor + `--stdio` (`setup-ui/src/engine.rs:135-146,214-221`). Motor lê JSON do stdin, valida root em `main.rs:376-424`, usa `O_NOFOLLOW`/0600 no log (`main.rs:106-121`), redige segredos e padrões sensíveis (`main.rs:155-236,313-355`; `orchestrator.rs:89-92,459-468`). LUKS usa `--key-file -` por stdin (`crypto.rs:28-67,146-168`); senha de usuário/root só por stdin do `chpasswd` (`users.rs:227-241`). Sem `sh -c`/`bash -c` no engine (check `setup.sh` ok). **Sem evidência runtime** S-01..S-12 (ps/`/proc`/log/permissões em QEMU) — ver P0-2. |
| 3 | Coexistência/metapacote `roseus-installer` (Recommends, remoção de `roseus-setup`/live-* no target, proteção de `roseus-installer`/kernel/GRUB) | **APROVADO estático com ressalvas P2** | `resources/metapackages/roseus-installer/recommends` tem `roseus-setup` + live-* e não tem mais `calamares`; `packages` mantém kernel/GRUB/etc em Depends; `overlay/package-lists/20-roseus-live.list.chroot` coerente; `setup-engine/src/packages.rs:14-33` tem allowlist `LIVE_ONLY_PACKAGES` com `roseus-setup`/`calamares`/live-* e `PROTECTED_PACKAGES` com `roseus-installer`/`linux-image-amd64`/`grub-common`/`grub2-common`/`sudo`/`cryptsetup`; `orchestrator.rs:326-354` purga com `apt-get purge -y` (sem `autoremove`) e chama `verify_protected_packages`. Welcome prefere `roseus-setup` sem pkexec (`resources/welcome/src/system.rs:768-791`). Ressalvas: lista protegida menor que PARITY (P2-1), fallback/textos Calamares no welcome (P1-2), descrição do metapacote gerada ainda fala Calamares (P3-1). |
| 4 | Remoção do Calamares e assets mortos | **FALHA (P1)** | **[worktree]** removeu `overlay/includes.chroot/etc/calamares`, `usr/share/calamares/branding/roseus`, `resources/slideshow/`, `scripts/gen-slideshow.py`, `scripts/checks/slideshow.sh`, duplicata `overlay/.../install-roseus.desktop`, e ajustou `verify.sh`/`theme.sh`/`setup.sh`/hooks. **Porém** `scripts/gen-assets.py` ainda define `BRANDING = .../usr/share/calamares/branding/roseus` (linha 15), cria o diretório (linha 261) e grava `wallpaper.png`, `welcome.png`, `logo.png`, `productIcon.png` (linhas 266-282). `scripts/build.sh:24` executa `gen-assets.py` em todo build → **recria os assets mortos do Calamares** no overlay/ISO (o `verify` do CI roda antes do build da ISO). Resíduos adicionais: `resources/welcome/src/pages/inicio.rs:148,167,330-366`, `scripts/build-welcome-deb.sh:138,163,176,245`, alias `calamares` em `resources/icons/launchers.py:48`, `scripts/build-metapackages.sh:350-354`; `docs/index.html:170` ainda anuncia Calamares. |
| 5 | Checks/verify atualizados | **PARCIAL/OK com ressalva** | `scripts/verify.sh:584-612` roda explicitamente `scripts/checks/setup.sh` e evita duplicação no loop; `setup.sh` cobre workspace, hex solto, desktop, ícone, pkexec, shell proibido, tokens, sintaxe, cutover (Calamares ausente/recommends sem calamares/desktop sem duplicata), `.deb` quando existe. Executado: `setup.sh` → exit 1 **apenas** por `overlay/packages.chroot/roseus-setup_0.5.1_amd64.deb ausente` (artefato de build local); `setup-kit.sh` ok; `gen-setup-tokens.py --check` ok; `theme.sh` exit 0; `bash -n`/compilação py ok em todos os scripts e hooks. Ressalva: `QA.md:226-227` diz que `.deb` não construído localmente é aviso, mas `setup.sh:312-314` agora marca `erro` (exit 1) — alinhar doc ou check; `scripts/qa-setup-loop.sh` referencia `docs/setup/QA-E2E.md`, que não existia no snapshot. |
| 6 | Documentação/versão/ROADMAP | **PARCIAL (em atualização)** | **[worktree]** docs foram atualizados por outro worker durante a auditoria: `README.md`, `CHANGELOG.md`, `docs/NOVIDADES.md`, `docs/ROADMAP.md`, `docs/ARCHITECTURE.md`, `docs/BUILDING.md`, `docs/CUSTOMIZING.md`, `docs/RUST-MIGRATION.md`, `docs/SECURE-BOOT.md`, `docs/setup/BUILDING.md`, além de `QA-QEMU.md`/`QA-VISUAL.md`. `VERSION=0.5.1` e os 6 `Cargo.toml` batem (CHANGELOG registra “Não lançado”, sem bump). Ainda no snapshot: `docs/index.html:170` diz “Calamares com LUKS…”; `docs/setup/QA.md:58` pede “LUKS2” enquanto o motor implementa LUKS1 (`crypto.rs:1,157-159`; `advanced.rs:216`; `ADR.md:313`; `PARITY.md:42`); `docs/setup/QA.md:215` e `docs/setup/SECURITY.md:479-484,591,618-620` ainda descrevem Calamares/cutover como futuro; `docs/evidencias/setup/README.md:148-152` sem inventário. |
| 7 | Lacunas de teste (QEMU/hardware/loop não executados; UI compilada?) | **FALHA** | Último CI no HEAD (`49405042001`, 22:08–22:11 UTC) falhou na compilação da UI; run anterior (`49401098182`, commit `190e1f4`) chegou à ISO e falhou em `9930-roseus-icons.hook.chroot` por falta do ícone `roseus-setup` (corrigido em `dc6acee` com `launchers.py`, mas **nunca verificado em ISO verde**). Em `190e1f4` os testes unitários existentes passaram (157 lib do engine + 15 config + 8 storage + 8 i18n + 9 ipc + 22 plan, 1 ignorado), mas a UI da equipe 4 ainda tinha 0 testes e o código atual da UI nunca compilou/testou em CI. Nenhum caso QEMU (Q-01..Q-12), loop (L-01..L-15), hardware, visual 16 combinações, a11y A-01..A-08, segurança S-01..S-12 ou falhas F-01..F-11 foi executado; não há ISO nova; `docs/evidencias/setup/` contém só o `README.md`. Novos harnesses `qa-setup-qemu.sh`/`qa-setup-loop.sh` estão **não rastreados** e não executados; `qa-setup-loop.sh` admite que o motor não tem modo CLI para instalar em loop device (só testa ferramentas/plano). |
| 8 | Riscos de regressão | **ATENÇÃO** | Welcome: `system.rs` foi corrigido para `roseus-setup` sem pkexec, mas a UI ainda anuncia/abre “Calamares” e o toast de erro diz “O Calamares não está instalado” (`inicio.rs:148,333,366`), além do fallback morto `pkexec calamares` (`system.rs:782-789`). Ícones: alias `roseus-setup` adicionado em `launchers.py`, mas o hook `9930` só será provado no próximo build de ISO. Desktop duplicado removido do overlay (ok), pacote fornece o arquivo. `docs/` e site ainda com partes antigas. `resources/setup/Cargo.lock` inexistente (ver P2-4). Nenhuma alteração em `.github/workflows` (ok). |

---

## 2. Bloqueadores P0 / P1

### P0 — bloqueiam revisão/release

- **P0-1 — CI vermelho: UI não compila no HEAD commitado.**
  Evidência: `gh run list` / `gh run view 49405042001 --log-failed`
  (HEAD `dc6acee`, `conclusion: failure`, step “Gerar os .deb dos apps Rust”):
  - `error[E0308]` em `resources/setup/crates/setup-ui/src/pages/disk.rs:125`
    (`gtk::WrapMode` vs `gtk::pango::WrapMode`);
  - `error[E0382]` em `pages/summary.rs:271` (`plan.mode` movido antes);
  - `error[E0507]` em `state.rs:234` (`self.mode` movido de `&self`).
  O worktree atual já contém as correções (diff lido: `disk.rs:125`,
  `summary.rs:124,372`, `state.rs:234` + remoção do import não usado em
  `main.rs`), **mas não estão commitadas nem passaram por compilação/CI**.
  Também não há nenhum run verde de `build-iso` nesta branch.
  **Ação:** commitar a árvore T5 (incluindo os arquivos não rastreados),
  disparar `workflow_dispatch` e exigir “Gerar os .deb dos apps Rust”
  (build + `cargo test --release --workspace`) e “Gerar ISO” verdes.

- **P0-2 — Gate de QA/evidências não cumprido (QA.md §3, itens 4–10).**
  Nenhuma execução QEMU BIOS/UEFI, loop device, hardware, matriz visual
  4×2×2, acessibilidade, segurança runtime ou falhas foi feita/registrada.
  `docs/evidencias/setup/README.md:148-152` mantém o inventário
  “(preencher)”. `scripts/qa-setup-qemu.sh` e `scripts/qa-setup-loop.sh`
  são novos, não rastreados e nunca rodaram contra uma ISO. Sem isso não há
  prova de que o instalador instala e o sistema instalado inicia (critérios
  4–9 de `docs/setup/QA.md:222-240`), nem de S-01..S-12 (senhas fora de
  argv/log/tmp), cancelamento e falhas.
  **Ação:** após CI verde gerar ISO, executar QEMU BIOS+UEFI (fluxo completo
  até boot instalado), loop descartável quando aplicável, matriz visual/a11y
  e coleta de segurança; preencher o inventário com commit/versão. Se o
  harness de loop não puder testar instalação real (limitação declarada em
  `scripts/qa-setup-loop.sh:8-13`), documentar a lacuna ou criar seam no
  motor antes de declarar L-01..L-15 cobertos.

- **P0-3 — Modo `Alongside` (P0 em PARITY/QA) não existe na UI.**
  `docs/setup/PARITY.md:56` classifica `PAR-ALONGSIDE-EXT4` como **P0**
  (“Falha P0 não pode ser aceita como conhecida”, linhas 12-13) e
  `docs/setup/QA.md:60` tem L-08; `docs/setup/CONTRACT.md` e
  `docs/setup/UX.md` preveem `InstallMode::Alongside`. O motor tem
  `disk::resize_existing_partition` e `planner`, mas a UI:
  - só oferece “Usar o disco inteiro” e “Usar partições existentes”
    (`pages/disk.rs:451-493`), com texto “Instalar ao lado com
    redimensionamento automático não está disponível nesta versão”;
  - rejeita `Alongside` em `pages/disk.rs:183-190` e
    `state.rs:161-162` (“O modo ao lado ainda não está disponível”).
  **Ação:** implementar a seleção/redimensionamento na UI (resize2fs/parted
  já no motor) **ou** obter decisão explícita de escopo e atualizar
  CONTRACT/UX/PARITY/QA/CHANGELOG/ROADMAP para remover a promessa P0 (não
  deixar contrato e código divergentes). Enquanto divergir, é bloqueador de
  aceite.

### P1 — bloqueiam o cutover/release até correção (ou decisão registrada)

- **P1-1 — `scripts/gen-assets.py` recria o branding do Calamares removido.**
  `scripts/gen-assets.py:15,261-282` cria
  `overlay/includes.chroot/usr/share/calamares/branding/roseus/` e grava 4
  PNGs; `scripts/build.sh:24` chama esse script em todo build. Consequência:
  a árvore “limpa” do cutover ganha de volta assets mortos e a ISO os recebe;
  o check de cutover só passa porque `verify` roda antes de `build.sh`.
  **Ação:** remover `BRANDING`/gravações do Calamares de `gen-assets.py`
  (manter só backgrounds/pixmaps/icons/GRUB, ou apontar para
  `resources/setup/data`), e idealmente rodar `checks/setup.sh` também
  depois do build ou dentro de `build.sh`.

- **P1-2 — Welcome ainda exibe/usa textos e fallback do Calamares.**
  `resources/welcome/src/pages/inicio.rs:148` (“Abre o Calamares…”),
  `:167` (“O Calamares mostra o espaço…”), `:330-366`
  (confirmação/toasts “O Calamares não está instalado nesta imagem” e
  “Siga as telas do Calamares”) — mas `system.rs:768-791` agora lança
  `roseus-setup` primeiro. O usuário vê texto errado e, se o instalador
  faltar, a mensagem cita pacote removido. `system.rs:782-789` mantém
  `pkexec calamares` como fallback e `resources/welcome/README.md:44-48`
  o documenta; `CHANGELOG.md:62-67` afirma que os fallbacks de Calamares no
  welcome foram removidos, mas eles permanecem. Também
  `scripts/build-welcome-deb.sh:163` mantém `Suggests: calamares` e comentários/descrição (linhas 138,176,245)
  citando o Calamares.
  **Ação:** atualizar copy/diálogo/toasts para “instalador da Roseus”,
  remover fallback e `Suggests: calamares`, alinhar README/CHANGELOG.

- **P1-3 — Documentação de release/QA/segurança ainda inconsistente.**
  - `docs/index.html:170` ainda anuncia “Calamares com LUKS, LVM e btrfs”;
    linha 160 fala em slideshow.
  - `docs/setup/QA.md:58` exige “LUKS2”, mas implementação/ADR/PARITY são
    LUKS1 (`crypto.rs:1`, `advanced.rs:216`, `ADR.md:313`,
    `PARITY.md:42`).
  - `docs/setup/QA.md:215` ainda fala em “legado Calamares no overlay é aviso
    até o cutover”; `docs/setup/SECURITY.md:479-484,591,618-620` descreve
    allowlist sincronizada com `packages.conf` do Calamares e fallback como
    algo ainda existente.
  - `scripts/qa-setup-loop.sh:13,37,67` aponta para
    `docs/setup/QA-E2E.md`, ausente no snapshot (pode estar em produção por
    outro worker; revalidar no commit final).
  - `docs/evidencias/setup/README.md:20` cita `L-06-luks2.log` (alinhar com
    LUKS1).
  **Ação:** fechar a atualização documental no commit final e remover/ajustar
  referências ao Calamares e LUKS2.

- **P1-4 — Fechamento/cancelamento/falha da UI fora do contrato UX/QA.**
  - Não há `connect_close_request` na janela (`setup-ui/src/app.rs:291-338`):
    fechar durante a instalação não é bloqueado nem avisado (UX §2.3 regra 6,
    §3.1, QA F-07/Q-08). Se a UI encerrar, o motor pode continuar sem janela
    (stdout EPIPE é ignorado em `setup-engine/src/main.rs:114-121`).
  - `pages/progress.rs:129-154` envia `Cancel` imediatamente, sem o diálogo
    de confirmação exigido (UX §3.6, §5.9) e sem tratar o cancelamento antes
    da autorização do pkexec.
  - `pages/finish.rs:245-250` só oferece “Copiar log” e “Fechar” em erro;
    `state.rs:27-36` não distingue erro pré-commit de falha parcial, então
    não há “Tentar novamente” (pré-commit), “Voltar ao início”/“Reiniciar”
    (falha parcial) nem tela “Instalação cancelada” (UX §3.5, §5.10).
  - `orchestrator.rs:146-180` verifica `cancel` antes de `started()`, mas
    não imediatamente antes de `storage::prepare_storage`; um `Cancel`
    recebido entre o `Step{step:"partition"}` e a chamada de preparo não
    impede a escrita (janela pequena, mas contraria PAR-CANCEL-PRE).
  **Ação:** implementar close-request (bloquear durante install; confirmar
  antes do commit), diálogo de confirmação de cancelamento, estado
  pré-commit/falha parcial com ações da UX, e rechecar `cancel` antes de
  `prepare_storage`.

---

## 3. P2 / P3 (não bloqueiam sozinhos, mas devem entrar no release ou em nota)

- **P2-1 — Lista de pacotes protegidos menor que PARITY.**
  `docs/setup/PARITY.md:54` exige continuidade de kernel, GRUB/shim,
  `parted`, `cryptsetup` e `lvm2`; `packages.rs:26-33` protege
  `roseus-installer`, `linux-image-amd64`, `grub-common`, `grub2-common`,
  `sudo`, `cryptsetup` — faltam `lvm2`, `parted`, `shim-signed`,
  `grub-pc-bin`, `grub-efi-amd64-bin`; o teste
  `config_tests.rs:323-339` só confere 3 nomes. O motor não remove esses
  pacotes (allowlist), mas a verificação pós-instalação não prova o critério.
- **P2-2 — Requisitos da tela Boas-vindas divergem da UX.**
  `pages/welcome.rs:211` faz `can_continue = disk_ok`, ignorando `ram_ok`
  e `live_ok` (RAM < 2 GiB só avisa; live/squashfs ausente também não
  bloqueia “Começar”, contrariando UX §3.2/§4.2 e o texto da própria tela).
  Defaults de estado diferem de UX §4.1: `swap=Small` e
  `root_policy=Locked` (`state.rs:110,118`) vs `None`/`SameAsUser` no UX
  (linhas 255-264) — documentar decisão ou alinhar.
- **P2-3 — Política de senha divergente.**
  `docs/setup/UX.md:309` pede 8–64, mínimo 3 classes e nenhum caractere
  repetido >3×; `setup-ui/src/pages/account.rs:146-165` e
  `setup-engine/src/users.rs:70-87` só checam 8–64 e quebra de linha/NUL
  (teste aceita `"12345678"`, `users.rs:354`). Ou implementar a política ou
  registrar a simplificação em ADR/PARITY/UX.
- **P2-4 — `resources/setup/Cargo.lock` ausente.**
  Contrato (`CONTRACT.md:38`), ADR (`ADR.md:95`) e `docs/setup/BUILDING.md:13`
  dizem versionar quando existir e usar `--locked`; o build script só usa
  `--locked` se o arquivo existir. Sem lock, builds do CI não são
  reproduzíveis e uma atualização de índice pode quebrar MSRV 1.85; o cache
  do workflow também não inclui `resources/setup`. Gerar/commitar o lock
  (e, se possível, ajustar cache no futuro; workflow não pode ser editado
  nesta onda).
- **P2-5 — Checks x QA.** `docs/setup/QA.md:226-227` aceita `.deb` ausente
  localmente como aviso, mas `scripts/checks/setup.sh:312-314` devolve
  `FALHA`/exit 1; com isso `./scripts/checks/setup.sh` não sai 0 numa
  árvore limpa sem build Rust (neste host ele saiu 1 só por isso). Em CI,
  depois de gerar o `.deb`, deve passar. Alinhar o critério (ex.: aviso
  quando `GITHUB_ACTIONS` não estiver definido) ou atualizar QA.
- **P2-6 — Harnesses de QA novos ainda não integrados.** `docs/setup/QA-QEMU.md`,
  `docs/setup/QA-VISUAL.md`, `scripts/qa-setup-qemu.sh` e
  `scripts/qa-setup-loop.sh` estão não rastreados no snapshot; falta
  `docs/setup/QA-E2E.md`; `qa-setup-loop.sh` não exercita instalação real
  (sem modo CLI do motor para loop). Commitar, documentar e rodar quando
  houver runner/VM.
- **P2-7 — Cobertura de testes unitários da UI/front-end.**
  `setup-ui` tem só 4 testes em `engine.rs` (U-17/strings/EMOJI e páginas
  não têm teste); `setup-ui-kit` tem 0 testes (`setup-kit.sh` cobre
  estaticamente). `main.rs` não tem testes para U-14/U-15/U-16 (versão,
  plano inválido via `--stdio`, permissão/segredo do log), embora o
  orquestrador tenha teste de redação. O teste atual do engine precisa ser
  rodado no CI depois da correção da UI (no `190e1f4` passou; no HEAD
  atual nem chegou a rodar).
- **P3-1 — Resíduos de metadados/texto do Calamares em scripts.**
  `scripts/build-metapackages.sh:350-354` gera descrição do
  `roseus-installer` falando em “Calamares… modulo packages do Calamares”;
  `resources/icons/launchers.py:48` mantém alias `calamares`;
  `resources/icons/generate.py:129` e `resources/icons/README.md:200` citam
  Calamares; `docs/setup/ADR.md:286-307` (ADR-012) descreve o cutover como
  futuro (histórico; marcar superseded); `docs/apt/` contém metadados
  antigos do repo publicado (publicação é manual por decisão do projeto).
- **P3-2 — Documentação do instalador com status de onda antigo.**
  `docs/setup/CONTRACT.md:21-22,295-307` e `docs/setup/UX.md:1108` ainda
  falam em Calamares presente/cutover futuro como se não tivesse ocorrido;
  `docs/setup/PARITY.md:3-8` diz “Nenhum caso foi executado nesta máquina”
  (ok), mas pode registrar o status atual do cutover. Atualizar ou marcar
  como documento histórico da Onda 0.
- **P3-3 — `scripts/qa-setup-loop.sh` e `qa-setup-qemu.sh`** usam
  `/home/roseus-qa-loop`/cache do usuário; verificar permissões/limpeza em
  runner e nunca rodar em disco físico (já documentado). Sem ação bloqueante.

---

## 4. Verificações executadas nesta auditoria (sem toolchain/build)

| Comando | Resultado |
|---|---|
| `git diff main...HEAD --stat` | 108 arquivos, 26.466 inserções / 16 remoções (equipes 0–4) + alterações T5 não commitadas na árvore |
| `git branch --show-current` / `git rev-parse --short HEAD` | `feat/instalador-roseus` / `dc6acee` |
| `gh run list --branch feat/instalador-roseus` | 4 runs, **todos `failure`**: `49405042001` (HEAD, UI compile), `49401098182` (190e1f4, hook de ícone na ISO), `49398698741` (testes setup-plan), `49393704195` (deb) |
| `gh run view 49405042001 --log-failed` | E0308 `disk.rs:125`, E0382 `summary.rs:271`, E0507 `state.rs:234`; exit 101 |
| `gh run view 49401098182 --log` | testes unitários daquele commit passaram (157+15+8+8+9+22 etc., 1 ignorado); falha posterior no hook 9930: “Faltam ícones … install-roseus.desktop: Icon=roseus-setup” |
| `./scripts/checks/setup.sh` | exit 1 **somente** por `roseus-setup_0.5.1_amd64.deb ausente`; demais itens `ok` (workspace, tokens, hex, desktop/ícone, pkexec, sem sh -c, cutover, sintaxe) |
| `./scripts/checks/setup-kit.sh` | `setup-kit: ok` (exit 0) |
| `python3 scripts/gen-setup-tokens.py --check` | snapshot válido/sincronizado (exit 0) |
| `./scripts/checks/theme.sh` | exit 0; “branding do Calamares ausente (instalador roseus-setup)” |
| `bash -n`/`sh -n`/compile python | ok em `scripts/checks/*.sh`, `verify.sh`, `build-setup-deb.sh`, `build-disk-deb.sh`, `build.sh`, `build-welcome-deb.sh`, `qa-setup-qemu.sh`, `qa-setup-loop.sh`, `gen-assets.py`, `qa-setup-capture.py`, `gen-setup-tokens.py`, hooks 99x0 |
| Revisão estática de segurança | sem senha em argv/env/log/tmp no fluxo UI↔pkexec↔engine (LUKS/chpasswd por stdin; redação; log 0600/O_NOFOLLOW); sem `sh -c` no engine |

**Não executado (por regra):** `cargo build/test`, `make verify/release-check`,
`lb build`, QEMU, loop device ou qualquer alteração de `.github/workflows`.

---

## 5. O que falta — ordem sugerida para desbloquear

1. Corrigir P0-3 (Alongside na UI ou decisão de escopo refletida em
   CONTRACT/UX/PARITY/QA/CHANGELOG/ROADMAP) e P1-1 (`gen-assets.py`);
   limpar P1-2 (welcome copy/fallback) e P1-4 (close/cancel/erro da UI).
2. Commitar toda a árvore T5 (incluindo `docs/setup/QA-E2E.md` se for
   criado, `QA-QEMU.md`, `QA-VISUAL.md`, `qa-setup-qemu.sh`,
   `qa-setup-loop.sh`), gerar `Cargo.lock` (P2-4) e atualizar docs
   remanescentes (P1-3/P3).
3. Rodar `workflow_dispatch` e exigir o run verde: `.deb` do
   `roseus-setup` compilado, `cargo test --release --workspace` ok
   (incluindo os testes novos da UI), `make verify` ok, `Gerar ISO` ok
   (incluindo o hook 9930 com o ícone `roseus-setup` e o check de cutover).
4. Validar a ISO em QEMU BIOS e UEFI com o roteiro `QA.md`/`QA-QEMU.md`
   (instalação completa + boot do sistema instalado, offline, pt_BR/en_US,
   Secure Boot avisando, cancelamento/erro), loop devices em ambiente
   descartável quando aplicável, matriz visual 4×2×2, a11y e segurança
   runtime; registrar logs/screenshots e preencher o inventário em
   `docs/evidencias/setup/README.md`.
5. Atualizar checklist final de release (P0/P1 zerados, P2/P3 com decisão
   registrada) e só então reavaliar o veredito para **APROVADO PARA
   REVISÃO/RELEASE**.
