# ADRs — instalador Roseus (`roseus-setup`)

Status: aceito para a branch `feat/instalador-roseus` (Onda 0). Este documento
registra as decisões de arquitetura do instalador próprio que substitui o
Calamares. A fonte de verdade para tipos, protocolo e layout continua sendo
[`CONTRACT.md`](CONTRACT.md); a matriz de testes de paridade está em
[`PARITY.md`](PARITY.md).

Versão de referência: `VERSION` = 0.7.0 (Debian 13 trixie, amd64, Cinnamon).

## ADR-001 — Privilégio por `pkexec` + stdio (sem D-Bus/zbus)

**Contexto.** O instalador precisa gravar partições, descompactar o squashfs e
mexer no `/target` como root. A interface gráfica não deve rodar como root, e a
imagem live precisa funcionar sem um serviço de sistema próprio nem configuração
extra de barramento.

**Decisão.** A UI roda sem privilégio. Ao iniciar a instalação, ela executa
`pkexec /usr/libexec/roseus-setup-engine --stdio`, envia o plano e as senhas por
stdin em uma linha JSON (`UiMessage::Start`) e lê eventos JSON por linha
(`EngineMessage`) no stdout. Cancelamento é uma linha `UiMessage::Cancel` no
mesmo stdin. Senhas nunca aparecem em argv, ambiente, arquivo temporário ou log.
O caminho de produção é absoluto (`/usr/libexec/roseus-setup-engine`); em
desenvolvimento, `ROSEUS_SETUP_ENGINE` pode apontar outro binário.

**Por que não D-Bus/zbus.** Um serviço D-Bus exigiria dependência `zbus`/D-Bus no
workspace, arquivo de política polkit, ativação de serviço no system bus e mais
uma superfície para depurar na imagem live. O pipe stdio já dá ao `pkexec` o
ciclo de vida exato do processo: a autenticação acontece no clique, o motor é
filho do `pkexec`, herda os descritores e termina junto com a instalação. A
implementação também evita puxar crates com MSRV acima de Rust 1.85. O contrato
chama esse caminho de fallback pkexec via stdio porque ele substitui a via
tradicional de D-Bus; nesta implementação é o único mecanismo suportado.

**Consequências.** O protocolo NDJSON (`setup-ipc`) é versionado
(`PROTOCOL_VERSION = 1`). O primeiro `Start` só é aceito se o plano for válido
(`PLAN_VERSION = 1`) e a linha for um JSON bem formado. A UI precisa tratar
falha de autenticação do pkexec (saída diferente de zero sem
`Finished`/`Error`) como erro visível. Não há autorização granular além do
polkit padrão do `pkexec`; o motor deve conferir o plano e nunca confiar em caminhos vindos
da UI sem validação. O log fica em `/var/log/roseus-setup.log` (root, `0600`)
e é sanitizado contra senhas.

**Alternativas descartadas.** UI inteira como root (risco e treinamento ruim do
usuário); daemon D-Bus sempre ligado (mais superfície e complexidade de
empacotamento); `sudo` no terminal (quebra o fluxo gráfico e a política de
senha).

## ADR-002 — Separação estrita entre UI e motor

**Contexto.** A instalação tem telas GTK4/libadwaita, coleta de dados e
confirmação visual, enquanto a parte destrutiva precisa ser testável, pequena e
sem dependência de GTK.

**Decisão.** O workspace separa:

- `setup-plan`: tipos do `InstallPlan`, validação pura, JSON canônico e hash;
- `setup-ipc`: mensagens NDJSON do protocolo;
- `setup-engine`: motor headless (`roseus-setup-engine`), sem GTK, dono de
  partição, filesystems, LUKS/LVM, descompactação, chroot, boot e pacotes;
- `setup-i18n` e `setup-ui-kit`: catálogo e tema/widgets compartilhados;
- `setup-ui`: aplicativo `roseus-setup`, sem privilégio, com `probe` para
  leitura de discos e `pkexec` apenas no clique de instalar.

O motor expõe `--version`, `--probe` (JSON de discos/firmware/segurança, sem
root) e `--stdio` (execução como root via pkexec). O helper `exec.rs` concentra
a execução de ferramentas do sistema.

**Consequências.** A UI nunca decide sozinha o layout de partições: ela monta um
plano validado e o motor revalida tudo no início. O motor pode ser testado sem
sessão gráfica e sem GTK. Erros do motor chegam como `EngineMessage::Error`
com mensagem curta e detalhe técnico, permitindo à UI mostrar o detalhe e o
botão de copiar log sem expor senhas. Mudar o protocolo exige subir
`PROTOCOL_VERSION` e atualizar os dois lados.

## ADR-003 — Workspace Rust com tipos e dependências congelados

**Contexto.** Os apps Roseus já são Rust/GTK4 (welcome, calculator, monitor/disk),
mas o instalador precisa compartilhar modelo de dados entre UI e motor e ser
compilado em CI, não na máquina de desenvolvimento de 3,6 GB.

**Decisão.** Criar o workspace em `resources/setup/` com os crates
`setup-plan`, `setup-ipc`, `setup-i18n`, `setup-ui-kit`, `setup-engine` e
`setup-ui`. Rust 1.85, edição 2021, `rust-version = "1.85"`. GTK4 0.10.3 com
feature `v4_10` e libadwaita 0.8.1 com `v1_4`, como nos demais apps da distro.
Dependências fixadas onde necessário para não puxar MSRV maior:
`serde = "=1.0.219"`, `serde_json = "=1.0.140"`, `sha2 = "=0.10.8"`. O motor
não depende de GTK; `setup-ui-kit` e `setup-i18n` não puxam crates extras.
Binários finais: `/usr/bin/roseus-setup` e
`/usr/libexec/roseus-setup-engine`, empacotados em
`roseus-setup_<VERSION>_amd64.deb`.

**Consequências.** A compilação e os testes (`cargo test --release`) rodam no
GitHub Actions; workers locais não executam `cargo`, `make`, `lb` nem QEMU.
`Cargo.lock` é versionado quando existir e o build usa `--locked` nesse caso.
Se uma versão fixada não resolver no trixie/Rust 1.85, o ajuste é feito no
script de build e registrado nesta decisão.

## ADR-004 — Modelo de plano, validação e identidade por hash

**Contexto.** O instalador precisa de um contrato único entre a tela de resumo,
o log e o motor, e precisa distinguir discos que aparecem com o mesmo nome
genérico (`/dev/sda`) em máquinas diferentes.

**Decisão.** `InstallPlan` (`setup-plan`) carrega `version = PLAN_VERSION = 1`,
modo (`EraseDisk`, `Alongside`, `Manual`), firmware (`Uefi`/`Bios`),
filesystem, criptografia/LVM, tipo de swap, lista de `PartitionPlan`,
`alongside_resize` opcional, locale/fuso/teclado, hostname, nome completo,
usuário e `root_policy`. Cada `PartitionPlan` diz o papel (`Efi`,
`BiosGrub`, `Boot`, `Root`, `Home`, `Swap`, `Data`), se usa partição
existente (`device: Some`) ou nova (`None`), tamanho, filesystem, ponto de
montagem, criptografia/LVM (apenas root), subvolume btrfs e se deve formatar.
`DiskIdentity` guarda `path`, `size_bytes`, `model` e `serial` para que o
plano identifique o disco físico e não apenas o nome do dispositivo.

`InstallPlan::validate()` valida versão, username, hostname, locale/timezone
não vazios, caminho de disco começando em `/dev/`, exigência de partição EFI em
UEFI, proibição de `device: Some` no modo `EraseDisk`, exigência de
`device: Some` para partições existentes nos modos manuais e soma de tamanhos
contra o disco quando conhecida. `canonical_json()` produz a serialização
estável; `confirmation_hash()` usa `sha2` sobre essa forma canônica e
identifica o plano exibido e confirmado pelo usuário (resumo, log e suporte).
O motor recebe o próprio plano, revalida com as mesmas regras e não aceita
modo/partição incoerente.

**Consequências.** O hash não substitui a validação do motor: ele é a identidade
do que foi mostrado e confirmado, não uma assinatura criptográfica de
autenticidade. Qualquer mudança de campos ou regras exige subir
`PLAN_VERSION` e atualizar UI, IPC e testes. O resumo deve exibir disco,
modelo/serial, modo, o que será apagado, criptografia e usuário antes do
commit.

## ADR-005 — Ferramentas do sistema em vez de reimplementar filesystems/boot

**Contexto.** A imagem já traz as ferramentas Debian usadas pelo Calamares e
pelo `roseus-installer`; reimplementar GPT, LUKS, LVM, mkfs ou GRUB em Rust
seria grande e arriscado.

**Decisão.** O motor chama utilitários do sistema presentes nas dependências:
`lsblk`, `sgdisk`, `sfdisk`, `partprobe`, `udevadm`, `wipefs`,
`mkfs.*`, `mkswap`, `swapon`, `cryptsetup`, `pvcreate`/`vgcreate`/`lvcreate`,
`mount`/`umount`, `blkid`, `unsquashfs`, `chroot`, `chpasswd`,
`useradd`, `locale-gen`, `update-locale`, `update-grub`, `grub-install`,
`update-initramfs`, `apt-get` e `dpkg-query`. O pacote `roseus-setup` declara
em `Depends` as bibliotecas e ferramentas necessárias (`parted`, `gdisk`,
`dosfstools`, `e2fsprogs`, `xfsprogs`, `btrfs-progs`, `f2fs-tools`,
`cryptsetup`, `lvm2`, `squashfs-tools`, `rsync`, `grub-*`, `efibootmgr`,
`os-prober`, além de `pkexec` e bibliotecas GTK/libadwaita).

**Consequências.** O comportamento acompanha o Debian trixie e os pacotes já
presentes na ISO. O motor deve fixar locale `LC_ALL=C` nos subprocessos cujas
saídas são interpretadas, tratar códigos de saída e stderr e nunca depender de
mensagens traduzidas. As chamadas são por argumento, sem shell; o alvo é sempre
montado em `/target`. Ferramentas externas não listadas no contrato (por
exemplo `ntfsresize`) não podem ser pressupostas.

## ADR-006 — Execução sem shell e sem pipes (`Command` com argumentos)

**Contexto.** Paths de disco, hostname, layout de teclado e senhas passam pelo
motor; interpolar texto em `sh -c` abriria injeção de comando e dificultaria a
auditoria.

**Decisão.** Toda execução passa pelo helper `run(cmd, args, stdin: Option<&str>)
-> Result<String, String>` em `exec.rs`, usando `std::process::Command` com
programa e argumentos separados, sem `sh -c` e sem pipeline de shell. Entradas
que precisam ir por stdin (por exemplo `chpasswd`) são passadas via
`stdin`; a saída é capturada como texto e registrada de forma sanitizada.

**Consequências.** Não há interpretação de metacaracteres, glob ou expansão de
variáveis. Senhas não entram em argv, ambiente ou arquivo temporário; nunca são
escritas no log. Se no futuro uma operação exigir pipeline, ela deve ser
quebrada em chamadas explícitas ou resolvida em Rust, não em `sh -c`.

## ADR-007 — Instalação offline a partir do squashfs da mídia live

**Contexto.** A ISO precisa instalar em máquinas sem rede (e a rede do live
pode não estar configurada). O sistema a instalar é exatamente a imagem live
em camadas.

**Decisão.** A origem do sistema é o squashfs da mídia, por padrão
`/run/live/medium/live/filesystem.squashfs` (ou caminho detectado e exposto em
`ProbeResult.live_squashfs`), descompactado com `unsquashfs` em `/target`.
Nenhuma etapa exige rede: `apt-get` no chroot só faz remoções locais
(`update_db: false`, `update_system: false` no equivalente), sem baixar
pacotes, e o instalador não consulta repositórios remotos.

**Consequências.** A instalação herda o que está na ISO, incluindo kernel,
drivers, apps e chaves APT; não há atualização de pacotes durante a instalação.
O remote Flathub já está registrado localmente na imagem. Uma ISO sem o
squashfs ou com caminho divergente deve falhar com `Error` claro, não tentar
baixar nada. A matriz de paridade inclui um caso P0 com a rede desligada.

## ADR-008 — `roseus-installer` continua metapacote e o instalador fica em Recommends

**Contexto.** `roseus-installer` é o agregador do sistema live/instalador e
seu nome não pode mudar. O módulo `packages` do Calamares remove
`calamares` e os pacotes `live-*` do sistema instalado; se esses pacotes
estivessem em `Depends`, o apt removeria o metapacote junto e um
`autoremove` subsequente purgaria kernel, GRUB, `parted` e `cryptsetup`,
deixando a máquina sem boot.

**Decisão.** Manter o nome `roseus-installer` e a divisão atual: pacotes de
sistema/disco/boot/kernel em `Depends`; `calamares` e `live-boot`,
`live-config`, `live-config-systemd`, `live-tools` em `Recommends`. O novo
app `roseus-setup` entra em `Recommends` junto do Calamares até o cutover; na
Onda 3/T5-02 o Calamares sai de `Recommends`, e `roseus-setup` permanece (o
pacote agregador segue instalado no sistema final). A ISO continua recebendo
Recommends porque o live-build usa `--apt-recommends true`.

**Consequências.** Recomendações não satisfeitas são permitidas pelo apt;
remover `calamares`/live-* do alvo não remove `roseus-installer` nem seus
`Depends`. Quem mudar a lista precisa preservar essa separação: se
`--apt-recommends` virar `false`, os pacotes live terão de voltar a uma
package-list explícita para não sumirem da ISO. Verificação P0 na matriz checa
`dpkg-query` do metapacote e dos pacotes críticos após a instalação.

## ADR-009 — Remoção segura dos pacotes live, sem `autoremove` destrutivo

**Contexto.** O alvo não deve herdar `calamares` nem os pacotes que fazem o
sistema instalado se comportar como live, mas a remoção não pode derrubar o
metapacote nem o boot.

**Decisão.** O motor remove apenas a lista explícita de pacotes live do alvo
(`calamares`, `calamares-settings-debian`, `live-boot`,
`live-boot-initramfs-tools`, `live-config`, `live-config-systemd`,
`live-tools`) via `apt-get`/dpkg no chroot, sem executar `autoremove` e sem
remover dependências não listadas. Depois confere com `dpkg-query` que
`roseus-installer`, `linux-image-amd64`, GRUB/shim e as ferramentas de
disco/criptografia continuam instalados; falha na remoção vira erro ou aviso
conforme o pacote, nunca um sucesso silencioso que deixe o sistema sem boot.

**Consequências.** O metapacote permanece instalado com um Recommends a menos,
o que o apt aceita. A limpeza também remove configuração live-only
(`/etc/calamares`, `/usr/share/calamares`), o gatilho de autostart do
`roseus-welcome` em `/etc/xdg/autostart/roseus-welcome.desktop` (sem remover o
pacote `roseus-welcome`, que continua no menu) e artefatos temporários, sem
deletar arquivos pertencentes a pacotes que devem ficar. A remoção é testada
offline e verificada com o alvo inicializado.

## ADR-010 — Secure Boot documentado, não automatizado, com aviso honesto

**Contexto.** A ISO inicia com Secure Boot ligado pela cadeia assinada da Debian
(shim + GRUB assinados), mas o sistema instalado não tem essa garantia: o
`grub-install` só grava a cadeia assinada se os pacotes assinados estiverem no
alvo, o fallback `installEFIFallback` copia o GRUB (não o shim) para
`\EFI\BOOT\BOOTX64.EFI`, e nenhum ISO desta distro foi inicializado em hardware
real. Automatizar MOK exigiria embutir uma chave privada no ISO, permitindo
assinar kernels aceitos pela máquina sem revogação prática.

**Decisão.** Não automatizar Secure Boot no instalador. Seguir
[`docs/SECURE-BOOT.md`](../SECURE-BOOT.md): o caminho recomendado é desativar
o Secure Boot no firmware; a chave própria via MOK é manual e avançada. Em
UEFI com `secure_boot = true`, o resumo da UI mostra aviso explícito de que o
sistema instalado não é suportado/testado com Secure Boot ligado e aponta para
a documentação. O instalador mantém `efiBootloaderId`/prefixo `debian` e
instala a cadeia disponível no alvo (`shim-signed` e
`grub-efi-amd64-signed` estão nas dependências do metapacote), sem prometer
que o boot assinado será validado em toda máquina.

**Consequências.** A paridade cobre o aviso e o boot com Secure Boot desligado
como P0; Secure Boot ligado no sistema instalado fica registrado como limitação
conhecida P1/não suportada. A distro não embute chave privada MOK no ISO. Se
um dia houver suporte automatizado, será chave por instalação, gerada e
confirmada no console, com reassinatura de kernel/módulos e teste de boot em
hardware real antes de virar promessa.

## ADR-011 — Versionamento unificado com `VERSION`

**Contexto.** Distro, metapacotes, apps e instalador precisam concordar sobre a
versão exibida e publicada, e o repositório APT não rebaixa pacotes.

**Decisão.** `VERSION` (hoje `0.7.0`) é a fonte única para a versão do
`roseus-setup`, dos binários `roseus-setup`/`roseus-setup-engine`, do
metapacote `roseus-installer` e do marcador
`/usr/share/roseus-setup/version`. O workspace Cargo usa a mesma versão; o
script `scripts/build-setup-deb.sh` monta o `.deb` determinístico, valida
`--version` dos dois binários contra `VERSION` e gera/consome
`Cargo.lock` conforme exista. `CODENAME` continua separado (nome de release).

**Consequências.** Não existe versão própria do instalador nem `epoch` neste
app. `scripts/verify.sh`, `make release-check` e o empacotamento no CI falham
se a versão divergir. O bump de versão é feito uma vez em `VERSION` e
propagado pelo build; a publicação do repositório APT continua manual
(`scripts/repo-publish.sh`) por decisão do projeto.

## ADR-012 — Calamares permanece até o cutover final (Onda 3 / T5-02)

**Contexto.** O novo instalador precisa de desenvolvimento incremental e de um
fallback de desenvolvimento enquanto a paridade não está fechada. Remover o
Calamares cedo deixaria a ISO sem instalador funcional se houvesse regressão.

**Decisão.** Durante as ondas 0–2, o Calamares continua no repositório e na
configuração (oculto como fallback de desenvolvimento). O atalho
`install-roseus.desktop` passa a apontar para `roseus-setup`, o welcome
detecta `roseus-setup` primeiro e só usa `pkexec calamares` como fallback
enquanto o Calamares existir. `roseus-setup` e `calamares` coexistem em
`Recommends` do `roseus-installer`. A remoção de `/etc/calamares`,
`/usr/share/calamares`, dos pacotes e dos checks/fallbacks do Calamares é o
T5-02, no fim da Onda 3, depois de a matriz P0 estar validada; o
`.github/workflows/build-iso.yml` não é editado pelos workers.

**Consequências.** O repositório mantém dois caminhos temporariamente, mas a
UI e o metapacote já apontam para o instalador novo. O cutover precisa remover
também a duplicata do `.desktop` do overlay, ajustar
`resources/metapackages/roseus-installer/recommends`, `resources/welcome`
e as verificações (`scripts/verify.sh`/`scripts/checks/setup.sh`), e provar
que a ISO final instala sem Calamares e sem pacotes live no alvo.

## Limitações arquiteturais conhecidas

- Somente amd64 e um único disco no plano (`DiskIdentity`); sem RAID, btrfs
  multi-device ou LVM atravessando discos.
- LUKS1 apenas, com criptografia de root; LUKS2/TPM/clevis fora de escopo.
  LUKS+LVM é o layout simplificado de um PV/VG/LV descrito em `PARITY.md`.
- Modo manual trabalha com partições existentes (`device: Some`); criação
  manual avançada de layout livre não é o foco inicial.
- Instalar ao lado de NTFS/Windows detecta e preserva a partição, mas o
  redimensionamento NTFS depende de ferramenta não garantida nas dependências
  atuais; fica como P1/limitação até existir teste com `ntfsresize`.
- Sem rollback após o commit destrutivo de partição/wipefs; cancelamento só é
  seguro antes desse ponto ou em pontos seguros sinalizados pelo motor.
- Secure Boot no sistema instalado não é suportado/testado (ADR-010).
- Senhas permanecem em memória como `String` Rust; o workspace não inclui
  `zeroize` e não promete limpeza garantida da memória do processo.
