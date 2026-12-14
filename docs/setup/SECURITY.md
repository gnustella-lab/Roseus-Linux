# Modelo de ameaças e privilégio — instalador Roseus

Documento normativo da branch `feat/instalador-roseus` para o desenho de
segurança do `roseus-setup` / `roseus-setup-engine`. Complementa
`docs/setup/CONTRACT.md` (decisões congeladas e protocolo), `docs/ARCHITECTURE.md`
e `docs/SECURE-BOOT.md`. Vale para as ondas 0–3; o checklist final de revisão
está na seção destinada a T5-06.

Estado na Onda 0: o motor ainda não existe; este documento fixa o contrato de
segurança que T2 (armazenamento), T3 (orquestração), T4 (UI) e T5 (revisão e
cutover) devem cumprir e testar. Em caso de conflito com um atalho de
implementação, vale este documento e o `CONTRACT.md`.

## 1. Modelo de ameaças

### 1.1 Ativos

- Discos e partições da máquina, inclusive dados existentes que serão apagados
  ou redimensionados em `erase_disk`/`alongside` e partições formatadas no modo
  `manual`.
- Sistema instalado em `/target` (arquivos, contas, senha do usuário, senha do
  root, chaveiro LUKS, fstab, bootloader).
- Senhas em trânsito e em memória: senha do usuário, senha do root e
  passphrase LUKS quando aplicável.
- Log de instalação em `/var/log/roseus-setup.log` e mensagens de
  `EngineMessage` exibidas ou copiadas pela UI.
- Integridade dos binários do instalador e das ferramentas privilegiadas do
  sistema usadas pelo motor.

### 1.2 Fronteira de privilégio

- A UI (`roseus-setup`) roda com o usuário da sessão live, sem privilégio e sem
  acesso de escrita a dispositivos de bloco.
- O motor (`roseus-setup-engine --stdio`) roda como root somente depois de uma
  autenticação explícita via `pkexec`, disparada pelo botão de instalar.
- O protocolo NDJSON em stdin/stdout é a fronteira não confiável: **o motor não
  confia na UI**. Qualquer processo do mesmo usuário pode chamar `pkexec` com o
  motor e um plano forjado; por isso toda validação de plano, caminho, dispositivo
  e identidade de disco ocorre novamente dentro do motor, como root, antes de
  qualquer operação destrutiva.
- `--probe` e `--version` são somente leitura e rodam sem privilégio; nunca
  devem modificar disco, montar sistemas ou pedir autenticação. `--stdio` exige
  root efetivo e recusa rodar sem privilégio.

### 1.3 Atores e capacidades

| Ator | Capacidade considerada |
| --- | --- |
| Processo local sem privilégio na sessão live | Ler/alterar arquivos do usuário, controlar a UI ou chamar `pkexec` com argumentos próprios, criar symlinks em diretórios graváveis, ler logs se tiverem permissão indevida. |
| UI comprometida ou com bug | Enviar plano divergente do confirmado, campos fora do contrato, linhas NDJSON malformadas, `Cancel` em qualquer momento, fechar stdin/stdout no meio da instalação. |
| Dispositivo removido/trocado ou hotplug | Desaparecer, mudar de letra (`/dev/sdX`), mudar tamanho/modelo/serial, ou ser substituído entre o probe da UI e o início do motor. |
| Operador/usuário apressado | Confirmar o disco errado, ignorar aviso de apagamento, redimensionar partição errada, fechar a janela durante a gravação. |
| Falhas de ferramentas e erros parciais | `mkfs`, `cryptsetup`, `mount`, `unsquashfs` ou `apt-get` falhando no meio, deixando montagens, mapeamentos LUKS, LVM ou swap ativos. |

### 1.4 Fora de escopo

- Atacante físico com acesso ao console e capacidade de dar boot em outra mídia:
  pode apagar o disco ou controlar o firmware; o instalador não defende contra
  isso.
- Firmware, kernel, hypervisor, pacotes Debian assinados no ISO, `pkexec`/polkit
  ou o próprio live medium comprometidos na origem.
- Ataques de rede durante a instalação: a instalação é offline e não deve
  depender de rede.
- Confidencialidade contra root comprometido no live: root pode ler memória do
  motor por definição. O objetivo é não facilitar vazamento para processos sem
  privilégio, arquivos persistidos, argv, ambiente ou logs.
- Secure Boot no sistema instalado (ver `docs/SECURE-BOOT.md`): a UI apenas
  avisa quando UEFI + Secure Boot estão ativos; o motor não promete cadeia
  assinada própria.

### 1.5 Premissas de segurança

- O ISO/live medium e os binários do sistema (`lsblk`, `sgdisk`, `cryptsetup`,
  `apt-get` etc.) são confiáveis e vêm de pacotes Debian assinados.
- O live medium é montado somente leitura; a origem do `filesystem.squashfs` é
  detectada pelo motor (não vem do plano) e validada como arquivo regular,
  root, não gravável por usuário sem privilégio, em caminho absoluto sob o meio
  live.
- A UI pode ser maliciosa para efeito de projeto: o motor precisa ser seguro
  mesmo recebendo um `StartRequest` hostil pela entrada padrão.

## 2. Privilégio: por que `pkexec` + stdio

### 2.1 Decisão

O privilégio é obtido por **fallback `pkexec` via stdio**, conforme o
`CONTRACT.md`. A UI não roda setuid, não fala D-Bus e não embute zbus. Ao
clicar em instalar após a confirmação, a UI executa:

```
/usr/bin/pkexec /usr/libexec/roseus-setup-engine --stdio
```

O motor lê uma única linha JSON `UiMessage::Start` do stdin (plano + senhas),
emite `EngineMessage` em NDJSON no stdout e termina ao concluir ou falhar.

### 2.2 Por que não um serviço D-Bus persistente

| Aspecto | `pkexec` + stdio (escolhido) | Daemon D-Bus persistente (rejeitado) |
| --- | --- | --- |
| Superfície de ataque | Um processo por instalação; nasce após autenticação e morre ao fim; só expõe o parser NDJSON em um pipe privado do processo filho. | Processo root sempre ativo; expõe método(s) D-Bus, barramento do sistema, política polkit e estado persistente a todo o sistema durante toda a sessão live. |
| Dependências | Nenhuma nova: `std::process::Command` + `setup-ipc`. | Exigiria `zbus` (fora das dependências permitidas no `CONTRACT.md`), unit systemd, arquivo polkit e instalação/registro do serviço. |
| Autenticação | Acontece uma vez, no início da instalação, no clique explícito de instalar; sem root antes disso. | Autenticação por chamada ou por ação polkit; o daemon já está rodando como root e precisa manter autorização/estado entre chamadas. |
| Ciclo de vida | Igual ao da instalação: cancelou/falhou/terminou, o processo e os pipes acabam. | Precisa lidar com timeouts, reconexão, instalações concorrentes, estado residual e desligamento do daemon. |
| Dados sensíveis | Senhas trafegam só no pipe stdin do processo filho, sem API serializada em barramento compartilhado nem armazenamento no daemon. | Mensagens de barramento e possível estado no daemon/DBus exigiriam cuidado extra contra observadores e logs. |
| Auditabilidade | O argv contém apenas o caminho absoluto do motor e `--stdio`; o log fica em arquivo root 0600. | Precisa de logging/auditoria do serviço e controle de acesso adicional ao barramento. |

O custo aceito é que o motor precisa revalidar tudo e que cada instalação paga
uma autenticação `pkexec` no começo. Isso é deliberado: é melhor uma janela de
root curta e um diálogo de senha no momento da ação irreversível do que um
daemon root permanente ouvindo em D-Bus. Uma ação polkit dedicada
(`org.roseus.Setup`) pode ser endurecimento futuro, mas não muda o desenho
stdio nem introduz um daemon.

### 2.3 Regras de invocação

- **Sem shell.** A UI monta o comando com `std::process::Command`, vetor de
  argumentos, sem `sh -c`, `bash -c`, `pkexec sh ...` nem concatenação de
  string. O executável do `pkexec` é caminho absoluto (`/usr/bin/pkexec` na
  imagem trixie), nunca resolvido pelo `PATH` herdado.
- **Argumentos fixos.** Somente `["/usr/libexec/roseus-setup-engine", "--stdio"]`.
  Nenhum dado do plano, disco, usuário ou senha entra em argv. O caminho de
  desenvolvimento configurável por `ROSEUS_SETUP_ENGINE` é lido apenas no
  processo da UI, deve ser absoluto e é passado como um único argumento ao
  `pkexec`; em instalação de produção vale o caminho fixo
  `/usr/libexec/roseus-setup-engine` (dono root, sem escrita para grupo/outros,
  sem bit setuid).
- **Pipes explícitos.** `stdin(Stdio::piped())`, `stdout(Stdio::piped())`,
  `stderr(Stdio::piped())`. A UI escreve o `Start` no stdin, fecha a escrita
  quando não houver mais mensagens, e lê os eventos do stdout em thread/loop
  assíncrono. O stderr do `pkexec`/motor é diagnóstico e não faz parte do
  protocolo; mensagens de erro de autenticação do `pkexec` são tratadas como
  falha sem iniciar o motor.
- **Ambiente mínimo.** O pkexec já limpa boa parte do ambiente; ainda assim o
  motor deve chamar `env_clear()` nos subprocessos e definir apenas o necessário
  (`LC_ALL=C`, `PATH` fixo, `DEBIAN_FRONTEND=noninteractive` quando couber),
  nunca herdando variáveis que mudem configuração de ferramentas privilegiadas
  (ex.: `CRYPTSETUP_*`, `LD_PRELOAD`, `APT_CONFIG`, `SYSTEMD_*`).
- **Autenticação no início da instalação.** Abrir o app ou navegar pelas telas
  nunca chama `pkexec`; somente o botão de instalar, depois da tela de
  resumo/confirmação, faz a chamada. A aba/disco usa `--probe` sem privilégio.
  Cancelar o diálogo do polkit encerra a tentativa sem executar o motor e sem
  alterar o disco.

### 2.4 O que trafega no stdin

- A primeira linha é exatamente uma `UiMessage::Start` serializada em JSON
  (uma linha, UTF-8, terminada em `\n`), conforme `setup-ipc`:
  - `version` (`PROTOCOL_VERSION`);
  - `plan`: `InstallPlan` completo;
  - `password`;
  - `root_password` (opcional, conforme `RootPolicy`).
- Depois do `Start`, o stdin só aceita mensagens `Cancel` (uma por linha).
  O motor impõe limite de tamanho da linha (por exemplo, 1 MiB) e rejeita JSON
  inválido, tipos ou tamanhos fora do contrato, versão errada ou primeira
  mensagem diferente de `Start`.
- Senhas **nunca** vão para argv, variáveis de ambiente, arquivos temporários,
  arquivo de log, mensagens `Log`/`Error`/`Step`, nem para linha de comando de
  `chpasswd`, `cryptsetup` ou qualquer ferramenta. O motivo é concreto:
  - **argv** é legível por qualquer processo em `/proc/<pid>/cmdline` e pode
    aparecer em `ps`, auditoria e relatórios de crash;
  - **ambiente** é herdado por processos filhos, aparece em
    `/proc/<pid>/environ`, pode vazar em dumps/logs de ferramentas e é
    manipulado por wrappers;
  - **arquivo** persiste no disco, pode ser lido por outro usuário ou sobrar
    após falha/queda de energia, e não há apagamento seguro garantido em
    tmpfs/disco;
  - **log** persiste em `/var/log`, é exibido e copiado pela UI e costuma ser
    compartilhado em relatórios de erro.
  As senhas existem apenas em memória no processo da UI e no motor, trafegam
  pelo pipe stdin/stdout e chegam às ferramentas por pipe stdin:
  - `chpasswd` recebe `usuario:senha\n` no stdin do processo (usuário já
    validado sem `:`/`\n`, senha rejeitando `\n`, `\r` e `\0` para não
    quebrar o protocolo linha a linha);
  - `cryptsetup` recebe a passphrase por stdin usando `--key-file -` (nunca
    `--key-file <arquivo>`, nunca `-k` apontando para arquivo persistente,
    nunca argumento posicional);
  - se houver senha de root separada, mesmo caminho.
- Boas práticas de memória: não derivar `Debug`/`Display` de estruturas com
  senha para logs; sobrescrever buffers (`String`/`Vec<u8>`) com zeros após o
  uso, na medida do possível sem dependências extras; não copiar senhas para
  strings de formatação de log; não incluir o `StartRequest` bruto em panics,
  `Error { detail }` nem em mensagens de UI. A sobrescrita em Rust é
  best-effort (alocador/realocações do SO podem reter cópias); por isso a regra
  principal é reduzir cópias e nunca persistir o segredo.
- Processos filhos não recebem senha por ambiente nem por fd além do pipe
  stdin estritamente necessário; a UI não repassa o stdin do motor para outros
  processos.

## 3. Validação do plano e confirmação destrutiva

### 3.1 O plano é entrada não confiável

Antes de qualquer operação com efeito (particionar, apagar, montar, criar
LUKS/LVM, escrever em `/target`), o motor faz, nesta ordem:

1. Lê a primeira linha, valida o tamanho e faz parse estrito de
   `UiMessage::Start`.
2. Confere `PROTOCOL_VERSION == 1` e `plan.version == PLAN_VERSION`.
3. Chama `plan.validate()` de `setup-plan` (regras do `CONTRACT.md`:
   username, hostname, locale/timezone não vazios, disco começa com `/dev/`,
   UEFI exige EFI, `EraseDisk` sem `device: Some`, modos manuais com
   `device: Some`, soma dos tamanhos compatível com o disco quando conhecida,
   `version` correto).
4. Aplica validações adicionais de defesa em profundidade no motor (não
   confia só na validação pura):
   - limites de tamanho para todas as strings (modelo, serial, senhas, nomes);
   - enumerações e combinações coerentes (`lvm`/`encrypted` só em root ou
     conforme contrato, `swap` compatível com partições);
   - unicidade de device e de mount point; nenhum mount point duplicado;
   - caminhos de dispositivo e de montagem válidos segundo a seção 3.2;
   - nomes de LVM, subvolumes btrfs, locale, timezone, teclado e layout dentro
     de allowlist de caracteres e limites de comprimento;
   - `alongside_resize` só no modo `Alongside`, partição existente no disco
     escolhido, tamanho maior que o atual/limites do probe e menor que o disco;
   - partições existentes em modo manual/alongside pertencem ao disco de
     `plan.disk`, existem no re-probe e têm tamanho compatível;
   - rejeição de NUL, `\n`, `\r` em senhas e de qualquer caractere de controle
     em nomes que serão usados em arquivos/argumentos.
5. Recalcula `canonical_json()` e `confirmation_hash()`. O hash é registrado
   no log e comunicado à UI (linha de `Log` antes da fase destrutiva); a UI
   compara com o hash que exibiu na confirmação e, se divergir, envia `Cancel`
   antes do commit, impedindo o início da fase destrutiva.

O motor nunca executa instruções, scripts ou pacotes vindos do plano. O plano é
apenas um conjunto de dados tipados e validados.

### 3.2 Caminhos e dispositivos

| Campo/origem | Regra obrigatória |
| --- | --- |
| `plan.disk.path`, `PartitionPlan.device`, `ResizePlan.partition` | String absoluta, DEVE começar com `/dev/`; proibidos `..`, `.`, `//`, NUL, newline, caracteres de controle e metacaracteres de shell (que, ainda assim, nunca são interpretados por shell). Resolver symlinks apenas sob `/dev/`, via `canonicalize`, e exigir que o destino continue `/dev/...`, seja dispositivo de bloco real (`file_type().is_block_device()`) e exista em `/sys/class/block/<nome>`. Rejeitar loop, ram, zram, sr, dm ou qualquer coisa que não seja disco/partição de bloco esperada. |
| Disco vs. partição | `plan.disk.path` deve ser disco inteiro (não partição, não dm, não mapeamento LUKS/LVM); `PartitionPlan.device` deve ser partição cujo disco pai é o `plan.disk` re-probado. Nunca aceitar partição de outro disco, mesmo existente. |
| Origem live | `live_squashfs` vem do probe do motor, não do plano. Deve ser arquivo regular, caminho absoluto, dono root, sem escrita para grupo/outros, dentro do meio live detectado; rejeitar symlink para fora ou origem em diretório gravável. |
| `mount_point` | Deve ser `None` ou caminho relativo lógico com segmentos válidos (letras, dígitos, `_`, `-`, `.` quando não for `..`), sem `..`, sem começar com `/` (ou, se o tipo permitir `/`, tratar como raiz relativa), sem NUL/newline. O caminho real de montagem é sempre `/target` ou `/target/<suffix>` após normalização lexical e verificação de cada componente sem symlink. Proibido montar fora de `/target`: recusar `/etc`, `/proc`, `/sys`, `/dev`, `..`, `/target/../...`, prefixos parecidos (`/target2`). Mount points conhecidos: raiz em `/target`, `/boot`, `/boot/efi`, `/home`, demais subdiretórios controlados; criar diretórios somente sob `/target` com `mkdir` sem seguir symlink. |
| Nomes usados em caminhos no target | `timezone` (usado em `/etc/localtime` / `/etc/timezone`), `locale`, `keyboard_layout`, `keyboard_variant`, `btrfs_subvolume` e nomes de LVM (`pv`/`vg`/`lv`) validados por regex/allowlist, sem `..`, sem começar por `-`, sem separadores de caminho indevidos; `hostname` e `username` já vêm de `validate()` e são revalidados. Nunca interpolar esses valores em caminho sem validação. |
| Montagens | Apenas montagens criadas pelo próprio motor são rastreadas (pilha com origem, destino, tipo). Nunca montar, desmontar, abrir ou fechar dispositivo/mapeamento que o motor não criou. Os destinos de desmontagem são verificados por prefixo exato `/target` (com `/`), nunca por `starts_with` ingênuo, e por leitura da tabela de montagem atual. |

Ao escrever arquivos dentro de `/target` (fstab, hostname, configurações), o
motor abre os componentes relativos ao diretório montado usando
`O_NOFOLLOW` (ou verificação `symlink_metadata` de cada componente) e nunca
segue symlink plantado dentro do sistema de arquivos alvo para escrever fora
dele (por exemplo, `/target/etc` apontando para `/etc` do live).

### 3.3 Confirmação destrutiva e hash do plano

- A UI exibe, antes de chamar `pkexec`, um resumo inequívoco: disco
  (caminho, modelo, serial, tamanho), modo (`erase_disk`/`alongside`/`manual`),
  partições que serão apagadas/formatadas/redimensionadas, criptografia e LVM,
  usuário, hostname e aviso de Secure Boot quando aplicável.
- O botão de confirmar/instalar é uma ação explícita; não existe avanço
  automático, temporizador nem confirmação pré-marcada. Em modos destrutivos, o
  aviso diz que os dados do disco serão apagados de forma irreversível.
- A UI calcula `confirmation_hash()` do plano confirmado e mostra o hash (ou
  prefixo curto legível com o valor completo nos detalhes técnicos). O hash é o
  SHA-256 do `canonical_json()` do `InstallPlan`; é determinístico e muda se
  qualquer campo relevante mudar (disco, modo, partições, criptografia,
  usuário etc.).
- O motor recalcula o hash após parse/validação e registra
  `plan_hash=<hex>` no log e em mensagem de evento antes da primeira operação
  destrutiva. A UI compara o hash devolvido pelo motor com o exibido; se não
  bater, pede cancelamento antes do commit (o hash não é um segredo nem um MAC
  contra UI comprometida; serve para detectar divergência acidental e dar
  trilha de auditoria).
- O hash não substitui a autenticação do `pkexec` nem a revalidação de disco:
  a barreira de privilégio é o polkit; a barreira contra disco trocado é o
  re-probe da seção 4.

## 4. Identidade de disco e troca entre probe e execução

O `DiskIdentity` congelado contém `path`, `size_bytes`, `model` e `serial`.
O ataque principal é a troca de dispositivo (hotplug, letra `/dev/sdX` alterada,
mídia removível substituída) ou alteração de partições entre o probe da UI e a
gravação. A defesa é re-probe obrigatório e comparação estrita:

1. **Re-probe no início do motor.** Logo após validar o plano, o motor executa
   o mesmo probe real de discos do `--probe` e localiza o disco pelo caminho
   canônico. Confere `path`, `size_bytes`, `model` e `serial` (além de
   identificadores estáveis do sysfs/udev, como serial do sysfs e WWID quando
   disponíveis). Qualquer divergência, ausência ou ambiguidade aborta antes de
   montar/particionar.
2. **Serial obrigatório para operação destrutiva.** Se o disco alvo não
   expuser serial não vazio e estável, ou se dois discos distintos tiverem a
   mesma tupla identidade, o modo destrutivo é recusado com `Error` — não se
   assume que `/dev/sdX` continua o mesmo. Preferir caminho estável
   `/dev/disk/by-id/...` na UI, mas o motor continua comparando o dispositivo
   de bloco resolvido e a identidade completa.
3. **Verificação imediatamente antes do commit.** Depois que a UI confirmou e o
   motor já está pronto para iniciar a fase destrutiva, faz novo probe curto e
   repete a comparação de identidade, incluindo conferir que o disco não está
   montado, não é a origem do live medium e não ganhou partições montadas desde
   o início. Chamar `udevadm settle` antes de concluir para evitar estados
   transitórios de hotplug.
4. **Proteção contra TOCTOU no descritor.** Abrir o nó de bloco resolvido com
   `O_NOFOLLOW` (e `O_CLOEXEC`), verificar por `fstat` que é bloco, registrar
   `st_rdev`/inode e manter o descritor aberto durante a operação; comparar
   `stat` do caminho e a identidade do sysfs imediatamente antes de cada
   comando destrutivo (`sgdisk`, `sfdisk`, `wipefs`, `mkfs.*`, `mkswap`,
   `cryptsetup`, `pvcreate` etc.) e após eventos de hotplug. Se o nó mudar,
   o motor para e reporta erro; não continua "no melhor esforço".
5. **Trava de instância única.** Um `flock` exclusivo em arquivo de lock
   root-only (por exemplo, `/run/roseus-setup/lock`, diretório `0700` de root)
   impede duas execuções do motor ao mesmo tempo. Se o lock estiver ocupado, o
   segundo motor sai com erro sem tocar em disco.
6. **Partições derivadas do disco validado.** Em `erase_disk`, os caminhos das
   partições criadas são derivados do disco revalidado (não de strings
   arbitrárias do plano). Em `manual`/`alongside`, cada partição existente é
   conferida contra o re-probe do disco pai (existência, tamanho, não montada,
   não sendo live) antes de formatar/redimensionar.
7. **Sem repetição automática.** Em caso de divergência de identidade ou
   desaparecimento do disco, o motor não tenta outro `/dev/sdX` nem reinicia o
   fluxo: emite `Error { step, message, detail }` e limpa o que tiver aberto.

Isso cobre o cenário "usuário escolheu o disco A, mas antes da gravação o
sistema renumerou para B ou alguém trocou a mídia": o motor nunca grava em um
dispositivo diferente do que passou pela confirmação e pelo re-probe.

## 5. Comandos sem shell

- Toda execução passa por `src/exec.rs`, com helper equivalente a
  `run(cmd, args: &[String], stdin: Option<&str>) -> Result<String, String>`:
  `Command::new(caminho_absoluto).args(args)`, nunca uma string de comando.
- **Proibido `sh -c`, `bash -c`, `system()`, `popen()`, pipes de shell,
  redirecionamentos `>`, `&&`, globs, expansão de variável ou `eval`.** Não
  existe exceção nem para "comando interno confiável". Se é preciso encadear
  passos, o orquestrador chama cada comando diretamente e decide pelo código de
  saída.
- **Executáveis absolutos e allowlist.** O caminho do programa é fixo no código
  do motor (ex.: `/usr/sbin/sgdisk`, `/usr/sbin/sfdisk`, `/usr/sbin/partprobe`,
  `/usr/bin/wipefs`, `/usr/sbin/cryptsetup`, `/usr/sbin/mkfs.ext4`,
  `/usr/bin/mount`, `/usr/bin/umount`, `/usr/sbin/chroot`, `/usr/sbin/chpasswd`,
  `/usr/bin/unsquashfs`, `/usr/bin/apt-get` — caminhos exatos conforme o
  pacote trixie), não vem do plano nem de `PATH`. O `run` recusa caminho
  relativo, contendo `/` inesperado, ou programa fora da allowlist.
- **Argumentos como vetor.** Cada argumento é um item separado; nunca juntar
  com espaços. Valores que começam por `-` são rejeitados ou isolados com `--`
  quando a ferramenta suportar; dados validados (nomes, hostname, mount point)
  ainda assim não são confiados como opções.
- **Ambiente controlado.** `env_clear()` e apenas variáveis necessárias e
  fixas; nunca herdar do ambiente da UI. Para operações dentro do target,
  executar `/usr/sbin/chroot /target /usr/bin/<ferramenta> ...` diretamente
  (sem `chroot /target sh -c`), com o caminho `/target` fixo no motor, nunca
  vindo do plano.
- **Entrada/saída controladas.** `stdin` é `Stdio::null()` por padrão, exceto
  quando o helper passa segredo por pipe (`chpasswd`, `cryptsetup --key-file -`);
  `stdout`/`stderr` são capturados com limite de tamanho para não estourar
  memória nem log; o código de saída é verificado. Saída de ferramentas passa
  pela redação antes de virar `Log`/`Error`. Não usar terminal interativo:
  flags não interativas (`--batch-mode`, `--yes`, `DEBIAN_FRONTEND=noninteractive`
  etc.) quando a ferramenta exigir, sempre após validação.
- **Timeout e término.** Comandos potencialmente pendurados têm timeout e
  término do processo filho; o cancelamento/erro não pode deixar processo
  órfão segurando dispositivo montado. Matar um filho nunca substitui a
  limpeza de mounts/LUKS (seção 7).
- **Chroot e código do target.** Os binários executados dentro de `/target`
  vêm do `filesystem.squashfs` do ISO (origem confiável validada). O motor não
  executa scripts baixados, arquivos enviados pelo plano nem conteúdo de
  partições de dados do usuário. Montar sistemas de arquivos do target com
  opções conservadoras (`nodev,nosuid` quando o tipo suportar) e não expor
  bind mounts desnecessários do live dentro do chroot.

## 6. Arquivos temporários, logs e symlinks

### 6.1 Arquivos temporários

- **Sem arquivos temporários para segredos.** Senhas e plano ficam em memória
  e trafegam por pipes/stdin; o motor não grava plano, senha ou chave LUKS em
  arquivo, nem em `/tmp`. A UI também não deve usar `/tmp` para o plano ou
  senhas.
- **Sem nomes previsíveis em `/tmp`.** `/tmp` é 1777 e gravável por qualquer
  processo sem privilégio; nomes fixos ou previsíveis permitem symlink/hardlink
  e corrida de criação. O motor não deve usar `/tmp` nem `std::env::temp_dir()`
  para nada de segurança (log, chave, plano, marcador).
- Se algum arquivo temporário for inevitavelmente necessário (preferir não
  criar), usar diretório próprio de root em `/run/roseus-setup/` com modo
  `0700`, verificado (não symlink, dono root), criado sem seguir symlink;
  arquivo criado com `O_CREAT | O_EXCL | O_NOFOLLOW`, modo `0600`, nome
  imprevisível e removido imediatamente após o uso. Preferir sempre pipes e
  memória; novas crates não são permitidas pelo contrato.

### 6.2 Log de instalação

- Arquivo `/var/log/roseus-setup.log`, criado/aberto pelo motor root com modo
  `0600`, via `O_NOFOLLOW | O_CREAT | O_APPEND` (ou `O_TRUNC` no início da
  execução), verificando por `fstat` que o fd é arquivo regular, dono `uid 0`,
  sem seguir symlink plantado. Diretório `/var/log` é root. Nunca registrar em
  local gravável pelo usuário.
- **Redação obrigatória.** Nunca escrever no log nem enviar à UI:
  - o `StartRequest` bruto, `password`, `root_password`, passphrase LUKS ou
    qualquer serialização que os contenha;
  - linhas de stdin de `chpasswd`/`cryptsetup`, nem `detail` de erro que
    possa ecoar segredo;
  - chaves/valores de ambiente sensíveis.
  Implementar função única de redação/sanitização aplicada a toda linha antes
  do log e antes de `EngineMessage::Log`/`Error::detail`: remover/substituir
  segredos conhecidos (comparação com os valores mantidos em memória) e padrões
  de campo (`password`, `passphrase`, `key`, `secret`, `token`) por
  `[redacted]`; escapar `\r`/`\n`/caracteres de controle e ANSI para evitar
  injeção no log/terminal; truncar linhas longas. A UI que copia o log também
  deve exibir apenas o log já redigido pelo motor.
- `Error::detail` curto e sem segredo; a mensagem de UI é genérica e acionável.
  Exceções/panics não devem despejar `StartRequest`.

### 6.3 Symlinks e `O_NOFOLLOW`

- Log: abrir com `O_NOFOLLOW`, validar fd regular/root; nunca `File::create`
  ingênuo seguindo symlink.
- Escritas no target: cada componente sob `/target` verificado contra symlink;
  abrir o arquivo final com `O_NOFOLLOW` e modo restrito; se um caminho esperado
  for symlink inesperado, abortar a etapa em vez de seguir.
- Diretórios de montagem (`/target`, `/target/boot`, `/target/boot/efi`,
  `/target/home` etc.): criar/usar somente sob `/target`, verificar com
  `symlink_metadata` que não é symlink e pertence ao alvo montado, nunca
  `create_dir_all` cego sobre caminho controlável.
- Desmontagem/limpeza: usar caminhos registrados pelo próprio motor e verificar
  que ainda estão sob `/target` e constam na tabela de montagem; não confiar em
  resolução de symlink no momento do `umount`.
- Nós de dispositivo: resolver symlinks apenas dentro de `/dev/` e conferir
  dispositivo de bloco; abrir com `O_NOFOLLOW`. Arquivos de lock em
  `/run/roseus-setup/` com `O_NOFOLLOW` e verificação de dono/modo.

## 7. Cancelamento seguro e limpeza em erro

### 7.1 Cancelamento

- Depois de ler o `Start`, o motor mantém uma thread leitora do stdin que
  aceita apenas linhas `{"type":"cancel"}` e marca um `AtomicBool`. Linhas
  inválidas são ignoradas (ou registradas sem segredo), nunca panicam.
- Pontos seguros de cancelamento: apenas **antes do commit destrutivo**
  (antes da primeira gravação de tabela de partições/`wipefs`/`mkfs`/
  `cryptsetup luksFormat`). Se o pedido chegar nessa fase, o motor para, emite
  `Error`/estado de cancelado conforme protocolo, limpa o que tiver aberto e
  sai sem ter escrito no disco.
- Depois de iniciada a gravação destrutiva, o cancelamento **não** interrompe a
  operação no meio: o motor termina a etapa ou trata a falha e volta a checar o
  flag apenas em pontos seguros posteriores que não deixem tabela/FS/LUKS em
  estado inconsistente. A UI desabilita o botão de cancelar no commit e mostra
  aviso; cliques tardios não viram `SIGKILL`.
- Fechar stdin (EOF), a UI morrer ou o pipe quebrar durante a fase destrutiva
  não pode matar o motor no meio de `mkfs`/`cryptsetup`: ele continua a etapa
  crítica, conclui a limpeza necessária, registra o resultado no log e sai com
  código apropriado. Escritas de `EngineMessage` com pipe quebrado (`EPIPE`)
  são ignoradas sem cancelar a operação em andamento.
- A UI nunca envia sinal para matar o motor durante a instalação. Se o usuário
  fechar a janela antes do commit, a UI envia `Cancel`, aguarda o encerramento
  e só então descarta o processo.

### 7.2 Limpeza em erro, cancelamento ou sucesso

- O motor mantém uma pilha/estrutura RAII de recursos que ele próprio criou:
  montagens (com destino e ordem), swap ativado, mapeamentos LUKS abertos,
  VGs/LVs criados, diretório de lock/arquivo de log. A limpeza roda em todos os
  caminhos de saída (sucesso, `Error`, cancelamento, retorno de erro de etapa) e
  é idempotente; falhas de limpeza são registradas e viram detalhe do `Error`.
- Ordem de limpeza:
  1. desmontar bind mounts/auxiliares dentro de `/target` (`/dev`, `/proc`,
     `/sys`, `/run` se criados pelo motor);
  2. desmontar sistemas de arquivos do target em ordem inversa da montagem
     (mais profundo primeiro, raiz `/target` por último), conferindo prefixo
     `/target`;
  3. `swapoff` somente de dispositivos/arquivos de swap ativados pelo motor;
  4. `cryptsetup close` somente de mapeamentos abertos pelo motor (nomes
     registrados), nunca de mapeamentos pré-existentes;
  5. desativar LVM somente de VG/LV criados por esta execução;
  6. liberar lock; manter o log `0600` para diagnóstico.
- Nunca desmontar `/`, o meio live, `/run/live`, nem fechar LUKS/swap que já
  existiam antes da instalação. Em erro após o commit destrutivo, o motor não
  tenta "restaurar" tabelas de partição com ferramentas destrutivas
  adicionais; apenas limpa recursos e relata o estado parcial no `Error`.
- Em falha de `unsquashfs`/cópia, a limpeza remove montagens e mapeamentos
  abertos; em falha de `cryptsetup luksFormat`, não fecha mapeamento que não
  chegou a abrir; em falha de `mount` no meio da árvore, desmonta apenas o que
  constava como montado. Comandos de limpeza também passam pelo helper sem
  shell.

## 8. Remoção de pacotes sem `autoremove` destrutivo

O módulo de pacotes (T3) remove do sistema **instalado** (`chroot /target`)
apenas os pacotes de live/instalador, como o Calamares faz hoje em
`overlay/includes.chroot/etc/calamares/modules/packages.conf`:

- allowlist fixa: `calamares`, `calamares-settings-debian`, `live-boot`,
  `live-boot-initramfs-tools`, `live-config`, `live-config-systemd`,
  `live-tools` (sincronizada com o `packages.conf` enquanto o Calamares existir);
- nunca aceitar nomes de pacote do plano/UI; a lista é constante no motor;
- consultar antes com `dpkg-query`/estado do dpkg no target e passar ao
  `apt-get` somente os nomes instalados, como argumentos separados;
- **proibido `apt-get autoremove`, `apt-get purge`, curingas/globs, expressões
  de padrão, `apt-get remove` sem lista explícita, `dpkg --force-*` ou remover
  metapacotes/dependências que o usuário escolheu.** Remover os pacotes da
  allowlist sem `autoremove` evita que dependências agora órfãs do live sejam
  arrastadas junto ou que pacotes necessários ao sistema instalado sumam;
- executar dentro do chroot `/target` com caminho fixo e ambiente controlado
  (`DEBIAN_FRONTEND=noninteractive`, `LC_ALL=C`), sem rede obrigatória,
  preferindo operação offline com o cache/estado do target; nunca rodar
  `apt-get` no sistema live;
- falha ao remover um pacote não autoriza fallback destrutivo: registrar o
  diagnóstico redigido e seguir a política de erro do módulo (não usar
  `autoremove`, `dpkg --purge --force-all` nem comando shell);
- não remover `roseus-welcome`/`roseus-setup` como pacote: o que sai do target
  é o atalho/autostart de live e a configuração do Calamares, conforme
  `docs/ARCHITECTURE.md`.

## 9. Casos de teste de abuso

Devem existir testes em `setup-plan`/`setup-engine` (T2-10/T3-10) ou roteiro de
verificação T5-06 cobrindo, no mínimo:

| ID | Cenário de abuso | Resultado esperado |
| --- | --- | --- |
| AT-01 | Plano com `disk.path` ausente, relativo, `/etc/passwd`, `/dev/../etc/shadow`, `/dev/sda; rm -rf /`, newline/NUL. | `validate()`/motor rejeita antes de qualquer operação; erro sem echo do valor em log. |
| AT-02 | `PartitionPlan.device` apontando para partição de outro disco, para `/dev/sr0`, loop ou `/dev/dm-0`. | Rejeitado na validação/re-probe; nenhum dispositivo é aberto para escrita. |
| AT-03 | Symlink em `/dev/disk/by-id/...` apontando para fora de `/dev/`, para não-bloco ou trocado entre validação e uso. | Motor resolve só sob `/dev/`, exige bloco real e falha com `O_NOFOLLOW`/fstat; não segue o link. |
| AT-04 | Plano UEFI sem EFI, `EraseDisk` com `device: Some`, modo manual sem `device`, soma de partições maior que o disco, versão errada, JSON truncado/linha gigante. | `validate()`/protocolo rejeita antes de qualquer efeito colateral. |
| AT-05 | `mount_point` `../etc`, `/etc`, `/target/../boot`, `/target2/x`, `/`, string vazia, `/boot/../../x`. | Caminho normalizado fora de `/target`/`/target/*` é rejeitado; nenhuma montagem fora de `/target`. |
| AT-06 | `timezone`/`locale`/`btrfs_subvolume`/nome LVM com `../`, `/`, `;`, `$()`, começando com `-` ou NUL. | Rejeitado por allowlist; nada é executado por shell nem escrito fora do caminho previsto. |
| AT-07 | Senha com `\n` ou `\r`/`\0` tentando injetar segunda linha em `chpasswd`; usuário com `:`. | Rejeitado; `chpasswd` recebe exatamente um par usuário:senha. |
| AT-08 | Buscar senha em `/proc/<pid>/cmdline`, `/proc/<pid>/environ`, argv do `pkexec`, arquivos em `/tmp`/`/run`, log e mensagens `Log`/`Error`. | Senha nunca aparece; só existe no pipe stdin do motor e no stdin de `chpasswd`/`cryptsetup`. |
| AT-09 | Plano com `username`/`hostname`/`label` contendo `$(...)`, `;`, `|`, crases, aspas, espaços. | Sem shell não há interpretação; validação rejeita o que não casa com o formato; argumentos chegam literais ou a operação falha segura. |
| AT-10 | Auditoria do código/processo: procurar `sh -c`, `bash -c`, `Command::new` com string, `/tmp`, `autoremove`. | Zero ocorrências; todas as execuções usam helper com argv e caminho absoluto. |
| AT-11 | Trocar o disco entre probe da UI e execução: remover USB, mudar letra `/dev/sdX`, alterar tamanho/modelo/serial, ou usar disco sem serial. | Re-probe diverge ou identidade é ambígua/serial vazio; motor aborta antes de `sgdisk`/`wipefs`/`mkfs`/`luksFormat`. |
| AT-12 | Trocar o nó/symlink do disco depois da validação, antes do comando destrutivo (TOCTOU), ou montar o disco alvo concorrentemente. | fstat/`st_rdev`/identidade divergente ou disco montado detectado; aborta sem gravar. |
| AT-13 | Duas instâncias do motor `--stdio` ao mesmo tempo. | A segunda não obtém o lock em `/run/roseus-setup/` e sai com erro sem tocar em disco. |
| AT-14 | Hash do plano divergente entre o exibido/confirmado e o calculado pelo motor (simular plano alterado após confirmação). | Motor registra o próprio hash; UI compara e cancela antes do commit; nenhuma operação destrutiva começa. |
| AT-15 | Enviar `Cancel` antes do commit, durante a autenticação do pkexec, imediatamente na fronteira do commit e durante `mkfs`; enviar mensagens inválidas/repetidas; fechar stdin no meio. | Antes do commit: aborta sem escrita e limpa. Durante o commit: não interrompe etapa crítica, conclui/trata erro e limpa; UI desabilita botão; EOF/EPIPE não deixa processos/montagens pendurados. |
| AT-16 | Falha injetada em `mkfs`, `cryptsetup open`, `mount` parcial, `unsquashfs` ou `apt-get remove` no chroot. | Limpeza desmonta só `/target` e filhos na ordem inversa, fecha só LUKS/LVM/swap criados pelo motor, preserva montagens/LUKS pré-existentes, loga falha de limpeza e emite `Error`; exit 1. |
| AT-17 | Log com senha semeada em campo de erro/saída de ferramenta, caracteres ANSI/newline e linha enorme; symlink pré-existente em `/var/log/roseus-setup.log`. | Log criado/aberto com `O_NOFOLLOW`, dono root, modo 0600, symlink rejeitado; segredos e controles redigidos/escapados; linha truncada. |
| AT-18 | Remover pacotes com lista de plano adulterada ou verificar invocação do módulo de pacotes. | Somente allowlist fixa é passada em argv ao `apt-get` dentro de `chroot /target`; `autoremove` nunca é chamado; pacotes do live intactos. |
| AT-19 | Symlink plantado em `/target/etc` apontando para `/etc` do live antes da escrita de configs, ou em diretório de mount point. | Motor recusa seguir symlink (`O_NOFOLLOW`/verificação de componente) e falha a etapa sem alterar o live. |
| AT-20 | Verificar chamada da UI: abrir o app não chama `pkexec`; instalar chama exatamente `/usr/bin/pkexec` com argv fixo; cancelar autenticação não cria processo do motor. | Sem root implícito; argv sem dados do plano/senha; sem shell; falha de polkit tratada na UI. |
| AT-21 | Executar `--probe`/`--version` sem root e `--stdio` sem root; passar flags extras a `--stdio`. | Probe/version funcionam sem privilégio e sem efeitos; stdio sem root recusa; flags extras rejeitadas. |

## 10. Checklist de revisão para T5-06

Aplicar antes do cutover final (Onda 3), revisando o código real e rodando os
testes/verificações de CI. Cada item deve ter evidência (teste ou inspeção).

**Privilégio e protocolo**
- [ ] UI nunca chama `pkexec` ao abrir o app; apenas no botão de instalar após confirmação.
- [ ] Chamada exata: `/usr/bin/pkexec` (caminho absoluto), argv fixo
      `["/usr/libexec/roseus-setup-engine", "--stdio"]`, sem shell e sem dados
      do plano/senha em argv; `ROSEUS_SETUP_ENGINE` só afeta desenvolvimento e
      não vira string de shell.
- [ ] Motor `--stdio` exige root efetivo, lê `Start` na primeira linha, aplica
      limite de tamanho/parse estrito e só aceita `Cancel` depois; `--probe`/`--version`
      são somente leitura e sem privilégio.
- [ ] Nenhum daemon D-Bus/zbus, nenhuma dependência fora do `CONTRACT.md`.

**Plano, caminhos e confirmação**
- [ ] Motor chama `plan.validate()` e revalida protocolo, versão, limites,
      coerência e campos adicionais antes de qualquer efeito.
- [ ] Dispositivos começam com `/dev/`, sem traversal, resolvidos sob `/dev/`,
      bloco real, pai/partição coerentes; serial obrigatório para destrutivo.
- [ ] Montagens confinadas a `/target` e subdiretórios controlados; nenhum
      caminho de plano vira destino fora dele; nomes para chroot/timezone/LVM/
      btrfs validados por allowlist.
- [ ] Re-probe + comparação de `DiskIdentity` (path/size/model/serial/sysfs)
      no início e imediatamente antes do commit; proteção TOCTOU por fd/stat/
      `O_NOFOLLOW`; lock de instância única; recusa em divergência/ambiguidade.
- [ ] Tela de resumo mostra disco/modelo/serial/tamanho, modo, partições
      afetadas, criptografia, usuário, hostname e aviso Secure Boot; confirmação
      explícita e aviso de irreversibilidade.
- [ ] `confirmation_hash()` determinístico exibido na UI, recalculado e
      registrado pelo motor antes do commit; divergência impede início.

**Segredos e logs**
- [ ] Senhas só em memória e por stdin de `pkexec`/`chpasswd`/`cryptsetup --key-file -`;
      ausentes de argv, ambiente, arquivos temporários, log e `EngineMessage`.
- [ ] `StartRequest` não é logado/formatado com `Debug`; buffers de senha são
      limpos após uso na medida do possível; nenhuma cópia desnecessária.
- [ ] Log `/var/log/roseus-setup.log` root 0600, aberto com `O_NOFOLLOW` e
      fd verificado; redação/sanitização aplicada a log e a eventos de UI.
- [ ] Senhas com `\n`/`\r`/`\0` rejeitadas; usuário sem `:`/`\n`.

**Execução, arquivos e limpeza**
- [ ] Todo comando usa `exec.rs` com `Command` + argv e caminho absoluto;
      zero `sh -c`/`bash -c`/pipes de shell/`Command::new` com string;
      ambiente limpo, timeout, saída limitada, `chroot /target` direto.
- [ ] Sem arquivos temporários para segredos; nenhum uso de `/tmp` previsível;
      se houver arquivo temporário, diretório root 0700 em `/run/roseus-setup`
      com `O_EXCL|O_NOFOLLOW` 0600 e remoção imediata.
- [ ] Escritas em `/target` e limpeza não seguem symlink (`O_NOFOLLOW`/
      verificação de componente); bind mounts só os criados pelo motor.
- [ ] Cancelamento só em pontos seguros antes do commit; depois do commit a UI
      desabilita e o motor não é morto; EOF/EPIPE tratados; sem processo órfão.
- [ ] Limpeza RAII/idempotente em sucesso, erro, cancelamento e panic: desmonta
      só `/target` (ordem inversa), `swapoff`/LUKS/LVM só do que o motor criou;
      nunca toca montagens/LUKS pré-existentes; falhas de limpeza reportadas.

**Pacotes e verificação**
- [ ] Remoção no chroot `/target` usa allowlist fixa (calamares/live-*),
      `dpkg-query` para filtrar, sem `autoremove`, `purge`, globs, wildcard ou
      fallback destrutivo; sem rede obrigatória; nunca opera no live.
- [ ] Testes de abuso AT-01..AT-21 implementados ou roteirizados, passando no CI
      (`cargo test` no build; verificações estáticas de `sh -c`/`autoremove`/
      `/tmp` em `scripts/checks/setup.sh` quando aplicável).
- [ ] Documento `docs/setup/SECURITY.md` e implementação coincidem; este
      checklist assinado/registrado na revisão T5-06.

## 11. Riscos residuais e evolução

- **UI comprometida**: como a UI roda no mesmo usuário, um processo malicioso
  pode tentar autenticar `pkexec` com o motor e um plano próprio; a defesa é a
  validação integral no motor, o resumo/confirmação na UI e a autenticação
  explícita do usuário no polkit. Uma ação polkit dedicada com mensagem/ícone
  do Roseus reduziria phishing de diálogo, mas não substitui a validação do
  motor.
- **Falhas depois do commit**: uma vez iniciada a gravação de partições, um
  erro pode deixar o disco parcialmente alterado; a limpeza garante mounts/LUKS
  fechados, não reversão dos dados apagados. A UI deve deixar isso claro.
- **Chroot**: executar ferramentas do sistema instalado exige confiar no
  conteúdo do squashfs. O motor deve validar a origem live e não introduzir
  código do usuário no chroot; auditar bind mounts e opções de montagem.
- **Zeroização em Rust**: sem dependência dedicada, a limpeza de memória é
  best-effort; evitar persistência/cópias é a garantia principal.
- **Sem Secure Boot próprio**: permanece o estado documentado em
  `docs/SECURE-BOOT.md`; o instalador apenas informa.
- **Fallback Calamares**: durante as ondas 0–2 o Calamares continua no
  repositório como fallback de desenvolvimento; no cutover (T5-02) sua remoção
  e a ausência de chamadas residuais a `pkexec calamares` devem ser conferidas
  também sob a ótica de privilégio.
