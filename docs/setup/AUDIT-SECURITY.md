# Auditoria de segurança adversarial — instalador Roseus (T5-06)

- **Data:** 2026-12-14
- **Branch:** `feat/instalador-roseus` (base `dc6acee` + árvore de trabalho atual)
- **Tipo:** auditoria somente leitura de código e documentação; nenhum binário,
  `cargo`, `make`, `lb` ou QEMU foi executado.
- **Escopo:** `docs/setup/SECURITY.md`, `setup-engine/src/*`,
  `setup-ui/src/{engine,state,app}.rs`, `setup-ui/src/pages/*.rs`,
  `scripts/build-setup-deb.sh`, `resources/metapackages/roseus-installer/*`,
  `resources/welcome/src/system.rs` e `overlay/hooks/normal/*`.
- **Documentos de referência:** `docs/setup/CONTRACT.md`,
  `docs/setup/SECURITY.md` (incluindo AT-01..AT-21 e checklist da seção 10),
  `docs/setup/UX.md` e `docs/setup/QA.md`.

## Legenda de severidade

- **P0 (bloqueante):** permite perda de dados/gravação no disco errado ou
  quebra uma garantia central explicitamente exigida (AT/SEÇÃO 4/6/7) sem
  barreira compensatória. Deve ser corrigido antes do cutover.
- **P1 (alto):** desvio relevante de `SECURITY.md` com impacto de segurança,
  integridade ou confirmação; corrigir antes do cutover ou registrar exceção
  aprovada.
- **P2 (médio):** defesa em profundidade, robustez a falhas/DoS local,
  limpeza/RASTRO ou cobertura de testes incompleta.
- **P3 (baixo):** endurecimento, consistência menor ou documentação.

## Resultado executivo

A auditoria encontrou **21 achados**: **2 P0, 10 P1, 8 P2 e 1 P3** (ver
detalhamento abaixo). Há achados graves: a barreira de identidade/TOCTOU do
disco descrita na seção 4 do `SECURITY.md` (AT-11/AT-12/AT-13) não está
implementada de fato; a gravação de `fstab`/`crypttab` e do `/swapfile`
segue symlinks em `/target`; a UI resolve `pkexec`/`ROSEUS_SETUP_ENGINE`
pelo ambiente/PATH; a UI não compara o `plan_hash` devolvido pelo motor; e o
módulo de pacotes usa `apt-get purge` e inclui `roseus-setup`, ambos
proibidos ou contraditos pela seção 8 do `SECURITY.md`.

Controles positivos confirmados por leitura: não há uso de shell
(`sh -c`/`bash -c`); as senhas não aparecem em argv/ambiente/arquivo
temporário/log nas chamadas revisadas (`chpasswd` e `cryptsetup` usam pipe);
o log tenta `O_NOFOLLOW` + dono root + 0600 e aplica redação; `mount`/
`bind_mount` usam vetor de argumentos e `--`; `packages.rs` não chama
`autoremove` e usa allowlist fixa com `dpkg-query`; o build do `.deb` usa
`--root-owner-group`, instala os binários como 0755 root:root sem setuid e
valida versão/arquivos.

## Achados

### S-01 — P0 — Identidade do disco não é verificada de forma estrita (AT-11)

**Arquivos/linhas:** `setup-engine/src/planner.rs:211-225`,
`planner.rs:289-307`, `planner.rs:135-203`, `planner.rs:754-775`;
`setup-engine/src/probe.rs:11-25`, `probe.rs:157-198`;
`setup-engine/src/storage.rs:562-571`; `setup-engine/src/main.rs:414-441`.

**Evidência:**
- `verify_disk_identity` compara caminho (busca por igualdade literal em
  `find_probe_disk`, linhas 275-287), tamanho, e chama
  `compare_optional_text` para modelo/serial. `compare_optional_text`
  (linhas 289-307) só compara quando **ambos** os lados são não vazios
  (`!plan_trimmed.is_empty() && !probe_trimmed.is_empty()`). Serial vazio no
  plano, no probe ou em ambos faz a verificação passar. Os próprios testes
  `planner.rs:754-765` afirmam que modelo/serial vazios são aceitos, e
  `planner.rs:769-775` afirma que disco removível/ambiente live é aceito.
- Não há exigência de serial não vazio/estável, detecção de ambiguidade
  (dois discos com mesma tupla), nem uso de `ID_SERIAL`/WWID/serial do sysfs:
  `probe.rs:11` pede ao `lsblk` apenas `NAME,PATH,SIZE,MODEL,SERIAL,RM,TRAN,TYPE,FSTYPE,MOUNTPOINT,LABEL`.
- Em `InstallMode::Manual`, se o probe não retornar partições
  (`using_probe = !existing.is_empty() == false`, linhas 140-146), o motor
  aceita qualquer `device` que apenas comece pelo prefixo textual do disco
  (`device_belongs_to_disk`, linhas 161-166 e 354-382), sem verificar
  existência, tamanho ou tipo de bloco; não compara tamanho das partições
  existentes com o probe em nenhum modo.
- `normalized_disk_path`/`normalized_device` (linhas 309-337) e
  `setup-plan/src/validate.rs:27-43,107-132` validam só prefixo `/dev/` +
  ausência de espaços/controle; não rejeitam `..` no caminho, não fazem
  `canonicalize` sob `/dev/`, não verificam `is_block_device()`, não
  rejeitam loop/ram/zram/sr/dm/partição como disco, e não confirmam que a
  partição é filha real do disco re-probado (AT-02/AT-03).

**Impacto:** um `StartRequest` hostil ou um hotplug/troca de mídia entre o
probe da UI e o commit pode fazer o motor gravar em disco diferente do
confirmado (ou em disco sem serial, removível ou origem live). Viola
diretamente a seção 4.1–4.2 e AT-11 do `SECURITY.md`.

**Correção recomendada:** exigir serial não vazio e estável para qualquer
operação destrutiva; comparar **todos** os campos da identidade com igualdade
estrita (inclusive modelo/serial vazios = erro), incluir serial do sysfs/WWID
no probe, recusar ambiguidade (mais de um disco com a mesma tupla), validar
caminho canônico sob `/dev/`, tipo bloco real, pai/partição, tamanho das
partições existentes e rejeitar loop/ram/zram/sr/dm; nunca aceitar
`device` sem confirmação do re-probe.

### S-02 — P0 — Sem re-probe no commit, sem proteção TOCTOU por descritor, sem checagem de montagem/live e sem lock de instância (AT-12/AT-13)

**Arquivos/linhas:** `setup-engine/src/orchestrator.rs:128-145,164-189`;
`setup-engine/src/storage.rs:552-635,301-322`;
`setup-engine/src/disk.rs:31-80,90-162,168-307,613-617`;
`setup-engine/src/main.rs:422-442`.

**Evidência:**
- O motor faz um único `probe::probe()` em `orchestrator.rs:128`, valida e
  em seguida passa o mesmo snapshot `&probe` para `storage::prepare_storage`
  (linha 179). Não há segundo probe/verificação de identidade imediatamente
  antes de `wipe_disk`/`sgdisk`/`mkfs`/`cryptsetup luksFormat`, nem
  `udevadm settle` antes de concluir a revalidação.
- `storage::prepare_storage_steps` chama `disk::create_gpt_partitions(&plan.disk.path, ...)`
  (linha 309) e os comandos destrutivos usam apenas strings de caminho. Não
  existe em nenhum módulo `open(..., O_NOFOLLOW|O_CLOEXEC)` do nó de bloco,
  `fstat`/`st_rdev`/inode, comparação `stat` do caminho antes de cada
  comando destrutivo, nem descritor mantido aberto (busca por `flock`/
  `st_rdev`/`O_NOFOLLOW` em `disk.rs`/`storage.rs` não retorna nada).
- Não há checagem de disco/partições montados antes de `erase_disk`
  (`disk::wipe_disk`, linhas 31-43, não lê `/proc/mounts`). A única
  checagem de `/proc/mounts` é no redimensionamento
  (`disk.rs:190-198`), só compara caminho exato e **ignora a checagem se
  `/proc/mounts` não puder ser lido** (`if let Ok(mounts)`); não cobre
  partições montadas via symlink/by-id. `planner.rs:185-192` só recusa
  ponto de montagem live em partição existente de manual/alongside; não há
  verificação de que o disco escolhido não é a origem live medium nem de que
  não ganhou partições montadas desde o início.
- Não existe lock de instância única: `main.rs:422-442` só inicia a thread
  de cancelamento; não há `flock`, diretório `/run/roseus-setup` nem
  verificação de segunda instância em `orchestrator.rs:108-114`.

**Impacto:** TOCTOU por troca de nó/symlink ou hotplug depois da validação
pode direcionar `sgdisk`/`wipefs`/`mkfs`/`cryptsetup` para outro
dispositivo; disco montado ou mídia live pode ser apagado; duas execuções
simultâneas do motor podem disputar o mesmo disco/VG/mapper. Viola seções
4.3–4.6, 7.2 e AT-12/AT-13.

**Correção recomendada:** novo probe curto + `udevadm settle` imediatamente
antes do commit; abrir cada nó resolvido com `O_NOFOLLOW|O_CLOEXEC`,
verificar por `fstat` que é bloco, guardar `st_rdev`/inode e comparar com
`stat` e com o sysfs imediatamente antes de cada comando destrutivo;
verificar `/proc/mounts` (falha = erro, não ignorar) para o disco e todas as
partições, inclusive origem live; criar lock exclusivo `flock` em
`/run/roseus-setup/lock` (diretório 0700 root, `O_NOFOLLOW`) e sair com erro
sem tocar em disco se ocupado.

### S-03 — P1 — Execução de comandos contorna `exec.rs`/allowlist; caminhos relativos/PATH, ambiente herdado, sem timeout/limites de saída

**Arquivos/linhas:** `setup-engine/src/exec.rs:63-71,82-194,224-277,285-315`;
`setup-engine/src/probe.rs:22-25`; `setup-engine/src/crypto.rs:28-78,98-131`;
`setup-engine/src/lvm.rs:26-40,126-187`;
`setup-engine/src/btrfs.rs:25-55,113-154`;
`setup-engine/src/configure.rs:62-101,446-537`;
`setup-engine/src/users.rs:122,136,146,148,164,182,204,232`;
`setup-engine/src/configure.rs:775,780`; `setup-engine/src/fs.rs:39-46`.

**Evidência:**
- `exec::run`/`run_captured`/`run_streaming` aceitam qualquer string em
  `cmd`, sem exigir caminho absoluto, sem allowlist e sem rejeitar programa
  fora da lista; `Command::new(cmd)` resolve pelo `PATH` herdado. O
  `exec.rs` também não chama `env_clear()` em nenhum subprocesso, não
  define timeout e `run_captured` acumula stdout/stderr sem limite;
  `run_streaming`/line reader usam `read_until` e buffers sem limite.
- Vários módulos nem passam por `exec.rs`: `probe.rs:22`
  (`Command::new("lsblk")`), `crypto.rs:33`
  (`Command::new("cryptsetup")`), `lvm.rs:161-168`
  (`Command::new(program)` com PATH de `find_executable`,
  linhas 26-40/126-140), `btrfs.rs:26,50,133` (`btrfs`/`mount`) usam
  caminho relativo e herdam o ambiente do motor (inclusive possíveis
  `LD_PRELOAD`/`CRYPTSETUP_*` quando o motor é chamado fora do pkexec ou o
  ambiente do pkexec for permissivo). O teste `scripts/checks/setup.sh`
  só procura `sh -c`/`bash -c`, não detecta essas chamadas.
- `disk.rs:256-262` e `exec::which` procuram ferramentas pelo PATH;
  `configure.rs:62-101` aceita comando sem `/` (resolvido pelo PATH
  interno do chroot), e `users.rs` chama `getent`, `useradd`, `usermod`,
  `id`, `chfn`, `chpasswd`, `passwd` e `configure.rs` chama
  `locale-gen`/`update-locale` por nome relativo; a seção 5 exige
  executáveis absolutos e allowlist.
- Validações de defesa fracas em módulos que executam: `fs.rs:39-46` só
  exige `len > 5` + prefixo `/dev/`; `crypto.rs:98-109` aceita qualquer
  caminho absoluto (não só `/dev/`) e não rejeita newline/controle;
  `lvm.rs:101-114` aceita `/dev/../x` e não verifica bloco;
  `btrfs.rs:113-137` só valida não vazio e não usa `--` antes de
  dispositivo/destino. Nenhum `run_captured`/`run_streaming`/`chroot`
  tem timeout de execução.

**Impacto:** um `PATH`/ambiente controlado ou futuro chamador pode executar
programa diferente do esperado como root; ferramenta pendurada bloqueia o
motor indefinidamente; saída grande de ferramenta/unsquashfs pode esgotar
memória; falha de defesa se algum caminho/arquivo chegar com `..`/controle
a um comando. Viola seções 5 e checklist "Todo comando usa exec.rs com
caminho absoluto ... ambiente limpo, timeout, saída limitada".

**Correção recomendada:** centralizar todas as execuções em `exec.rs` com
allowlist de caminhos absolutos (mapa fixo por ferramenta), rejeitar
relativos/`..`/controle, usar `env_clear()` + apenas `LC_ALL=C`, `PATH`
fixo, `DEBIAN_FRONTEND=noninteractive` quando aplicável; implementar
timeout com kill/wait; limitar stdout/stderr e linhas (ex.: descartar além do
limite); migrar `crypto.rs`, `lvm.rs`, `btrfs.rs` e `probe.rs` para o
helper; validar bloco real/`/dev/` canônico em `fs.rs`/`crypto.rs`/
`lvm.rs`/`btrfs.rs` e usar `--` quando suportado; no chroot usar
caminhos absolutos internos allowlistados.

### S-04 — P1 — `fstab`/`crypttab` gravados com `fs::write`/`create_dir_all` seguindo symlink (AT-19)

**Arquivos/linhas:** `setup-engine/src/fstab.rs:63-65,327-375` (e
`initramfs.rs:92-106`, que só lê `fstab`).

**Evidência:** `FSTAB_PATH`/`CRYPTTAB_PATH` são caminhos absolutos fixos
`/target/etc/fstab`/`/target/etc/crypttab` (linhas 63-65).
`write_fstab_and_crypttab` (linhas 333-339) chama `ensure_parent_dir`
(linhas 350-359), que usa `fs::create_dir_all(parent)` sem verificar
symlink em nenhum componente, e `write_file_0644` (linhas 362-374), que usa
`fs::write(path, contents)` (abre/trunca seguindo symlink) seguido de
`fs::set_permissions(path, ...)`. Não usa o helper seguro
`configure::write_file` (`O_NOFOLLOW` + verificação por componente). Se
`/target/etc` ou `/target/etc/fstab`/`crypttab` for symlink (por
exemplo, raiz existente reutilizada com `format=false` — ver S-12 — ou
symlink plantado no filesystem alvo antes da etapa), o motor root escreve/
trunca o arquivo apontado fora de `/target` (ex.: `/etc/fstab` do live).
Viola seção 3.2/6.3 e AT-19.

**Correção recomendada:** usar `configure::write_file(target, "etc/fstab", ...)`
e `.../crypttab` (criando diretórios sem seguir symlink e abrindo com
`O_NOFOLLOW|O_CREAT` e modo restrito), verificar `fstat` regular/dono e
não usar caminhos absolutos fixos fora do helper; adicione teste com
`/target/etc` symlink para fora.

### S-05 — P1 — `/swapfile` criado com `fallocate`/`mkswap` seguindo symlink e falha tratada só como aviso

**Arquivos/linhas:** `setup-engine/src/initramfs.rs:146-198`;
`setup-engine/src/orchestrator.rs:310-316`.

**Evidência:** `apply_swapfile` monta `swapfile_path = target.join("swapfile")`
(linha 161), chama `exec::run("fallocate", &["-l", "1G", &swapfile], None)`
(linhas 165-166), `std::fs::set_permissions(&swapfile_path, ...)` (linhas
168-174) e `run_in_chroot(target, "/usr/sbin/mkswap", &["/swapfile"], None)`
(linhas 176-177) sem `symlink_metadata`/`O_NOFOLLOW` no `/swapfile`.
`std::fs::read_to_string(&fstab_path)` (linhas 147-152) também segue
symlink. Se `/target/swapfile` for symlink para arquivo do live, o
`fallocate` e o `mkswap` operam no destino do link como root. Além disso,
`orchestrator.rs:310-316` apenas registra aviso em falha e continua,
podendo deixar `/swapfile` parcial/criado sem entrada no fstab.

**Correção recomendada:** criar `/swapfile` via `openat` relativo ao
diretório alvo com `O_CREAT|O_EXCL|O_NOFOLLOW` e modo 0600, verificar
`fstat` regular, executar `fallocate`/mkswap sobre descritor/caminho
verificado sem seguir link (ou usar `O_NOFOLLOW` + verificação de
componentes); ler fstab/crypttab com o helper de leitura sem symlink; em
falha, remover o arquivo parcial e propagar erro/entrada de limpeza em vez de
ignorar silenciosamente.

### S-06 — P1 — UI resolve `pkexec`/`engine` por ambiente/PATH e `restart_system` usa `pkexec` relativo (AT-20)

**Arquivos/linhas:** `setup-ui/src/engine.rs:61-75,149-183,209-230`;
`setup-ui/src/app.rs:190-195`.

**Evidência:** `engine_binary_path` lê `ROSEUS_SETUP_ENGINE` sem nenhuma
restrição de produção, sem exigir caminho absoluto, e ainda faz fallback para
`roseus-setup-engine` no `PATH` (linhas 61-75). `find_pkexec` aceita
`ROSEUS_SETUP_PKEXEC` (linhas 149-153) e, se ausente, procura `pkexec` no
`PATH` via `which_program` (linhas 155-183), em vez de usar
`/usr/bin/pkexec`. `start_install` faz
`Command::new(&pkexec).arg(&engine).arg("--stdio")` (linhas 218-224),
sem verificar que `pkexec` é `/usr/bin/pkexec` e que o engine é
`/usr/libexec/roseus-setup-engine` absoluto/dono root/sem escrita de
grupo/outros; um caminho de engine vindo do ambiente começando por `-`
também poderia ser interpretado como opção do `pkexec` (não há `--`
nem validação de caminho absoluto). A seção 2.3 exige argv fixo
`["/usr/libexec/roseus-setup-engine", "--stdio"]` e diz que
`ROSEUS_SETUP_ENGINE` é apenas de desenvolvimento; `ROSEUS_SETUP_PKEXEC`
nem é previsto no `SECURITY.md`. `app.rs:190-195` ainda executa
`Command::new("pkexec").args(["systemctl", "reboot"])` por PATH.

**Impacto:** um processo local sem privilégio que consiga influenciar o
ambiente/PATH da sessão do usuário (ex.: diretório de usuário no PATH) pode
substituir `pkexec`/`roseus-setup-engine` por binário malicioso exibido
na autenticação, desviando o fluxo de privilégio/fishando a senha de
administrador; viola a chamada exata exigida por AT-20 e a fronteira de
privilégio.

**Correção recomendada:** usar caminho fixo `/usr/bin/pkexec` e
`/usr/libexec/roseus-setup-engine`, validar `metadata` (arquivo absoluto,
dono root, sem escrita grupo/outros, sem setuid); permitir override de
desenvolvimento somente sob `cfg(debug_assertions)`/modo explícito, ainda
exigindo caminho absoluto; remover `ROSEUS_SETUP_PKEXEC`; para reboot usar
`/usr/bin/pkexec` + caminho absoluto de `/usr/bin/systemctl` (ou D-Bus
logind) e não resolver por PATH.

### S-07 — P1 — UI não compara o `plan_hash` do motor com o hash exibido nem cancela em divergência (AT-14)

**Arquivos/linhas:** `setup-engine/src/orchestrator.rs:160-162`;
`setup-ui/src/pages/progress.rs:239-244`;
`setup-ui/src/pages/summary.rs:258-269`;
`setup-ui/src/app.rs:143-160`.

**Evidência:** o motor registra `plan_hash=<hex>` como
`EngineMessage::Log` em `orchestrator.rs:162`. A UI trata qualquer
`EngineMessage::Log` apenas anexando ao log
(`progress.rs:239-244`), sem extrair nem comparar com o
`confirmation_hash()` calculado no resumo (`summary.rs:258`); não existe
ocorrência de `plan_hash` no código da UI (busca só encontra
`confirmation_hash` no resumo) e `begin_install` (`app.rs:143-160`) não
guarda/verifica hash antes de iniciar. Em divergência de plano exibido vs
executado, a UI não envia `Cancel` antes da fase destrutiva. Viola seção
3.3, AT-14 e checklist.

**Correção recomendada:** guardar o hash exibido no estado; ao receber
`Log` com prefixo `plan_hash=`, comparar o hex completo e, se divergir,
enviar `Cancel` imediatamente antes de qualquer operação destrutiva (e
idealmente não habilitar/avançar a etapa destrutiva antes da confirmação);
teste de integração com plano alterado após o resumo. O motor pode continuar
registrando o hash, mas a UI precisa implementar a barreira prevista.

### S-08 — P2 — Resumo e tela de disco não exibem serial nem hash completo

**Arquivos/linhas:** `setup-ui/src/pages/disk.rs:391-424`;
`setup-ui/src/pages/summary.rs:109-130,258-269`.

**Evidência:** a tela de disco mostra modelo, caminho, tamanho e firmware
(linhas 391-424), mas não `selected_disk.serial`; o resumo mostra apenas
modelo, caminho, tamanho e modo (linhas 109-130) e nenhum campo serial. O
hash no resumo é somente o prefixo de 12 caracteres (`take(12)`, linhas
258-260), sem exibir o valor completo nos detalhes técnicos. A seção 3.3 e o
checklist exigem disco (caminho, modelo, **serial**, tamanho) e o valor
completo do hash nos detalhes técnicos (UX também prevê série na lista de
discos).

**Correção recomendada:** exibir o serial no seletor/detalhes de disco e no
resumo; disponibilizar o hash completo em seção expansível/detalhes técnicos
copiável, mantendo o prefixo no cartão resumido; teste de UI/preview.

### S-09 — P1 — Fechamento/cancelamento/EOF antes do commit não interrompe com segurança; UI não bloqueia fechar

**Arquivos/linhas:** `setup-ui/src/app.rs:143-160,197-200`;
`setup-ui/src/pages/progress.rs:127-155,211-216`;
`setup-engine/src/main.rs:422-442`;
`setup-engine/src/orchestrator.rs:147-189,198-246`.

**Evidência:**
- A UI não conecta `close-request`/destruição de janela em lugar nenhum
  (busca por `close_request`/`delete_event` vazia em `setup-ui/src`).
  Fechar a janela antes ou durante a instalação encerra a UI sem pedir
  confirmação, sem enviar `UiMessage::Cancel` e sem aguardar o motor
  (`app.rs` não tem handler; UX exige bloqueio/confirmação).
- No motor, a thread de cancelamento (`main.rs:422-442`) sai ao EOF sem
  marcar `cancel`; se a UI fechar/morrer antes do commit, o EOF é ignorado
  e o orquestrador continua até `storage::prepare_storage`
  (`orchestrator.rs:178-189`) — podendo apagar/formatar o disco sem janela
  visível. A seção 7.1 diz que a UI deve enviar `Cancel` e aguardar antes de
  descartar o processo.
- O único `cancel.load` antes da fase destrutiva é em
  `orchestrator.rs:147`; depois disso, `prepare_storage` recebe os
  parâmetros sem `cancel` e executa `wipe_disk`/`sgdisk`/`mkfs`/
  `luksFormat` (linhas 301-385 de `storage.rs`). Um `Cancel` que chegue
  entre a linha 147 e o início de `prepare_storage` (ou durante ele) não
  impede a escrita; só é observado em `orchestrator.rs:199`, quando o disco
  já foi alterado, e então retorna "cancelada" após ter apagado o disco.
- `orchestrator.rs:171-176` emite `Step("partition")` antes de chamar
  `prepare_storage`; a UI desabilita o botão nesse Step
  (`progress.rs:211-215`), antes de a gravação realmente começar, enquanto
  um `Cancel` enviado antes desse Step ainda pode chegar tarde ao motor.

**Correção recomendada:** adicionar handler de fechamento na UI que, antes
do commit, confirme, envie `Cancel`, aguarde o motor terminar e só então
feche; durante/após o commit, bloquear o fechamento com aviso. No motor,
manter estado explícito `committed`; EOF/Cancel antes do commit devem marcar
cancelamento e abortar sem qualquer escrita (checar cancelamento
imediatamente antes da primeira operação destrutiva e não só antes do
probe), enquanto EOF/EPIPE durante/depois do commit devem ser ignorados;
alinhar a emissão do Step de commit com o início real da escrita; testar
AT-15.

### S-10 — P1 — Cancelamento durante `unpack` mata `unsquashfs` depois do commit (viola seção 7.1)

**Arquivos/linhas:** `setup-engine/src/orchestrator.rs:198-246`;
`setup-engine/src/unpack.rs:50-57`; `setup-engine/src/exec.rs:82-169`.

**Evidência:** o orquestrador documenta a extração como "único ponto
destrutivo com cancelamento seguro" (linha 198) e passa `cancel` para
`unpack::unpack_squashfs` (linhas 215-222). `unpack.rs:53` chama
`exec::run_streaming(..., Some(cancel))`; em `exec.rs:156-168`, ao ver
`cancel`, o helper faz `child.kill()` e `child.wait()`. Como a tabela de
partições, formatação, LUKS e LVM já foram concluídos em
`prepare_storage` (linhas 178-189), isso interrompe `unsquashfs` no meio
da cópia, deixando o sistema alvo parcial e contradizendo a seção 7.1
("depois de iniciada a gravação destrutiva, o cancelamento não interrompe a
operação no meio") e AT-15. A UI desabilita Cancel no Step `unpack`
(`progress.rs:211-215`), mas uma UI hostil/cancelamento precoce ainda pode
exercitar o caminho.

**Correção recomendada:** remover `cancel` do `run_streaming` da extração
(ou só verificar antes de iniciar `unsquashfs`); depois do commit, deixar a
etapa terminar ou falhar naturalmente e limpar; atualizar comentário/contrato
e adicionar teste que envia `Cancel` durante `unpack` e verifica que o
processo não é morto e a instalação conclui/trata erro de forma consistente.

### S-11 — P1 — `packages.rs` usa `apt-get purge` (proibido) e inclui `roseus-setup`, contra a seção 8 do SECURITY.md

**Arquivos/linhas:** `setup-engine/src/packages.rs:1-23,91-123`;
`docs/setup/SECURITY.md:476-501,591-593`;
`resources/metapackages/roseus-installer/recommends:16-27`.

**Evidência:** a função monta `args = ["purge", "-y", <pacotes>]`
(`packages.rs:111-119`) passando a `/usr/bin/apt-get` no chroot. A seção
8 do `SECURITY.md` (linhas 488-490) diz explicitamente: **"proibido
`apt-get autoremove`, `apt-get purge`, curingas/globs, ... `apt-get remove`
sem lista explícita..."**, e o checklist (linhas 591-593) repete "sem
`autoremove`, `purge`, globs, wildcard". Além disso,
`LIVE_ONLY_PACKAGES` inclui `"roseus-setup"` (linha 17), enquanto a seção
8 (linhas 500-501) diz "não remover `roseus-welcome`/`roseus-setup` como
pacote: o que sai do target é o atalho/autostart de live e a configuração do
Calamares". O comentário de `recommends` e o próprio módulo usam
"purge" e justificam remover `roseus-setup`, em desacordo com o documento
normativo. **Não há `autoremove`** no código (ponto positivo), a lista é
fixa e filtrada por `dpkg-query` (linhas 81-102) e os pacotes são passados
como argumentos separados.

**Impacto:** `purge` remove também arquivos de configuração (contrariando a
política conservadora) e pode remover o pacote `roseus-setup`/metadados que
o documento normativo manda preservar; a divergência entre código e
`SECURITY.md` deixa o cutover sem critério verificável em AT-18/checklist.

**Correção recomendada:** decidir e alinhar o contrato: se o documento é a
fonte de verdade, trocar para `apt-get remove -y -- <pacotes>` (somente
allowlist do §8, sem `roseus-setup`), remover `roseus-setup` de
`LIVE_ONLY_PACKAGES` e ajustar `recommends`/comentários; se a remoção de
`roseus-setup` for intencional por estar em Recommends, atualizar a seção 8
e o checklist para listá-lo explicitamente e registrar a decisão. Manter
sem `autoremove`, sem wildcard/glob e com lista explícita.

### S-12 — P1 — Validações insuficientes e tardias: plano inválido/curto passa e só falha depois de apagar o disco

**Arquivos/linhas:** `setup-plan/src/validate.rs:45-88,90-217,235-266,316-401`;
`setup-plan/src/lib.rs:154-179`; `setup-engine/src/configure.rs:539-575,593-630,690-714`;
`setup-engine/src/users.rs:70-88,100-118,180-193`;
`setup-engine/src/orchestrator.rs:147-303`;
`setup-engine/src/storage.rs:85-96,587-600`;
`setup-engine/src/disk.rs:168-308`.

**Evidência:**
- `setup-plan` aceita `keyboard_layout`/`keyboard_variant` apenas sem
  espaços (não aplica allowlist; aceita `/`, aspas, NUL/controle não
  espaço); `configure::validate_keyboard_field` (linhas 690-714) rejeita
  caracteres fora de `[A-Za-z0-9_.\-,+:]` somente em
  `apply_locale_time`, que roda depois do particionamento/unpack.
- `setup-plan/src/validate.rs` `valid_locale` aceita `C`, `POSIX`,
  `C.UTF-8` (linhas 353-355) e idiomas de 3 letras (linhas 362), mas
  `configure::validate_locale` (linhas 539-575) exige exatamente
  `xx_XX` (5 bytes) + `.UTF-8`; `valid_timezone` aceita segmento
  começando com `-` (chars permitem `-`), mas `configure::validate_timezone`
  (linhas 593-629) rejeita componente começando com `-`. Um plano
  `locale="C"` ou `timezone="America/-foo"` passa `plan.validate()` e só
  falha em `apply_locale_time`, depois de `wipe_disk`/`mkfs`/unpack.
- Não há limites de tamanho para `disk.model`/`disk.serial`,
  `full_name`, `password` (StartRequest) ou `disk.path`/`device` no
  `setup-plan`/motor; `main.rs` só impõe 1 MiB na linha inteira (e depois
  de ler, ver S-15). `full_name` só gera aviso se inválido
  (`users.rs:180-193`).
- `users::apply_users` valida `password` (mínimo 8) em
  `users.rs:107-109`, chamado por `run_after_mount`
  (`orchestrator.rs:302-304`) **depois** de `prepare_storage`
  (`orchestrator.rs:178-189`) e `unpack` (`215-246`). Em criptografia,
  `storage::validate_luks_password` só exige não vazio/quebras
  (`storage.rs:85-96`) antes de `crypto::format_luks1` em
  `storage.rs:355`; senha curta ou `root_password` inválido só falha
  depois de o disco já ter sido apagado/formatado. O mesmo vale para
  `plan.validate()` aceitar `alongside_resize` em `Manual` (linhas
  235-239 só rejeitam `EraseDisk`) e para `PartitionPlan.encrypted`/
  `lvm` verdadeiros em partição não-root (não validados; `storage.rs:587-588`
  só considera raiz e ignora os flags nas demais, apesar de `summary` os
  exibir), e para duplicidade de mount points normalizados (`/boot` vs
  `/boot/`; `HashSet` literal em `validate.rs:95,193`).
- `Manual` com raiz `format=false` é aceito (`validate_partitions` não
  exige `format=true` para raiz existente; `storage.rs:589` calcula
  `root_format = format || is_new`). Nesse caso o motor monta um filesystem
  existente não confiável, extrai o squashfs por cima e faz chroot nele;
  sobras/symlinks/binários do sistema antigo podem interferir nas escritas
  e nos comandos executados como root (agravado por S-04/S-05/S-14).

**Impacto:** um plano hostil ou com campo incomum pode causar apagamento e
formatação do disco antes de falhar numa validação que deveria ser pura/
pré-destrutiva (perda de dados sem instalação), ou reutilizar raiz não
confiável com efeitos de privilégio. Viola seção 3.1 ("antes de qualquer
operação com efeito ... validações adicionais ... limites de tamanho ...
allowlists") e contrato de validação.

**Correção recomendada:** mover toda validação de plano, strings, locale,
timezone, teclado, senhas (usuário/root/LUKS, mínimo/máximo/política),
coerência de flags e regra de `alongside_resize` para antes de
`prepare_storage` (idealmente em `setup-plan::validate` + revalidação no
motor logo após o parse, antes do probe/efeito); rejeitar raiz
`format=false` ou exigir confirmação/validação explícita de sistema
existente; normalizar mount points antes de checar duplicidade; validar
`device`/`disk` como bloco real sob `/dev/`; aplicar limites de
comprimento a todas as strings do `StartRequest`.

### S-13 — P1 — Origem `filesystem.squashfs` validada só por `exists`/`metadata` (segue symlink, não exige root/modo/meio live)

**Arquivos/linhas:** `setup-engine/src/probe.rs:123-129`;
`setup-engine/src/storage.rs:26-27,98-123`;
`setup-engine/src/unpack.rs:28-39`; `setup-engine/src/planner.rs:247-257`.

**Evidência:** `detect_live_squashfs` usa `Path::new(LIVE_SQUASHFS).exists()`
(segue symlink e não verifica dono/modo/tipo); `storage::locate_squashfs`
usa `std::fs::metadata(candidate)` (segue symlink), só checa
`meta.is_file()` e valida o caminho apenas como string absoluta sem
`..`/controle; não exige dono root, modo sem escrita para grupo/outros,
arquivo regular aberto sem symlink, nem que o caminho esteja contido no
diretório do meio live (`/run/live/medium`). Se o probe não informar
caminho, cai em `DEFAULT_SQUASHFS` fixo; `unpack.rs:34` também usa
`squashfs.is_file()` (segue symlink). A premissa 1.5 e a seção 3.2 exigem
"arquivo regular, root, não gravável por usuário sem privilégio, em caminho
absoluto sob o meio live ... rejeitar symlink".

**Impacto:** como o squashfs é extraído e seus binários são executados em
chroot como root, uma origem symlink/gravável fora do meio live permitiria
injetar conteúdo confiável de forma indevida (especialmente combinada com
`ROSEUS_SETUP_ENGINE`/ambiente ou estados residuais do live).

**Correção recomendada:** implementar verificação com `symlink_metadata`/
`open(O_NOFOLLOW|O_CLOEXEC)`, exigir arquivo regular, `uid 0`, permissões
sem escrita de grupo/outros, caminho canônico contido no diretório do meio
live detectado, e verificar que o probe retornou exatamente esse caminho;
não usar fallback silencioso em produção ou validar o fallback com as mesmas
regras; adicionar testes de symlink/permissão.

### S-14 — P2 — Chroot com comandos relativos via PATH interno e bind mounts graváveis de `/dev`, `/proc`, `/sys`, `/run`

**Arquivos/linhas:** `setup-engine/src/configure.rs:62-101,434-537`;
`setup-engine/src/users.rs:122,136,146,148,164,182,204,232`;
`setup-engine/src/configure.rs:775,780`;
`setup-engine/src/mounts.rs:118-124,199-288`;
`setup-engine/src/storage.rs:455-463` (e `fstab.rs:196-202`).

**Evidência:** `run_in_chroot_env` usa `env_clear` e `PATH` fixo
(positivo), mas `validate_command` permite nome sem `/`; os callers
citados executam `chpasswd`/`useradd`/`locale-gen`/`getent` etc. por
nome relativo dentro do `PATH` do alvo (`/usr/local/sbin:/usr/local/bin:...`),
em vez de `/usr/bin/<ferramenta>` absoluto e allowlist como exige a seção 5.
Com raiz reutilizada `format=false` (S-12), um binário em
`/usr/local/bin/chpasswd` no filesystem antigo seria executado como root.
`mount_chroot_binds` usa `mount --bind` sem opções para `/dev`, `/dev/pts`,
`/proc`, `/sys` e `/run` (linhas 223-247); `bind_mount` só passa `--bind`.
São montagens graváveis do live expostas ao chroot; a seção 5 pede opções
conservadoras (`nodev,nosuid`) e evitar bind mounts desnecessários. A
montagem da raiz usa `defaults` (sem `nodev,nosuid`), assim como o fstab
padrão. `unmount_chroot_binds` (270-288) ignora falhas de `umount`/lazy,
sem registrar/propagar erro de limpeza.

**Correção recomendada:** executar comandos internos do chroot sempre por
caminho absoluto allowlistado (ex.: `/usr/bin/chpasswd`, `/usr/sbin/useradd`)
sem depender do `PATH` interno; restringir bind mounts ao mínimo (remontar
`ro,nodev,nosuid` onde possível, evitar `/run` ou expor só o necessário);
usar opções `nodev,nosuid` nos mounts do alvo; fazer limpeza de binds
retornar/logar falhas e propagar ao `Error`.

### S-15 — P2 — Leitura ilimitada de stdin no motor antes do limite de 1 MiB; UI sem limites de stderr/stdout/probe

**Arquivos/linhas:** `setup-engine/src/main.rs:31-32,361-389,422-442`;
`setup-ui/src/engine.rs:78-119,266-347`.

**Evidência:** `main.rs:366` usa `read_line(&mut line)` sem teto; o
tamanho só é checado em `379` (`line.len() > MAX_START_LINE_BYTES`),
depois de o processo root já ter alocado toda a linha. A thread de
cancelamento (`430-437`) repete o padrão: `read_line` ilimitado e só depois
`line.len() <= MAX_CANCEL_LINE_BYTES`. A UI (`engine.rs:269-283`) acumula
todo o stderr em `String` sem limite; o reader de stdout usa
`BufReader::lines()` sem limite por linha; `probe_system` usa
`Command::output()` sem limite de saída. `setup-ipc::decode_ui` não aplica
limite de tamanho (a barreira fica só no main, tarde).

**Impacto:** uma UI hostil/comprometida ou entrada forjada pode esgotar a
memória do processo root (DoS local) e a UI pode consumir memória ilimitada
com stderr/stdout de ferramenta/engine. Viola seção 2.4/5 (limite de linha,
saída limitada).

**Correção recomendada:** ler no máximo `MAX + 1` bytes usando
`Read::take`/buffer limitado ou `fill_buf`/limitador de linha antes de
alocar; rejeitar excesso sem construir a String completa; limitar linhas e
acumulados de stderr/stdout na UI e saída do probe; adicionar teste com
linha gigante sem newline.

### S-16 — P2 — Segredos em memória: `Debug` derivado em tipos com senha, cópias não zeradas e `line` do Start não apagada

**Arquivos/linhas:** `setup-ipc/src/lib.rs:13-28`;
`setup-ui/src/state.rs:43-93`;
`setup-engine/src/main.rs:256-291,361-398,444-482`;
`setup-engine/src/configure.rs:491-499`;
`setup-engine/src/users.rs:227-251`;
`setup-engine/src/crypto.rs:21-26,151-153,185-187`.

**Evidência:** `StartRequest` e `UiMessage` derivam `Debug`
(`setup-ipc/src/lib.rs:14-27`), assim expõem `password`/`root_password`
se formatados; `AppState` deriva `Clone, Debug` com `password` e
`confirm_password` (`state.rs:43-93`) e é clonado em cada `ctx.state()`.
No motor, `line` (JSON completo com senhas, `main.rs:362-383`) permanece
intacta até o fim de `run_stdio`; só `req.password`/`root_password` são
apagados em `479-482`; `decode_ui` já criou cópias intermediárias.
`configure.rs:491-499` clona `input.to_string()` (contém
`usuario:senha
`) para a thread de stdin e essa cópia é descartada sem
zerar; `users.rs:227-251` zera apenas o `input` original.
`crypto.rs:151-153,185-187` cria `stdin_data` com a senha e não zera;
`redact` em `crypto.rs:21-26` só substitui a forma literal da senha (não
a versão escapada JSON — a sanitização posterior do `main.rs` cobre o
caminho normal, mas chamadas diretas ao módulo não). **Não foi encontrada
senha em argv, ambiente, log, `/tmp` ou `EngineMessage` nas chamadas
revisadas**; o problema é exposição latente via `Debug`/cópias e limpeza
incompleta.

**Correção recomendada:** remover `Debug` de `StartRequest`/`UiMessage`/
`AppState` (ou implementar `Debug` redigido manualmente); apagar com zeros
`line`, buffers intermediários, cópias de thread e `stdin_data` logo após
uso; evitar clonar `AppState`/plano com segredos desnecessariamente;
incluir segredo no redactor de `crypto` também em forma escapada e
documentar limitações best-effort.

### S-17 — P2 — Log: symlink/erro em `/var/log/roseus-setup.log` desabilita o log silenciosamente; arquivo existente não é verificado antes de escrever

**Arquivos/linhas:** `setup-engine/src/main.rs:106-121,444-445`.

**Evidência:** `open_install_log` retorna `Option<File>`; qualquer falha
(`O_NOFOLLOW` em symlink, permissão, `uid != 0`, não arquivo regular)
retorna `None` (linhas 106-121), e `main` apenas faz
`let log = open_install_log();` (`444`), prosseguindo sem log e sem
mensagem de erro. O `mode(0o600)` só se aplica na criação; para arquivo
preexistente o motor abre, verifica `uid 0`/`is_file`, e só depois chama
`file.set_permissions(0600)` (linhas 114-120); não verifica `nlink`/
hardlink nem se o arquivo já tinha modo permissivo/estava aberto por outro
processo. O uso de `O_NOFOLLOW`, dono root e sanitização de linha são
positivos, mas o contrato (AT-17/checklist) espera log root 0600 com symlink
rejeitado de forma observável.

**Impacto:** perda de trilha de auditoria/diagnóstico silenciosa; se um log
antigo root tiver modo permissivo, um processo sem privilégio pode abri-lo
antes da correção de modo e continuar lendo (janela TOCTOU); hardlinks não
são detectados.

**Correção recomendada:** tratar falha de abertura/validação do log como
erro da etapa (emitir `Error` sanitizado antes de qualquer efeito
destrutivo) ou pelo menos registrar no stdout/erro; criar/abrir com
`O_NOFOLLOW|O_CREAT|O_APPEND|O_CLOEXEC` e verificar `fstat` (regular,
`uid 0`, `nlink == 1`, modo 0600) antes de escrever, recusando arquivo
existente inadequado; não seguir caminho em `set_permissions` (usar
`fchmod` no fd).

### S-18 — P2 — Limpeza/RAII: `panic=abort` sem guarda `Drop`, falhas de unmount/cleanup não propagadas e nomes fixos de LVM/LUKS

**Arquivos/linhas:** `resources/setup/Cargo.toml:17-21`;
`setup-engine/src/storage.rs:41-58,642-713`;
`setup-engine/src/orchestrator.rs:257-259,393-404`;
`setup-engine/src/mounts.rs:270-288`;
`setup-engine/src/lvm.rs:10-20,82-99`.

**Evidência:** o perfil release usa `panic = "abort"`; `MountedTarget` é
um struct sem `Drop`, e a limpeza só ocorre em caminhos explícitos
(`cleanup_after_error`/`cleanup_storage`). Um panic aborta o processo sem
desmontar/swapoff/fechar LUKS/LVM. `cleanup_storage` retorna `()` e apenas
loga falhas (linhas 656-693); `unmount_chroot_binds` ignora falhas de
`umount`/lazy (270-288); o orquestrador não inclui falhas de limpeza no
`Error` (seção 7.2 exige que falhas de limpeza virem detalhe do `Error`).
`cleanup_storage` decide "configurado" por `Path::new("/target/etc/fstab").is_file()`
(segue symlink) e usa nomes fixos de VG `roseus`/`lv root` e mapper
`roseus-crypt` sem checar se já existiam antes da execução (embora
`open_luks`/`vgcreate` falhem se já houver mapper/VG, o cleanup por nome
fixo deve ser guardado por registro de criação); `lvm::create_lvm` usa
`-ff` e `remove_lvm` remove VG por nome.

**Correção recomendada:** usar guarda RAII/`scopeguard` ou bloco `Drop`
para limpeza idempotente em erro/cancelamento/panic (ou reavaliar
`panic=abort` no binário root), registrar/retornar falhas de limpeza e
incluí-las no `Error`; verificar montagem/prefixo e identidade de recursos
criados; evitar nomes fixos colidíveis ou registrar/confirmar inexistência
prévia; testar injeção de falha AT-16.

### S-19 — P2 — Cobertura de testes de abuso e checagens estáticas incompleta (AT-01..AT-21)

**Arquivos/linhas:** `scripts/checks/setup.sh:245-280`;
`setup-engine/src/planner.rs:754-775`;
`setup-engine/tests/storage_tests.rs:250-285`;
`setup-engine/tests/config_tests.rs` (testes listados); `setup-plan/src/lib.rs` testes.

**Evidência:** `scripts/checks/setup.sh` só procura `sh -c`/`bash -c` no
engine (linhas 265-280); não há checagem estática para `autoremove`,
`purge`, `Command::new` com caminho relativo/string, `/tmp` ou
allowlist de caminhos. A checagem de `pkexec` (linhas 245-262) apenas
testa se a string "pkexec" aparece no build script ou na UI — o próprio
`Depends` do build script contém "pkexec", então ela passa mesmo que a UI
use PATH/env, como ocorre em S-06. Os testes de identidade cobrem apenas
casos felizes/divergência de valor; `planner.rs:754-775` codifica
explicitamente aceitação de modelo/serial vazios e de disco removível/live.
Não foram encontrados roteiros/testes AT-01, AT-02, AT-03, AT-06, AT-07,
AT-08, AT-11, AT-12, AT-13, AT-14, AT-15, AT-17, AT-18, AT-19, AT-20 e
AT-21 como exigido pela seção 9/checklist.

**Correção recomendada:** adicionar testes unitários/integração de abuso
(planos hostis, probe falso/hotplug, symlink em `/target`, log symlink,
cancel/EOF, lock concorrente, fake `pkexec`/PATH, allowlist de comandos) e
expandir `scripts/checks/setup.sh` para falhar em `autoremove`/`purge`/
`Command::new` relativo e em chamadas `pkexec` não absolutas; atualizar o
teste de identidade para exigir serial não vazio.

### S-20 — P2 — TOCTOU residual em escritas/cópias fora dos helpers seguros

**Arquivos/linhas:** `setup-engine/src/cleanup.rs:240-313`;
`setup-engine/src/boot.rs:148-237`;
`setup-engine/src/configure.rs:223-289`;
`setup-engine/src/mounts.rs:131-197`;
`setup-engine/src/system.rs:200-218`.

**Evidência:** `cleanup::copy_grub_wallpaper` faz
`symlink_metadata` do destino (linhas 270-286) e depois `fs::copy(&source, &destination)`
(linha 288), que abre o destino seguindo symlink se ele for trocado na
janela TOCTOU; a origem também é lida após checagem. `boot::write_target_file`
e `configure::write_file` verificam componentes com `symlink_metadata` e
abrem só o arquivo final com `O_NOFOLLOW`, mas fazem `set_permissions` pelo
caminho depois de fechar (segue possível symlink trocado) e criam arquivos
com modo padrão antes de aplicar modo restrito; `ensure_dir_under` também
tem janela entre `symlink_metadata` e `create_dir`/`create_dir_all`.
`system::copy_network_config` lê o perfil após `file_type()` sem abrir por
fd relativo. O impacto é maior quando o alvo pode ser reutilizado
(`format=false`, S-12) ou por processo concorrente sem privilégio no
`/target` (embora o mountpoint normal seja root 0755).

**Correção recomendada:** usar operações relativas a fd (`openat2`/
`O_NOFOLLOW` por componente, `fchmod` no fd antes de escrever), abrir
origem com `O_NOFOLLOW` e `fstat`, evitar `fs::copy` para caminho
verificado sem proteção; limitar permissões no `open` e não reabrir por
caminho.

### S-21 — P3 — Hardening de execução no Welcome e no `postinst`; inconsistências documentais menores

**Arquivos/linhas:** `resources/welcome/src/system.rs:450-473,770-809`;
`scripts/build-setup-deb.sh:188-201`;
`resources/setup/data/README-SECURITY.md`; `docs/setup/SECURITY.md`.

**Evidência:** o Welcome resolve `roseus-setup`, `calamares` e
`pkexec` pelo `PATH` (`which`, linhas 450-473; `launch_installer`,
770-792) e lança com nome relativo (`spawn_detached`, 798-809), mantendo
fallback `pkexec calamares` apesar de o cutover remover o Calamares do
repositório. O `postinst` usa `command -v update-desktop-database`/
`gtk-update-icon-cache` pelo `PATH` (linhas 188-200). Não constitui
escalada de privilégio do motor; é um vetor de PATH hijacking na sessão do
usuário/phishing e contraria a preferência por caminhos absolutos; o
`README-SECURITY.md` do pacote afirma re-probe/sysfs/O_NOFOLLOW/limites que
não estão implementados (ver S-01..S-05, S-12, S-13), o que também é uma
inconsistência documental. O build do `.deb` está correto quanto a
permissões (0755 root:root, sem setuid, `--root-owner-group`), versão e
arquivos.

**Correção recomendada:** no Welcome usar caminhos absolutos
`/usr/bin/roseus-setup` e `/usr/bin/pkexec` (ou remover o fallback
Calamares após o cutover); no `postinst` chamar caminhos absolutos com
verificação de existência; atualizar `README-SECURITY.md`/docs após as
correções para não prometer controles ausentes.

## Controles positivos verificáveis (não são achados)

- Sem shell: não há `sh -c`/`bash -c` no engine; `mount`/`bind_mount`
  usam argv e `--`; `exec.rs` monta `Command` com vetor de argumentos.
- Segredos nas chamadas atuais: `Start` segue por stdin; `chpasswd` recebe
  `usuario:senha` por stdin do chroot; `cryptsetup` usa `--key-file -`
  com dados por stdin; nenhuma senha foi encontrada em argv, ambiente,
  `/tmp`, log ou `EngineMessage`.
- Log: `O_NOFOLLOW` + verificação de arquivo regular/dono root + 0600 +
  redação de segredos/controles no `main.rs`, com ressalvas em S-17/S-16.
- Pacotes: allowlist fixa, `dpkg-query` antes do `apt-get`, sem
  `autoremove`, sem glob/`sh`; ressalva de `purge`/`roseus-setup` em S-11.
- `.deb`: build script valida versão dos binários, monta com
  `--root-owner-group`, binários 0755 root:root sem setuid, control com
  `pkexec` e ferramentas obrigatórias; `bash -n`/scripts e hooks `sh -n`
  passam (não foi executado build real nesta auditoria).
- Escritas no alvo em `configure::write_file`, `boot::write_target_file`
  e `cleanup` verificam symlinks em componentes; exceções `fstab`,
  `/swapfile`, `fs::copy` apontadas em S-04/S-05/S-20.

## Inconsistências SECURITY.md × código (resumo para o cutover)

1. Seção 3.1 (validação adicional antes de efeitos) vs S-12 (validação
   tardia de locale/timezone/teclado/senha/limites).
2. Seção 4.1–4.6 (re-probe, serial obrigatório, sysfs, TOCTOU por fd,
   lock) vs S-01/S-02 (não implementado; testes aceitam serial vazio e
   removível/live).
3. Seção 3.2/6.3 (O_NOFOLLOW em `/target`) vs S-04/S-05 (fstab/swapfile
   seguem symlink).
4. Seção 2.3/AT-20 (`/usr/bin/pkexec` + argv fixo) vs S-06 (PATH/env
   override na UI).
5. Seção 3.3/AT-14 (UI compara hash e cancela) vs S-07 (não compara).
6. Seção 7.1 (cancelamento não interrompe pós-commit; fechar antes do commit
   envia Cancel) vs S-09/S-10 (EOF ignorado; `unsquashfs` morto).
7. Seção 5 (comandos absolutos/allowlist, `env_clear`, timeout, saída
   limitada) vs S-03 (Path/env herdado, módulos fora do helper, sem timeout).
8. Seção 8/checklist (proibido `purge`; não remover `roseus-setup`) vs
   S-11 (`purge` e `roseus-setup` na allowlist; docs do metapacote
   justificam o contrário).
9. Seção 1.5/3.2 (origem live validada) vs S-13 (`exists`/`metadata`).
10. `README-SECURITY.md` promete re-probe/TOCTOU/limites ainda ausentes.

## Observações de artefato/limitações

- No snapshot auditado, `overlay/packages.chroot/roseus-setup_0.5.1_amd64.deb`
  não existe (os demais `.deb` estão presentes); a verificação de
  permissões do pacote final foi feita pelo `scripts/build-setup-deb.sh`,
  não sobre o artefato pronto. Se a Onda 3 gerar o pacote em seguida, repetir
  `dpkg-deb -c` para confirmar modos.
- Não foram executados `cargo test`, `make`, `lb` ou QEMU por restrição da
  tarefa/máquina; os achados são por inspeção estática e comandos leves
  permitidos (`bash -n`, `sh -n`, `rg`, leitura de arquivos). Algumas
  verificações de runtime (pkexec/polkit, comportamento real de
  `apt-get purge`, permounts) precisam de teste de integração/CI após as
  correções.
- Riscos residuais aceitos pelo modelo de ameaças: atacante físico/firmware,
  live medium/pacotes Debian comprometidos na origem, UI comprometida que
  autentique um plano forjado (mitigado somente após corrigir S-01/S-02/
  S-12/S-13), zeroização best-effort em Rust, ausência de Secure Boot
  próprio, e cópia de perfis NetworkManager do live para o alvo (dados de
  conectividade do live ficam em `/target` 0600; confirmar se isso é
  intencional na política de privacidade).
