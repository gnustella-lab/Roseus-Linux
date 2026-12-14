# UX do instalador Roseus (`roseus-setup`)

Documento de trabalho da Onda 0 (T1-03) para a branch `feat/instalador-roseus`.
Fonte de verdade dos contratos: [CONTRACT.md](CONTRACT.md). Design pack lido
em [DESIGN.md](DESIGN.md), nos tokens do pack
(`resources/setup/design/tokens.json`/`tokens.css`), nos tokens locais
(`docs/assets/tokens.css` e `resources/welcome/src/theme.rs`) e no Calamares
atual em `overlay/includes.chroot/etc/calamares/`.

Escopo deste documento: inventário de telas, navegação, estados, mapa de campos
para `InstallPlan`/`ProbeResult`, copy deck pt_BR/en_US com chaves estáveis,
tom, avisos de segurança, erros acionáveis, acessibilidade e tamanhos de janela.
T4 (`setup-ui`) e T1-04 (`setup-i18n`) consomem este arquivo; nenhum código é
implementado aqui.

---

## 1. Princípios e regras de tom

### 1.1 Tom

- **Calmo e direto.** Frases curtas, voz ativa, sentence case em títulos e
  botões. O instalador não comemora nem dramatiza.
- **Sem exclamações e sem emoji**, em pt_BR e en_US, inclusive em erros e
  confirmações.
- **Sem promessas falsas.** Não dizer "seguro", "100%", "nunca perde dados",
  "garantido" ou "funciona em qualquer computador". Dizer o que será feito, o
  que pode dar errado e como seguir.
- **Sem culpar a pessoa.** Erro descreve o que aconteceu, o efeito conhecido e
  a próxima ação. Detalhe técnico bruto fica atrás de "Detalhes técnicos".
- **Uma decisão por tela.** Título, uma frase de apoio e o controle principal.
  Ajuda contextual em texto secundário, não em parágrafos longos.
- **Honestidade técnica.** LUKS, EFI, LVM, swap e Secure Boot são explicados
  em linguagem comum na primeira aparição. O estado atual do Secure Boot
  (sistema instalado sem suporte na 0.5.x) é dito sem rodeios.
- **Português brasileiro natural** como padrão do live; en_US equivalente, não
  tradução literal. Verbos no imperativo direto ("Escolha", "Revise") e
  "você" só quando necessário.
- **Dados técnicos** (disco, tamanho, dispositivo, log) em JetBrains Mono; texto
  de interface em Inter. Nada de hex solto fora do tema/tokens do kit.

### 1.2 Regras de escrita

- Título de tela: sentence case, sem ponto final. Botão: verbo no infinitivo ou
  imperativo curto, sem ponto final. Corpo: frase completa com ponto final.
- Evitar "por favor". Evitar jargão sem explicação. Evitar abreviações
  ambíguas; usar GiB/MiB (IEC) e nunca "GB" para tamanho de disco na UI.
- Placeholders sempre entre chaves, com o mesmo nome em pt_BR e en_US
  (`{disk}`, `{size}`, `{percent}`, `{reason}`, `{step}`, `{path}`).
  Nunca concatenar fragmentos traduzíveis; usar a chave inteira com placeholders.
- Pluralização: preferir rótulos neutros ("Partições: {count}") ou chaves
  explícitas `.one`/`.other` quando o número mudar a concordância.
- Cores são suporte, nunca o único sinal: todo estado tem texto e/ou ícone
  acessível.
- Nenhuma senha aparece em copy de log, título de janela, histórico, argv,
  ambiente ou arquivo temporário.

---

## 2. Inventário de telas e navegação

### 2.1 Shell da janela

- Aplicativo `adw::Application` id `org.roseus.Setup`; uma janela principal
  `adw::ApplicationWindow`, título "Instalador do Roseus" / "Roseus Installer".
- Cabeçalho discreto: nome do app, indicador de etapa ("Etapa N de 8") e, quando
  aplicável, botão de fechar. Sem dock, sem pílulas decorativas, sem slideshow.
- Área de conteúdo rolável, coluna única centralizada. Barra inferior fixa com
  ações da tela: **Voltar** à esquerda, ação primária à direita.
- Em telas de escolha, a ação primária é `Continuar` e só habilita quando a
  etapa é válida. Em Resumo é `Instalar Roseus`. Em Instalação não há Voltar.
- Diálogos usam `adw::MessageDialog` (ou equivalente do kit), com foco preso e
  retorno de foco ao elemento anterior ao fechar.

### 2.2 Inventário de telas

| # | id | Título pt_BR | Propósito | Campos/controles | Ações | Notas |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `welcome` | Boas-vindas | Explicar o que será feito, checar requisitos e iniciar | Resumo de requisitos (RAM, disco, backup, energia), estado da checagem, aviso de ambiente ao vivo | `Começar` | Roda `--probe` ao abrir; não altera nada |
| 2 | `locale` | Idioma e região | Definir idioma da UI/sistema, locale, fuso e teclado | Idioma (pt_BR/en_US), locale, fuso com busca, layout, variante, campo de teste de teclado | `Voltar`, `Continuar` | Troca de idioma atualiza a UI na hora e preserva o estado |
| 3 | `disk` | Escolha o disco | Selecionar disco elegível e modo de instalação | Lista de discos com modelo, caminho, tamanho, série, livre, partições; seletor de modo (EraseDisk/Alongside/Manual); aviso destrutivo do modo apagar; controles de alongside (partição/tamanho) ou editor manual | `Atualizar discos`, `Voltar`, `Continuar` | Estados vazio, carregando e erro obrigatórios |
| 4 | `advanced` | Opções avançadas | Ajustar sistema de arquivos, criptografia, LVM e swap | Sistema de arquivos, criptografia (LUKS) com aviso, LVM, tipo de swap, prévia das partições geradas | `Voltar`, `Continuar` | Em modo Manual, campos de PartiçãoPlan ficam no editor da tela Disco |
| 5 | `account` | Conta e computador | Criar usuário principal, hostname, senha e política de root | Nome completo, usuário, hostname, senha, confirmar senha, mostrar/ocultar, força da senha, política de root | `Voltar`, `Continuar` | Senha também é usada pelo LUKS quando criptografia está ativa |
| 6 | `summary` | Revise e confirme | Mostrar exatamente o que será alterado e exigir confirmação | Seções disco/partições, sistema, conta, idioma; avisos destrutivos, Secure Boot, alongside/manual; checkbox de confirmação | `Voltar`, `Instalar Roseus` | Instalar só habilita com plano válido e confirmação marcada |
| 7 | `install` | Instalando o Roseus Linux | Executar o motor via pkexec e mostrar progresso/log | Barra de progresso, etapa atual, lista de etapas, log expansível, cancelar (antes do commit) | `Cancelar instalação` (condicional) | Sem Voltar; fechar janela bloqueado |
| 8 | `finish` / `error` | Instalação concluída / A instalação não foi concluída | Encerrar com sucesso ou explicar falha e próximos passos | Resumo do sucesso + reiniciar; ou erro antes/depois do commit, detalhe técnico, log | `Reiniciar agora`, `Fechar`, `Copiar log`, `Tentar novamente` (só antes do commit), `Voltar ao início` | Falha parcial tem tratamento próprio |

### 2.3 Mapa de navegação

```
[Abertura] -> probe (--probe)
      |
      v
 1 welcome --(Começar)--> 2 locale --> 3 disk --> 4 advanced --> 5 account --> 6 summary
        ^                      |            |             |              |
        |                      +-- Voltar --+-- Voltar ---+-- Voltar ----+
        |
        +--(probe falhou/sem disco)--> estado de erro/vazio na própria tela (ou em disk)

 6 summary --(Instalar Roseus + confirmação + pkexec)--> 7 install
                                                          |
                        +---------------------------------+---------------------------------+
                        |                                 |                                 |
                   (Finished)                         (Error)                      (Cancel antes do commit)
                        v                                 v                                 v
                     8 finish                          8 error                       estado cancelado
```

Regras de navegação:

1. **Linear e reversível antes do commit.** Voltar preserva todos os valores.
   Avançar valida apenas a tela atual; erros aparecem inline e resumidos no
   topo/primeiro campo inválido.
2. **Telas podem ser agrupadas visualmente** por T4 (ex.: opções avançadas como
   seção expansível no Resumo), mas todas as informações e ações acima precisam
   existir e ser alcançáveis por teclado em no máximo 8 etapas.
3. **Trocar idioma** em `locale` re-renderiza toda a UI imediatamente, sem
   reiniciar, mantendo disco, campos e progresso. O valor de `InstallPlan.locale`
   segue o idioma escolhido (`pt_BR.UTF-8` ou `en_US.UTF-8`).
4. **Mudanças que invalidam confirmação:** trocar disco, modo, criptografia,
   LVM, swap ou sistema de arquivos limpa o checkbox do Resumo e invalida o
   botão Instalar até nova confirmação. Trocar apenas idioma/fuso/teclado não
   invalida, mas atualiza a prévia.
5. **Probe** roda em `welcome` ao abrir e pode ser recarregado em `disk`
   (botão Atualizar). Se o probe falhar, a tela Disco mostra erro com
   `Tentar novamente`; não há avanço para Resumo com dados obsoletos.
6. **Fechar a janela** antes do commit pergunta se quer descartar as escolhas
   (nada foi alterado no disco). Durante `install` o fechamento é bloqueado e
   explica que a instalação está em andamento. Depois de sucesso, fechar é
   permitido.
7. **Cancelar instalação** só é oferecido antes do commit. Depois que a
   gravação no disco começa, o botão fica desabilitado com explicação visível e
   acessível (não apenas tooltip). Ver seção 3.6.
8. **Resumo é a única porta para o motor.** A UI só envia `UiMessage::Start`
   com `plan.validate()` OK e `confirmation_hash` estável para o plano exibido.
   Se o plano mudar depois da confirmação, a UI volta ao Resumo.

---

## 3. Estados

### 3.1 Estados globais

| Estado | Quando ocorre | Apresentação | Ações disponíveis | Transição |
| --- | --- | --- | --- | --- |
| Normal | Probe ok, etapa válida | Conteúdo da tela + navegação | Voltar/Continuar conforme tela | Normal |
| Carregando probe | Janela aberta / Atualizar discos | `adw::StatusPage` com spinner e texto "Procurando discos"; tela Disco desabilitada; anúncio acessível de ocupado | Nenhuma durante a carga; fechar antes do commit | Sucesso -> lista; Falha -> erro |
| Erro de probe | Executável ausente, timeout, saída inválida, código != 0 | StatusPage de erro com título, corpo acionável, `Tentar novamente`, detalhes técnicos e `Copiar log` | Tentar novamente, copiar log, fechar | Retry -> carregando |
| Sem disco elegível | `ProbeResult.disks` vazio ou nenhum selecionável | StatusPage vazia com explicação (mídia ao vivo/removível não são destino), `Procurar novamente`; lista de inelegíveis com motivo quando houver | Procurar novamente, fechar | Novo probe |
| Validação pendente | Campo obrigatório vazio/inválido ao sair do campo | Erro inline abaixo do campo, borda/ícone de erro + texto; ação primária desabilitada | Corrigir campo, Voltar | Válido -> normal |
| Confirmação destrutiva | Modo apagar, redimensionar partição ou formatar partição existente | Aviso persistente na tela Disco/Opções e bloco de destaque no Resumo; checkbox obrigatório no Resumo | Marcar confirmação; Voltar | Confirmado -> Instalar habilita |
| Instalação em andamento | Após pkexec + `Started` | Tela Instalação bloqueada; navegação travada; progresso, etapa e log | Cancelar somente antes do commit | Finished -> Fim; Error -> Erro; Cancel -> cancelado |
| Cancelamento pedido | Cancelar antes do commit | Diálogo de confirmação; após confirmar, envia `UiMessage::Cancel`, encerra/aguarda encerramento seguro | Confirmar cancelamento, Continuar instalando | Motor encerra -> tela "Instalação cancelada" |
| Cancelamento bloqueado | Primeira etapa destrutiva já iniciada | Botão Cancelar desabilitado + texto "Não é possível cancelar depois que a gravação no disco começou"; fechar também bloqueado | Nenhuma além de aguardar | Finished/Error |
| Falha parcial | `EngineMessage::Error` depois do início da gravação no disco | Tela Erro com aviso de disco modificado, etapa, detalhe técnico, copiar log; sem "Tentar novamente" ingênuo | Copiar log, Voltar ao início (com aviso), Reiniciar | Nova tentativa exige aceite do risco |
| Sucesso | `EngineMessage::Finished` | Tela Fim com disco instalado, lembrete de mídia e Secure Boot, `Reiniciar agora`, `Fechar` | Reiniciar (com confirmação), Fechar | Fim |
| Cancelado | Cancelamento antes do commit concluído | Confirmação de que o disco não foi alterado; `Fechar` ou `Começar de novo` | Fechar, Começar de novo | Fechar/Reinício do fluxo |

### 3.2 Estados por tela

| Tela | Vazio | Carregando | Erro | Observações de estado |
| --- | --- | --- | --- | --- |
| welcome | Não se aplica; requisitos ausentes viram falha | "Verificando os requisitos..." | RAM < 2 GiB, live não detectado, squashfs ausente, probe falhou | Botão Começar só habilita com probe ok e requisitos atendidos; falha de RAM mostra valor encontrado |
| locale | Busca de fuso sem resultado | Listas carregando na abertura | Lista de idiomas/teclados indisponível | Campo de teste de teclado sempre visível; padrão pt_BR, America/Sao_Paulo, br/abnt2 |
| disk | Sem disco elegível | "Procurando discos" | Falha de probe, falha de disco ocupado | Lista pode mostrar inelegíveis desabilitados com motivo (pequeno, removível, mídia ao vivo) |
| advanced | Nenhum (padrões sempre preenchidos) | Prévia de partições recalculando | Nenhum erro bloqueante; incompatibilidades explicadas inline | Em Manual, prévia aponta para o editor da tela Disco |
| account | Campos vazios ao abrir | Não se aplica | Senha fraca/curta, usuário/hostname inválido, senha não confere | Sugestão de usuário/hostname é editável e para de sobrescrever após edição manual |
| summary | Não se aplica | Recálculo de prévia/hash rápido | Plano inválido (voltar à etapa indicada), confirmação ausente | Aviso Secure Boot aparece quando firmware UEFI e secure_boot true; aviso de apagamento sempre no modo EraseDisk |
| install | Não se aplica | Preparando/autorização pkexec; aguardando `Started` | `Error` com mensagem curta, etapa e detalhe | Percentual da UI é o último `percent` recebido; nunca retrocede visualmente; log acumula `Log` |
| finish | Não se aplica | Não se aplica | Não se aplica | Mostra disco e caminho do log; lembrete de remover mídia |
| error | Não se aplica | Não se aplica | Sempre estado de erro | Distingue "antes do commit" de "falha parcial" (após commit) |

### 3.3 Pré-condições e elegibilidade de disco

A UI considera um disco **elegível** quando:

- `ProbeDisk.removable == false`;
- não contém a mídia ao vivo (nenhuma partição montada sob `/run/live`,
  `/rofs` ou `/cow`, e o disco não é o que hospeda `ProbeResult.live_squashfs`);
- `ProbeDisk.size_bytes >= 12 GiB` (mesmo mínimo do Calamares atual,
  `welcome.conf: requiredStorage: 12`);
- não está montado como sistema em execução no live.

Discos inelegíveis podem aparecer na lista em uma seção/estado desabilitado com
o motivo em texto (pequeno demais, removível, contém a mídia ao vivo). Se nenhum
disco for selecionável, a tela Disco mostra o estado vazio, nunca uma lista
vazia sem explicação. Se o único disco elegível for o de destino padrão, ele já
vem selecionado; havendo mais de um, o primeiro elegível em ordem de caminho vem
selecionado e o foco inicial vai para a lista.

### 3.4 Confirmação destrutiva

- O Resumo sempre exige marcar "Confirmo que entendi o que será alterado no
  disco" antes de habilitar `Instalar Roseus`. A confirmação é específica do
  plano: mudar disco, modo, criptografia, LVM, swap, sistema de arquivos ou
  partições desmarca o checkbox.
- Modo `EraseDisk`: aviso âmbar/vermelho com explicação explícita de que todas
  as partições e arquivos de `{disk}` serão apagados, incluindo sistemas
  operacionais e arquivos pessoais, e que não há como desfazer. O texto lista as
  partições afetadas detectadas no probe (ou diz que não há partições legíveis).
- Modo `Alongside`: aviso de que a partição escolhida será reduzida para o novo
  tamanho, que o sistema atual permanece e que há risco se faltar energia;
  recomenda backup e tomada.
- Modo `Manual`: lista as partições marcadas com `format=true` e avisa que os
  dados delas serão apagados. Partições existentes sem formatar não são apagadas.
- A confirmação destrutiva não substitui o aviso do diálogo de pkexec nem o
  diálogo de cancelamento; são camadas distintas.

### 3.5 Falha parcial e segurança de retry

- A UI acompanha se o motor já entrou em etapa destrutiva (ver 3.6). Se
  `EngineMessage::Error` chegar antes disso, o erro é **pré-commit**: o disco
  não foi alterado; oferecer `Tentar novamente` e `Copiar log`.
- Se o erro chegar depois do início da gravação no disco, o erro é **falha
  parcial**: informar que `{disk}` pode conter uma instalação incompleta, não
  dizer que o disco não foi alterado, oferecer `Copiar log`, `Voltar ao início`
  e `Reiniciar`; não iniciar nova instalação automaticamente. Ao voltar ao
  início, mostrar aviso de que o disco já foi modificado.
- `EngineMessage::Finished` é o único critério de sucesso. Nunca inferir
  sucesso de saída 0 ou de percentual 100 sem `Finished`.

### 3.6 Fronteira de cancelamento e protocolo

O protocolo v1 não tem um evento `commit` explícito. Para não habilitar
cancelamento depois da gravação:

- Antes de invocar `pkexec`, `Cancelar` apenas fecha o fluxo sem motor.
- Enquanto a autorização pkexec está aberta ou o motor ainda não emitiu etapa
  destrutiva, `Cancelar` solicita confirmação e, se confirmado, envia
  `UiMessage::Cancel` (se o motor já estiver rodando) ou fecha a autorização
  pendente antes de o motor iniciar. A UI nunca envia sinal para matar o motor
  durante a instalação; aguarda o encerramento dele.
- A UI trata como **início do commit** a primeira mensagem `EngineMessage::Step`
  cujo `step` seja `partition` ou qualquer etapa destrutiva definida por T3
  (escrever tabela, formatar, criptografar, LVM, copiar sistema). A partir dela,
  `Cancelar` fica desabilitado, o fechamento da janela é bloqueado e o aviso de
  cancelamento indisponível é exibido.
- Coordenação necessária com T3: emitir `Step { step: "partition", ... }` como
  primeira etapa destrutiva (ou documentar em `setup-engine` o identificador
  exato da etapa que marca o commit). Se T3 não puder garantir o identificador
  em v1, a UI deve ser conservadora e desabilitar `Cancelar` já no primeiro
  `Step` recebido após `Started`, exibindo a explicação de que a instalação
  não pode mais ser cancelada. Nunca enviar `Cancel` depois do commit.

---

## 4. Mapa de campos para o contrato

### 4.1 Valores padrão recomendados

| Campo | Padrão | Origem |
| --- | --- | --- |
| idioma da UI | `pt_BR` | Padrão do live; opção `en_US` |
| `locale` | `pt_BR.UTF-8` (en_US -> `en_US.UTF-8`) | `auto/config` e hook de branding |
| `timezone` | `America/Sao_Paulo` | `auto/config`, `locale.conf` do Calamares |
| `keyboard_layout` / `keyboard_variant` | `br` / `abnt2` | `auto/config` e `/etc/default/keyboard` do live |
| `firmware` | `ProbeResult.firmware` | Probe; não editável na UI |
| modo | `EraseDisk` | Calamares `initialPartitioningChoice: none` adaptado para escolha explícita; usuário pode trocar |
| `filesystem` | `Ext4` | Calamares `defaultFileSystemType: ext4` |
| `encrypt` | `false` | Seguro por padrão; ativado explicitamente |
| `lvm` | `false` | Calamares permite, não impõe |
| `swap` | `None` | Calamares `initialSwapChoice: none` |
| `root_policy` | `SameAsUser` | Calamares `setRootPassword: true` + `doReusePassword: true` |
| `partitions` (EraseDisk) | `default_erase_partitions(firmware, filesystem, encrypt, lvm, swap)` | Função obrigatória de `setup-plan`; a UI exibe a prévia retornada, sem duplicar regras de tamanho |
| `version` | `PLAN_VERSION` (1) | Contrato `setup-plan` |
| `alongside_resize` | `None` até o usuário escolher partição/tamanho | Modo Alongside exige `Some(ResizePlan)` |

### 4.2 `ProbeResult` -> UI

| Campo do contrato | Onde aparece | Uso/regra |
| --- | --- | --- |
| `disks: Vec<ProbeDisk>` | Tela Disco; tela Welcome (resumo de espaço) | Filtro de elegibilidade (3.3); seleção define `InstallPlan.disk` |
| `disk.path` | Lista, Resumo | Identificador técnico em JetBrains Mono; passar como `{disk}` nas mensagens |
| `disk.size_bytes` | Lista, Resumo | Formatado em GiB/MiB; base para validação de soma de partições e do mínimo de 12 GiB |
| `disk.model` | Lista, Resumo | Texto; se vazio, mostrar `Sem modelo informado` (chave própria) |
| `disk.serial` | Lista (detalhe) | Texto; se vazio, ocultar a linha |
| `disk.removable` | Lista | Se true, disco inelegível como destino; motivo "Disco removível" |
| `disk.transport` | Lista (detalhe) | Opcional; exibir só se presente |
| `disk.partitions` | Lista, aviso de apagamento, Alongside, Manual | Mostrar dispositivo, tamanho, fstype, mountpoint e label quando existirem |
| `disk.free_bytes` | Lista, Alongside | Base para verificar espaço livre para instalação (mínimo 12 GiB) |
| `firmware` | Resumo; validação UEFI | Copiado para `InstallPlan.firmware`; define exigência de partição EFI |
| `total_ram_mib` | Tela Welcome | Requisito mínimo de 2 GiB (2048 MiB); se menor, bloquear Começar e mostrar valor encontrado |
| `live_squashfs` | Pré-condição de instalação | Se `None`/vazio com `is_live == true`, erro de imagem ausente na Welcome/Disco |
| `is_live` | Pré-condição de instalação | Se false, erro "Ambiente ao vivo não detectado"; não prosseguir para Resumo |
| `secure_boot` | Resumo | Aviso obrigatório quando `firmware == Uefi && secure_boot == true`; também lembrete na tela Fim |

### 4.3 Campos de `InstallPlan` (e `StartRequest`)

| Tela | Controle | Campo(s) do contrato | Tipo/valores | Validação e observações |
| --- | --- | --- | --- | --- |
| (fixo) | — | `version` | `u32` = 1 | Sempre `PLAN_VERSION`; nunca editável; erro de protocolo se divergir |
| Disk | Seletor de modo | `mode` | `InstallMode::{EraseDisk, Alongside, Manual}` | Obrigatório; Alongside só disponível com partição redimensionável/espaço; Manual exige editor válido |
| Disk | Disco selecionado | `disk: DiskIdentity` | `{path, size_bytes, model, serial}` | Copiado do `ProbeDisk` selecionado; nunca aceitar caminho que não comece com `/dev/`; reconstruir do último probe |
| (probe) | — | `firmware` | `Firmware::{Uefi, Bios}` | Copiado de `ProbeResult.firmware`; exibido no Resumo; UEFI exige partição EFI |
| Advanced | Seletor de sistema de arquivos | `filesystem` | `Filesystem::{Ext4, Btrfs, Xfs, F2fs}` | Swap não é opção de sistema de arquivos da raiz; padrão Ext4 |
| Advanced | Interruptor de criptografia | `encrypt` | `bool` | Se true, mostrar aviso de senha sem recuperação; LUKS usa a senha da Conta |
| Advanced | Interruptor LVM | `lvm` | `bool` | Aplica-se só à raiz; mostrar explicação; padrão false |
| Advanced | Seletor de swap | `swap` | `SwapKind::{None, Small, Suspend, File}` | Padrão None; swap em arquivo só faz sentido com raiz gravável; opções avançadas explicam cada uma |
| Disk/Manual, Advanced/Erase, Alongside | Editor/derivado | `partitions: Vec<PartitionPlan>` | Ver 4.4 | EraseDisk: geradas por `default_erase_partitions`, `device: None` obrigatório (validação rejeita `Some`); Manual/Alongside: existentes usam `device: Some(path)`; soma dos tamanhos não excede o disco quando conhecida |
| Disk/Alongside | Partição + tamanho alvo | `alongside_resize: Option<ResizePlan>` | `Some({ partition, new_size_bytes })` ou `None` | Modo Alongside exige `Some`; `partition` deve existir no disco; `new_size_bytes` menor que o atual e espaço liberado + livre >= 12 GiB; mostrar novo tamanho em GiB |
| Locale | Idioma/locale | `locale` | `String` (ex.: `pt_BR.UTF-8`, `en_US.UTF-8`) | Não vazio; idioma da UI `pt_BR`/`en_US`; trocar idioma atualiza a UI e o valor |
| Locale | Busca de fuso | `timezone` | `String` (ex.: `America/Sao_Paulo`) | Não vazio; escolher de lista de fusos do sistema; busca sem resultado mostra estado vazio |
| Locale | Layout | `keyboard_layout` | `String` (ex.: `br`, `us`) | Não vazio; combobox pesquisável; campo de teste atualiza a prévia |
| Locale | Variante | `keyboard_variant` | `String` (ex.: `abnt2`, vazio se não houver) | Deve pertencer às variantes do layout quando a lista estiver disponível; permitido vazio |
| Account | Nome completo | `full_name` | `String` | Obrigatório, não vazio após trim, máximo 128 caracteres; exibido no login |
| Account | Usuário | `username` | `String` | Regex do contrato `^[a-z_][a-z0-9_-]{0,31}$`; proibido `root`; sugestão automática a partir do nome só antes de edição manual |
| Account | Hostname | `hostname` | `String` | Não vazio, RFC-ish: minúsculas, dígitos e hífen, não começa/termina com hífen, <= 63 caracteres; proibido `localhost`; sugestão `{username}-roseus` |
| Account | Política de root | `root_policy` | `RootPolicy::{SameAsUser, Locked}` | Padrão SameAsUser; Locked explica que a administração será via sudo |
| Account | Senha + confirmação | `StartRequest.password` (não vai no plano) | `String` | 8 a 64 caracteres, política Calamares: mínimo 3 classes de caracteres e nenhum caractere repetido mais de 3 vezes; confirmação igual; nunca logar |
| Account | Root (derivado) | `StartRequest.root_password` | `Option<String>` | `SameAsUser` -> `Some(password)`; `Locked` -> `None` (confirmar mapeamento com T1-06/T3 na integração) |
| (protocolo) | — | `StartRequest.version` | `u32` = `PROTOCOL_VERSION` (1) | Fixo; divergência gera erro de protocolo |
| (protocolo) | — | `StartRequest.plan` | `InstallPlan` | Serializado só depois de `plan.validate()` OK; hash de confirmação usado para amarrar o Resumo ao plano enviado |
| Summary | — | `confirmation_hash` | `String` (calculado) | Exibido apenas se útil para diagnóstico; recalculado a cada mudança; comparar antes de enviar |

Observação de integração: `InstallPlan` não possui campo de senha de LUKS.
Quando `encrypt == true`, a senha de criptografia é a mesma `password` do
usuário enviada em `StartRequest`, conforme a UI explica na tela Opções
avançadas e na Conta. Se T1-06/T3 mudarem esse mapeamento, atualizar a copy
`setup.advanced.encrypt.password_note` e `setup.summary.encryption.on`.

### 4.4 `PartitionPlan` por modo e editor manual

| Campo de `PartitionPlan` | EraseDisk | Alongside | Manual |
| --- | --- | --- | --- |
| `role` | Definido por `default_erase_partitions` (Efi quando UEFI, BiosGrub quando BIOS, Boot/Root/Home/Swap conforme opções) | Papéis definidos pela UI/planner para o novo sistema; não alterar partição existente que permanece | Selecionado pela pessoa: Efi, BiosGrub, Boot, Root, Home, Swap, Data |
| `device` | Sempre `None` (criar) | Novo sistema em espaço livre/shrink: `None` para novas; partição existente preservada não recebe plano com `format=true` sem confirmação | Obrigatório `Some(path)` para partição existente; `None` para nova partição em espaço livre |
| `size_mib` | Definido pela função padrão; `None` no último que usa o restante quando aplicável | Calculado pelo redimensionamento e sobra | Editável em MiB ou `None` = usar todo o espaço restante; validar > 0 e soma contra `disk.size_bytes` |
| `filesystem` | `InstallPlan.filesystem` para raiz/dados; EFI/BIOS usam valor coerente (ex.: vfat para EFI) | Idem | Selecionado por partição; `Swap` tem tratamento próprio; EFI normalmente vfat |
| `mount_point` | `/`, `/boot/efi`, `/home` etc. conforme papel | Idem | `/` obrigatório para Root; `/boot/efi` para Efi; não duplicar pontos de montagem |
| `encrypted` | `InstallPlan.encrypt` apenas na raiz | `InstallPlan.encrypt` apenas na raiz | Permitido só na raiz; UI desabilita em outras partições e explica |
| `lvm` | `InstallPlan.lvm` apenas na raiz | Idem | Permitido só na raiz |
| `btrfs_subvolume` | `@`, `@home`, `@cache`, `@log` quando Btrfs; `None` nos demais | Idem | Preenchido automaticamente para Btrfs; campo avançado opcional |
| `format` | `true` para partições novas do sistema | `true` para novas; existentes preservadas `false` | Editável; marcar true em existente exige confirmação destrutiva e aviso de perda de dados |

Regras de validação visíveis na UI (alinhadas ao contrato e a `plan.validate()`):

- Usuário: `^[a-z_][a-z0-9_-]{0,31}$` e diferente de `root`.
- Hostname: RFC-ish, não vazio, sem `localhost`, sem espaços, sem começar ou
  terminar com hífen.
- `locale`, `timezone`, `keyboard_layout`: não vazios; `keyboard_variant`
  pode ser vazio.
- Disco: começa com `/dev/`; `DiskIdentity` sempre igual ao probe atual.
- UEFI exige partição `Efi`.
- EraseDisk não aceita `device: Some` em nenhuma partição.
- Modos manuais exigem `device: Some` para partições existentes.
- Soma dos tamanhos não excede o disco quando conhecida.
- `version == PLAN_VERSION`; `StartRequest.version == PROTOCOL_VERSION`.
- `Alongside` exige `alongside_resize: Some` e espaço resultante >= 12 GiB.
- Criptografia ativa exige senha definida na Conta (política acima).

### 4.5 Mensagens do motor -> UI

| Mensagem | Uso na UI |
| --- | --- |
| `EngineMessage::Started { steps }` | Inicializa lista de etapas (ids para estado, títulos exibidos); transição de "Preparando" para progresso |
| `EngineMessage::Step { step, title, percent, message }` | Atualiza título, mensagem curta, barra/percentual e etapa atual; `step` decide a fronteira de commit (3.6); nunca usar `title`/`message` para senha |
| `EngineMessage::Log { line }` | Anexa ao buffer de log em memória e à área expansível; botão Copiar log copia o texto acumulado (sem senhas) |
| `EngineMessage::Finished { message }` | Mostra mensagem de sucesso (ou copy local se vazia) e vai para Fim; habilita reiniciar/fechar |
| `EngineMessage::Error { step, message, detail }` | Mostra título local de erro, `message` como explicação curta, `step` como contexto, `detail` em "Detalhes técnicos"; decide pré-commit vs falha parcial pela fronteira de commit |
| `UiMessage::Start` | Enviado uma única vez com protocolo 1, plano validado, senha e root_password conforme política; nunca reenviar após iniciado |
| `UiMessage::Cancel` | Enviado só antes do commit após confirmação; nunca depois |

---

## 5. Copy deck pt_BR/en_US

### 5.1 Convenções de chaves

- Prefixo estável `setup.`; estrutura
  `setup.<área>.<tela/elemento>[.<estado>]`. Exemplos: `setup.common.back`,
  `setup.disk.error.body`, `setup.error.probe.missing.title`.
- Chaves são contrato de tradução: renomear só com atualização conjunta de
  `setup-i18n`, `setup-ui` e testes. Preferir reaproveitar chave existente a
  criar sinônimo.
- Placeholders entre `{ }` são idênticos nos dois idiomas. A UI escapa HTML/
  markup; nenhuma string contém markup.
- Códigos de idioma da UI: `pt_BR` e `en_US`. `InstallPlan.locale` usa o
  locale completo (`pt_BR.UTF-8`/`en_US.UTF-8`).
- Strings de título/erro do motor (`EngineMessage.title`, `message`) são
  exibidas como vieram do motor, com o título localizado da UI acima e o
  detalhe técnico no expansor. Chaves locais de fallback cobrem o caso vazio.

### 5.2 Comuns, navegação e janela

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.app.title | Instalador do Roseus | Roseus Installer |
| setup.common.back | Voltar | Back |
| setup.common.next | Continuar | Continue |
| setup.common.cancel | Cancelar | Cancel |
| setup.common.retry | Tentar novamente | Try again |
| setup.common.refresh | Atualizar | Refresh |
| setup.common.close | Fechar | Close |
| setup.common.install | Instalar Roseus | Install Roseus |
| setup.common.copy_log | Copiar log | Copy log |
| setup.common.log_copied | Log copiado | Log copied |
| setup.common.copy_failed | Não foi possível copiar o log. Abra os detalhes e selecione o texto manualmente. | Could not copy the log. Open the details and select the text manually. |
| setup.common.details | Detalhes técnicos | Technical details |
| setup.common.show_details | Mostrar detalhes técnicos | Show technical details |
| setup.common.hide_details | Ocultar detalhes técnicos | Hide technical details |
| setup.common.loading | Carregando | Loading |
| setup.common.required | Obrigatório | Required |
| setup.common.optional | Opcional | Optional |
| setup.common.selected | Selecionado | Selected |
| setup.common.step_of | Etapa {current} de {total} | Step {current} of {total} |
| setup.common.percent | {percent}% | {percent}% |
| setup.common.unknown_error | Erro inesperado | Unexpected error |
| setup.common.no_model | Sem modelo informado | No model reported |
| setup.firmware.uefi | UEFI | UEFI |
| setup.firmware.bios | BIOS (legado) | BIOS (legacy) |
| setup.nav.step.welcome | Boas-vindas | Welcome |
| setup.nav.step.locale | Idioma e região | Language and region |
| setup.nav.step.disk | Disco | Disk |
| setup.nav.step.advanced | Opções avançadas | Advanced options |
| setup.nav.step.account | Conta | Account |
| setup.nav.step.summary | Resumo | Summary |
| setup.nav.step.install | Instalação | Installation |
| setup.nav.step.finish | Conclusão | Finish |
| setup.window.close_confirm.title | Fechar o instalador? | Close the installer? |
| setup.window.close_confirm.body | Nada foi alterado no disco. Você pode fechar agora e instalar depois. | Nothing on the disk has been changed. You can close now and install later. |
| setup.window.close_confirm.discard | Fechar instalador | Close installer |
| setup.window.close_confirm.stay | Continuar instalando | Keep installing |
| setup.window.close_blocked.title | A instalação está em andamento | Installation is in progress |
| setup.window.close_blocked.body | Aguarde a instalação terminar ou use a opção de cancelamento enquanto ela estiver disponível. | Wait for installation to finish or use the cancel option while it is available. |
| setup.window.discard_edits.title | Descartar as escolhas? | Discard your choices? |
| setup.window.discard_edits.body | As configurações desta sessão serão perdidas. Nenhum dado do disco foi alterado. | The settings from this session will be lost. No disk data has been changed. |
| setup.window.discard_edits.confirm | Descartar e fechar | Discard and close |

### 5.3 Boas-vindas

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.welcome.title | Bem-vindo ao Roseus Linux | Welcome to Roseus Linux |
| setup.welcome.subtitle | Vamos preparar a instalação no seu computador. Nada no disco será alterado até você confirmar no resumo. | Let us prepare the installation on your computer. Nothing on the disk will be changed until you confirm on the summary. |
| setup.welcome.offline | A instalação usa os arquivos desta mídia e não precisa de internet. | Installation uses the files on this medium and does not need internet. |
| setup.welcome.requirements.title | O que você precisa | What you need |
| setup.welcome.requirements.disk | Espaço em disco: pelo menos 12 GiB livres no destino. | Disk space: at least 12 GiB free on the destination. |
| setup.welcome.requirements.ram | Memória: pelo menos 2 GiB de RAM. | Memory: at least 2 GiB of RAM. |
| setup.welcome.requirements.backup | Um backup dos arquivos importantes. A instalação pode apagar dados. | A backup of important files. Installation can erase data. |
| setup.welcome.requirements.power | O computador ligado à tomada durante a instalação. | The computer connected to power during installation. |
| setup.welcome.status.checking | Verificando os requisitos... | Checking requirements... |
| setup.welcome.status.ready | O computador atende aos requisitos. | This computer meets the requirements. |
| setup.welcome.status.fail_ram | Memória insuficiente: {found_gib} GiB encontrados, mínimo de 2 GiB. | Not enough memory: {found_gib} GiB found, 2 GiB minimum. |
| setup.welcome.start | Começar | Get started |
| setup.welcome.live_note | Você está executando a mídia ao vivo. O sistema instalado será uma cópia nova. | You are running the live medium. The installed system will be a fresh copy. |
| setup.welcome.disk_summary | Discos encontrados: {count}. Espaço total elegível: {size}. | Disks found: {count}. Total eligible space: {size}. |
| setup.welcome.no_network_note | Não é necessário configurar rede para instalar. | No network setup is required to install. |

### 5.4 Idioma, região e teclado

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.locale.title | Idioma e região | Language and region |
| setup.locale.subtitle | Escolha o idioma da interface e as configurações regionais do sistema instalado. | Choose the interface language and regional settings for the installed system. |
| setup.locale.language.label | Idioma | Language |
| setup.locale.language.hint | Muda os textos do instalador e o idioma padrão do sistema. | Changes the installer text and the default system language. |
| setup.locale.language.pt_br | Português (Brasil) | Portuguese (Brazil) |
| setup.locale.language.en_us | Inglês (Estados Unidos) | English (United States) |
| setup.locale.locale.label | Configuração regional | Locale |
| setup.locale.locale.hint | Define formato de datas, números e moeda. | Sets date, number and currency formats. |
| setup.locale.timezone.label | Fuso horário | Time zone |
| setup.locale.timezone.hint | Usado para o relógio e agendamentos. | Used for the clock and scheduled tasks. |
| setup.locale.timezone.search | Buscar cidade ou região | Search city or region |
| setup.locale.timezone.empty | Nenhum fuso horário encontrado para "{query}". | No time zone found for "{query}". |
| setup.locale.keyboard.layout | Layout do teclado | Keyboard layout |
| setup.locale.keyboard.variant | Variante do teclado | Keyboard variant |
| setup.locale.keyboard.variant.none | Padrão | Default |
| setup.locale.keyboard.test.label | Testar teclado | Test keyboard |
| setup.locale.keyboard.test.placeholder | Digite aqui para testar | Type here to test |
| setup.locale.keyboard.test.hint | Se os caracteres não corresponderem às teclas, ajuste o layout ou a variante. | If characters do not match the keys, adjust the layout or variant. |
| setup.locale.summary | Idioma {language}, fuso {timezone}, teclado {layout} ({variant}). | Language {language}, time zone {timezone}, keyboard {layout} ({variant}). |
| setup.locale.invalid | Escolha um idioma, um fuso horário e um layout de teclado. | Choose a language, a time zone and a keyboard layout. |
| setup.locale.error.load.title | Não foi possível carregar idiomas e teclados | Could not load languages and keyboards |
| setup.locale.error.load.body | Verifique se o pacote roseus-setup está completo e tente novamente. | Check that the roseus-setup package is complete and try again. |

### 5.5 Disco, modos e particionamento manual

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.disk.title | Escolha o disco | Choose the disk |
| setup.disk.subtitle | Selecione onde o Roseus Linux será instalado e como o espaço será usado. | Select where Roseus Linux will be installed and how space will be used. |
| setup.disk.loading.title | Procurando discos | Looking for disks |
| setup.disk.loading.body | Lendo os discos e partições deste computador. | Reading this computer's disks and partitions. |
| setup.disk.refresh | Atualizar discos | Refresh disks |
| setup.disk.empty.title | Nenhum disco elegível encontrado | No eligible disk found |
| setup.disk.empty.body | O instalador não encontrou um disco interno que possa ser usado. Conecte um disco ou verifique se ele aparece no firmware. | The installer found no internal disk it can use. Connect a disk or check that the firmware detects it. |
| setup.disk.empty.live_excluded | A mídia ao vivo e discos removíveis não são oferecidos como destino. | The live medium and removable disks are not offered as a destination. |
| setup.disk.empty.retry | Procurar novamente | Scan again |
| setup.disk.error.title | Não foi possível ler os discos | Could not read the disks |
| setup.disk.error.body | O motor do instalador retornou um erro ao inspecionar o armazenamento. | The installer engine returned an error while inspecting storage. |
| setup.disk.error.action | Verifique conexões e discos em uso por outro sistema e tente novamente. Se persistir, abra os detalhes técnicos e copie o diagnóstico. | Check connections and disks in use by another system, then try again. If it persists, open technical details and copy the diagnostic. |
| setup.disk.list.label | Discos disponíveis | Available disks |
| setup.disk.list.selected | Selecionado | Selected |
| setup.disk.item.model | Modelo: {model} | Model: {model} |
| setup.disk.item.path | Dispositivo: {path} | Device: {path} |
| setup.disk.item.size | Capacidade: {size} | Capacity: {size} |
| setup.disk.item.serial | Série: {serial} | Serial: {serial} |
| setup.disk.item.transport | Conexão: {transport} | Connection: {transport} |
| setup.disk.item.free | Espaço livre: {size} | Free space: {size} |
| setup.disk.item.partitions | Partições: {count} | Partitions: {count} |
| setup.disk.item.removable | Removível | Removable |
| setup.disk.item.live | Contém a mídia ao vivo | Contains the live medium |
| setup.disk.item.ineligible.small | Pequeno demais, mínimo de 12 GiB | Too small, 12 GiB minimum |
| setup.disk.item.ineligible.removable | Disco removível não é oferecido como destino | Removable disk is not offered as a destination |
| setup.disk.item.ineligible.live | Contém a mídia ao vivo em execução | Contains the running live medium |
| setup.disk.item.ineligible.busy | Em uso pelo sistema ao vivo | In use by the live system |
| setup.disk.mode.label | Como usar o disco | How to use the disk |
| setup.disk.mode.erase.title | Apagar disco e instalar | Erase disk and install |
| setup.disk.mode.erase.desc | Remove todas as partições e dados do disco escolhido e instala o Roseus Linux nele. | Removes all partitions and data from the chosen disk and installs Roseus Linux on it. |
| setup.disk.mode.alongside.title | Instalar ao lado de outro sistema | Install alongside another system |
| setup.disk.mode.alongside.desc | Reduz uma partição existente ou usa espaço livre para instalar o Roseus Linux sem apagar o sistema atual. | Shrinks an existing partition or uses free space to install Roseus Linux without erasing the current system. |
| setup.disk.mode.manual.title | Particionamento manual | Manual partitioning |
| setup.disk.mode.manual.desc | Crie, formate e monte partições manualmente. Indicado para configurações específicas. | Create, format and mount partitions manually. Intended for specific setups. |
| setup.disk.mode.alongside.unavailable | Nenhuma partição ou espaço livre suficiente neste disco para instalar ao lado. | No suitable partition or free space on this disk for an alongside installation. |
| setup.disk.erase.warning.title | Todos os dados deste disco serão apagados | All data on this disk will be erased |
| setup.disk.erase.warning.body | O disco {disk} ({size}) terá as partições e os arquivos apagados. Isso inclui sistemas operacionais e arquivos pessoais. | Disk {disk} ({size}) will have its partitions and files erased. This includes operating systems and personal files. |
| setup.disk.erase.warning.partitions | Partições afetadas: {partitions} | Affected partitions: {partitions} |
| setup.disk.erase.warning.none | O disco não tem partições legíveis no momento. | The disk currently has no readable partitions. |
| setup.disk.erase.warning.irreversible | Esta ação não pode ser desfeita. | This action cannot be undone. |
| setup.disk.erase.warning.confirm | Entendo que os dados de {disk} serão apagados | I understand that data on {disk} will be erased |
| setup.disk.alongside.resize.label | Tamanho deixado para o sistema atual | Size kept for the current system |
| setup.disk.alongside.resize.target | Espaço para o Roseus Linux: {size} | Space for Roseus Linux: {size} |
| setup.disk.alongside.resize.partition | Partição a redimensionar: {partition} | Partition to resize: {partition} |
| setup.disk.alongside.no_partition | Escolha uma partição existente para redimensionar ou um disco com espaço livre. | Choose an existing partition to shrink or a disk with free space. |
| setup.disk.alongside.too_small | O espaço escolhido é menor que o mínimo de 12 GiB. Aumente o espaço do Roseus ou escolha outro modo. | The chosen space is smaller than the 12 GiB minimum. Increase the space for Roseus or choose another mode. |
| setup.disk.alongside.last_partition | Não é possível redimensionar a única partição sem espaço livre suficiente. | Cannot shrink the only partition without enough free space. |
| setup.disk.alongside.no_free | Este disco não tem espaço livre nem partição redimensionável suficiente. | This disk has no free space or large enough shrinkable partition. |
| setup.disk.manual.intro | Adicione as partições necessárias. Em UEFI é obrigatória uma partição EFI. Toda instalação precisa de uma partição raiz montada em /. | Add the required partitions. UEFI requires an EFI partition. Every installation needs a root partition mounted at /. |
| setup.disk.manual.add | Adicionar partição | Add partition |
| setup.disk.manual.remove | Remover partição | Remove partition |
| setup.disk.manual.edit | Editar partição | Edit partition |
| setup.disk.manual.partition.label | Partição {index} | Partition {index} |
| setup.disk.manual.role | Função | Role |
| setup.disk.manual.role.efi | EFI | EFI |
| setup.disk.manual.role.bios_grub | Reservada para BIOS | BIOS boot |
| setup.disk.manual.role.boot | /boot | /boot |
| setup.disk.manual.role.root | Raiz (/) | Root (/) |
| setup.disk.manual.role.home | /home | /home |
| setup.disk.manual.role.swap | Swap | Swap |
| setup.disk.manual.role.data | Dados | Data |
| setup.disk.manual.device | Dispositivo | Device |
| setup.disk.manual.device.new | Criar nova partição no espaço livre | Create new partition in free space |
| setup.disk.manual.device.existing | Usar partição existente: {partition} | Use existing partition: {partition} |
| setup.disk.manual.size | Tamanho em MiB | Size in MiB |
| setup.disk.manual.size.rest | Usar todo o espaço restante | Use all remaining space |
| setup.disk.manual.filesystem | Sistema de arquivos | File system |
| setup.disk.manual.mount | Ponto de montagem | Mount point |
| setup.disk.manual.format | Formatar a partição | Format the partition |
| setup.disk.manual.format.existing | Formatar {partition} apaga os dados dela | Formatting {partition} erases its data |
| setup.disk.manual.encrypt | Criptografar a raiz | Encrypt root |
| setup.disk.manual.lvm | Usar LVM na raiz | Use LVM on root |
| setup.disk.manual.btrfs_subvolume | Subvolume Btrfs | Btrfs subvolume |
| setup.disk.manual.existing_table | Partições existentes em {disk} | Existing partitions on {disk} |
| setup.disk.manual.partition_row | {device} · {size} · {fstype} · {mount} | {device} · {size} · {fstype} · {mount} |
| setup.disk.manual.unformatted | sem sistema de arquivos | no file system |
| setup.disk.manual.unmounted | não montada | not mounted |
| setup.disk.manual.error.root | Adicione uma partição raiz montada em /. | Add a root partition mounted at /. |
| setup.disk.manual.error.efi | Em UEFI, adicione uma partição EFI. | UEFI requires an EFI partition. |
| setup.disk.manual.error.size_sum | A soma das partições excede o tamanho do disco {size}. Ajuste os tamanhos. | The partition sizes exceed disk size {size}. Adjust the sizes. |
| setup.disk.manual.error.mount_dup | Dois volumes usam o ponto de montagem {mount}. Escolha pontos diferentes. | Two volumes use mount point {mount}. Choose different mount points. |
| setup.disk.manual.error.device | Selecione o dispositivo de cada partição existente. | Select the device for each existing partition. |
| setup.disk.manual.error.size | Informe um tamanho válido em MiB ou marque usar todo o espaço restante. | Enter a valid size in MiB or mark use all remaining space. |
| setup.disk.manual.error.format | Formatar uma partição existente apaga os dados dela. Confirme a opção. | Formatting an existing partition erases its data. Confirm the option. |
| setup.disk.manual.error.empty | Adicione pelo menos uma partição. | Add at least one partition. |

### 5.6 Opções avançadas

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.advanced.title | Opções avançadas | Advanced options |
| setup.advanced.subtitle | Ajuste o sistema de arquivos, a criptografia e o swap. As opções padrão funcionam para a maioria dos casos. | Adjust the file system, encryption and swap. Defaults work for most cases. |
| setup.advanced.filesystem.label | Sistema de arquivos | File system |
| setup.advanced.filesystem.hint | Sistema de arquivos para a raiz e as partições novas. | File system for root and new partitions. |
| setup.advanced.filesystem.ext4.desc | Estável e compatível. Recomendado para uso geral. | Stable and compatible. Recommended for general use. |
| setup.advanced.filesystem.btrfs.desc | Subvolumes e snapshots. Bom para recuperação e compressão. | Subvolumes and snapshots. Good for recovery and compression. |
| setup.advanced.filesystem.xfs.desc | Bom desempenho com arquivos grandes. Não permite reduzir o sistema de arquivos. | Good performance with large files. Does not support shrinking the file system. |
| setup.advanced.filesystem.f2fs.desc | Otimizado para unidades flash e cartões. | Optimized for flash storage and cards. |
| setup.advanced.btrfs_subvol | Subvolumes Btrfs padrão: @, @home, @cache e @log. | Default Btrfs subvolumes: @, @home, @cache and @log. |
| setup.advanced.encrypt.label | Criptografar o sistema | Encrypt the system |
| setup.advanced.encrypt.desc | Protege os dados do disco com LUKS. Você precisará digitar a senha a cada inicialização. | Protects disk data with LUKS. You will need to enter the password at every boot. |
| setup.advanced.encrypt.warning | Se você esquecer a senha, os dados não poderão ser recuperados. Não há chave de recuperação. | If you forget the password, the data cannot be recovered. There is no recovery key. |
| setup.advanced.encrypt.password_note | A criptografia usa a mesma senha da conta de usuário definida na etapa Conta. | Encryption uses the same password as the user account set in the Account step. |
| setup.advanced.encrypt.root_only | A criptografia se aplica à partição raiz e aos volumes dentro dela. | Encryption applies to the root partition and volumes inside it. |
| setup.advanced.lvm.label | Usar LVM | Use LVM |
| setup.advanced.lvm.desc | Agrupa as partições do sistema em volumes lógicos. | Groups system partitions into logical volumes. |
| setup.advanced.lvm.note | O LVM só se aplica à partição raiz. | LVM applies only to the root partition. |
| setup.advanced.swap.label | Swap | Swap |
| setup.advanced.swap.none | Sem swap | No swap |
| setup.advanced.swap.none.desc | Não cria área de troca. | Does not create swap space. |
| setup.advanced.swap.small | Swap pequeno | Small swap |
| setup.advanced.swap.small.desc | Área pequena para aliviar pressão de memória. | Small area to ease memory pressure. |
| setup.advanced.swap.suspend | Swap para suspender | Swap for suspend |
| setup.advanced.swap.suspend.desc | Área maior para hibernar e suspender o sistema. | Larger area to hibernate and suspend the system. |
| setup.advanced.swap.file | Arquivo de swap | Swap file |
| setup.advanced.swap.file.desc | Cria um arquivo dentro do sistema de arquivos raiz. | Creates a file inside the root file system. |
| setup.advanced.swap.note | O tamanho do swap depende da memória e do espaço livre. | Swap size depends on memory and free space. |
| setup.advanced.partitions.preview | Partições que serão criadas | Partitions that will be created |
| setup.advanced.partitions.empty | As partições serão calculadas ao continuar. | Partitions will be calculated when you continue. |
| setup.advanced.error.encrypt_needs_password | Defina a senha da conta antes de ativar a criptografia. | Set the account password before enabling encryption. |

### 5.7 Conta e computador

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.account.title | Conta e computador | Account and computer |
| setup.account.subtitle | Crie o usuário principal e dê um nome ao computador. | Create the main user and give the computer a name. |
| setup.account.full_name.label | Nome completo | Full name |
| setup.account.full_name.hint | Exibido na tela de login. | Shown on the login screen. |
| setup.account.full_name.required | Informe o nome completo. | Enter the full name. |
| setup.account.username.label | Nome de usuário | Username |
| setup.account.username.hint | Letras minúsculas, números, hífen e sublinhado. Deve começar por letra ou sublinhado. | Lowercase letters, numbers, hyphen and underscore. Must start with a letter or underscore. |
| setup.account.username.required | Informe o nome de usuário. | Enter a username. |
| setup.account.username.invalid | Use letras minúsculas, números, hífen ou sublinhado, começando por letra ou sublinhado. | Use lowercase letters, numbers, hyphen or underscore, starting with a letter or underscore. |
| setup.account.username.forbidden | "root" não é um nome de usuário permitido. Escolha outro. | "root" is not an allowed username. Choose another. |
| setup.account.hostname.label | Nome do computador | Computer name |
| setup.account.hostname.hint | Letras minúsculas, números e hífens. Não use "localhost". | Lowercase letters, numbers and hyphens. Do not use "localhost". |
| setup.account.hostname.required | Informe o nome do computador. | Enter the computer name. |
| setup.account.hostname.invalid | Use letras minúsculas, números e hífens, sem espaços, sem começar ou terminar com hífen. | Use lowercase letters, numbers and hyphens, without spaces, and do not start or end with a hyphen. |
| setup.account.hostname.forbidden | "localhost" não é um nome de computador permitido. Escolha outro. | "localhost" is not an allowed computer name. Choose another. |
| setup.account.hostname.suggestion | Sugestão: {hostname} | Suggestion: {hostname} |
| setup.account.password.label | Senha | Password |
| setup.account.password.hint | Pelo menos 8 caracteres, com três tipos entre maiúsculas, minúsculas, números e símbolos. | At least 8 characters, with three kinds among uppercase, lowercase, numbers and symbols. |
| setup.account.password.show | Mostrar senha | Show password |
| setup.account.password.hide | Ocultar senha | Hide password |
| setup.account.password.confirm | Confirmar senha | Confirm password |
| setup.account.password.required | Informe uma senha. | Enter a password. |
| setup.account.password.confirm_required | Confirme a senha. | Confirm the password. |
| setup.account.password.too_short | A senha precisa de pelo menos 8 caracteres. | The password needs at least 8 characters. |
| setup.account.password.too_long | A senha pode ter no máximo 64 caracteres. | The password can have at most 64 characters. |
| setup.account.password.too_weak | A senha é fraca. Use uma combinação maior de letras, números e símbolos. | The password is weak. Use a wider mix of letters, numbers and symbols. |
| setup.account.password.repeated | Evite repetir o mesmo caractere mais de três vezes seguidas. | Avoid repeating the same character more than three times in a row. |
| setup.account.password.mismatch | As senhas não coincidem. | The passwords do not match. |
| setup.account.password.encrypt_note | Esta senha também será usada para desbloquear a criptografia do disco. | This password will also be used to unlock disk encryption. |
| setup.account.password.strength.label | Força da senha | Password strength |
| setup.account.password.strength.weak | Fraca | Weak |
| setup.account.password.strength.fair | Razoável | Fair |
| setup.account.password.strength.good | Boa | Good |
| setup.account.password.strength.strong | Forte | Strong |
| setup.account.root.label | Senha de root | Root password |
| setup.account.root.same | Usar a mesma senha do usuário | Use the same password as the user |
| setup.account.root.same.desc | A conta root terá a mesma senha definida acima. | The root account will have the same password set above. |
| setup.account.root.locked | Bloquear a conta root | Lock the root account |
| setup.account.root.locked.desc | Você administrará o sistema com sudo a partir da sua conta. | You will administer the system with sudo from your account. |
| setup.account.warning.password | A senha será gravada no sistema instalado. Não há recuperação de senha. | The password will be set on the installed system. There is no password recovery. |

### 5.8 Resumo e confirmação

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.summary.title | Revise e confirme | Review and confirm |
| setup.summary.subtitle | Confira as escolhas antes de iniciar. Você ainda pode voltar e alterar qualquer etapa. | Check your choices before starting. You can still go back and change any step. |
| setup.summary.section.disk | Disco e partições | Disk and partitions |
| setup.summary.section.system | Sistema | System |
| setup.summary.section.account | Conta | Account |
| setup.summary.section.locale | Idioma e região | Language and region |
| setup.summary.disk | Disco: {disk} ({size}) | Disk: {disk} ({size}) |
| setup.summary.mode | Modo: {mode} | Mode: {mode} |
| setup.summary.mode.erase | Apagar o disco inteiro | Erase the entire disk |
| setup.summary.mode.alongside | Instalar ao lado de outro sistema | Install alongside another system |
| setup.summary.mode.manual | Particionamento manual | Manual partitioning |
| setup.summary.firmware | Firmware: {firmware} | Firmware: {firmware} |
| setup.summary.filesystem | Sistema de arquivos: {filesystem} | File system: {filesystem} |
| setup.summary.encryption.on | Criptografia: ativada (LUKS, senha do usuário) | Encryption: enabled (LUKS, user password) |
| setup.summary.encryption.off | Criptografia: desativada | Encryption: disabled |
| setup.summary.lvm.on | LVM: ativado | LVM: enabled |
| setup.summary.lvm.off | LVM: desativado | LVM: disabled |
| setup.summary.swap | Swap: {swap} | Swap: {swap} |
| setup.summary.swap.none | sem swap | no swap |
| setup.summary.swap.small | pequeno | small |
| setup.summary.swap.suspend | para suspender | for suspend |
| setup.summary.swap.file | arquivo de swap | swap file |
| setup.summary.partitions.title | Partições | Partitions |
| setup.summary.partition.row | {device} · {size} · {filesystem} · {mount} | {device} · {size} · {filesystem} · {mount} |
| setup.summary.partition.new | nova partição | new partition |
| setup.summary.partition.encrypted | criptografada | encrypted |
| setup.summary.partition.unmounted | sem ponto de montagem | no mount point |
| setup.summary.erase.warning.title | Atenção: os dados deste disco serão apagados | Warning: data on this disk will be erased |
| setup.summary.erase.warning.body | Ao iniciar a instalação, todas as partições e arquivos de {disk} ({size}) serão apagados. Não há como desfazer. | When installation starts, all partitions and files on {disk} ({size}) will be erased. This cannot be undone. |
| setup.summary.alongside.warning | A partição {partition} será reduzida para {size}. Faça backup dos arquivos importantes antes de continuar. | Partition {partition} will be shrunk to {size}. Back up important files before continuing. |
| setup.summary.manual.warning | Partições marcadas para formatar terão os dados apagados: {partitions} | Partitions marked for formatting will have their data erased: {partitions} |
| setup.summary.secure_boot.title | Secure Boot está ativo | Secure Boot is enabled |
| setup.summary.secure_boot.body | O sistema instalado não é compatível com Secure Boot nesta versão. Para iniciar o Roseus Linux depois de instalar, desative o Secure Boot no firmware. | The installed system does not support Secure Boot in this version. To boot Roseus Linux after installation, disable Secure Boot in the firmware. |
| setup.summary.secure_boot.hint | Se possível, desative antes de reiniciar. | If possible, disable it before restarting. |
| setup.summary.confirm.label | Confirmo que entendi o que será alterado no disco | I confirm that I understand what will be changed on the disk |
| setup.summary.confirm.required | Marque a confirmação para liberar a instalação. | Check the confirmation to enable installation. |
| setup.summary.install | Instalar Roseus | Install Roseus |
| setup.summary.install_hint | A instalação pedirá sua senha de administrador para gravar no disco. | Installation will ask for your administrator password to write to the disk. |

### 5.9 Instalação, progresso e cancelamento

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.install.title | Instalando o Roseus Linux | Installing Roseus Linux |
| setup.install.subtitle | Não desligue o computador e não remova a mídia enquanto a instalação estiver em andamento. | Do not turn off the computer or remove the medium while installation is in progress. |
| setup.install.preparing | Preparando a instalação | Preparing installation |
| setup.install.auth_hint | Confirme a senha de administrador na janela do sistema para iniciar. | Confirm the administrator password in the system dialog to start. |
| setup.install.percent | {percent}% | {percent}% |
| setup.install.current_step | Etapa atual: {title} | Current step: {title} |
| setup.install.steps | Etapas | Steps |
| setup.install.log.title | Log da instalação | Installation log |
| setup.install.log.show | Mostrar log | Show log |
| setup.install.log.hide | Ocultar log | Hide log |
| setup.install.log.path | Log salvo em {path} | Log saved at {path} |
| setup.install.log.lines | {lines} linhas | {lines} lines |
| setup.install.cancel | Cancelar instalação | Cancel installation |
| setup.install.cancel.unavailable | Não é possível cancelar depois que a gravação no disco começou. | Installation cannot be cancelled after writing to the disk has started. |
| setup.install.cancel.dialog.title | Cancelar a instalação? | Cancel installation? |
| setup.install.cancel.dialog.body | A instalação será interrompida antes de alterar o disco. Nenhum dado foi apagado. | Installation will stop before changing the disk. No data has been erased. |
| setup.install.cancel.dialog.confirm | Cancelar instalação | Cancel installation |
| setup.install.cancel.dialog.keep | Continuar instalando | Keep installing |
| setup.install.cancel.done.title | Instalação cancelada | Installation cancelled |
| setup.install.cancel.done.body | O disco não foi alterado. Você pode fechar o instalador ou começar de novo. | The disk was not changed. You can close the installer or start again. |
| setup.install.cancel.done.close | Fechar | Close |
| setup.install.cancel.done.restart | Começar de novo | Start over |
| setup.install.cancel.blocked_title | Cancelamento indisponível | Cancel not available |
| setup.install.cancel.blocked_body | A gravação no disco já começou. Interromper agora pode deixar o disco em estado parcial. | Writing to the disk has already started. Stopping now can leave the disk in a partial state. |

### 5.10 Fim, erro e falha parcial

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.finish.title | Instalação concluída | Installation complete |
| setup.finish.subtitle | O Roseus Linux foi instalado em {disk}. | Roseus Linux has been installed on {disk}. |
| setup.finish.reboot | Reiniciar agora | Restart now |
| setup.finish.close | Fechar instalador | Close installer |
| setup.finish.reboot.body | Remova a mídia de instalação quando o computador reiniciar. | Remove the installation medium when the computer restarts. |
| setup.finish.secure_boot.reminder | Se o Secure Boot estiver ativo, desative no firmware antes de iniciar o sistema instalado. | If Secure Boot is enabled, disable it in the firmware before booting the installed system. |
| setup.finish.reboot.confirm.title | Reiniciar o computador? | Restart the computer? |
| setup.finish.reboot.confirm.body | Salve seu trabalho e remova a mídia ao reiniciar. | Save your work and remove the medium when restarting. |
| setup.finish.reboot.confirm.confirm | Reiniciar | Restart |
| setup.finish.reboot.confirm.cancel | Cancelar | Cancel |
| setup.finish.log | O log da instalação está em {path}. | The installation log is at {path}. |
| setup.error.title | A instalação não foi concluída | Installation did not complete |
| setup.error.subtitle | O instalador encontrou um problema durante a instalação. | The installer encountered a problem during installation. |
| setup.error.before_commit.body | Nenhuma alteração permanente foi feita no disco. Você pode corrigir o problema e tentar novamente. | No permanent change was made to the disk. You can fix the problem and try again. |
| setup.error.after_commit.body | A gravação no disco já tinha começado. O disco {disk} pode conter uma instalação incompleta. Não use o sistema até reinstalar ou reparar o disco. | Writing to the disk had already started. Disk {disk} may contain an incomplete installation. Do not use the system until you reinstall or repair the disk. |
| setup.error.partial.title | Instalação interrompida no meio | Installation stopped partway |
| setup.error.partial.body | O disco {disk} foi modificado, mas a instalação não terminou. Você pode tentar novamente ou reinstalar depois. Se o disco não iniciar, use a mídia ao vivo para recuperar seus arquivos. | Disk {disk} was changed, but installation did not finish. You can try again or reinstall later. If the disk does not boot, use the live medium to recover your files. |
| setup.error.engine.title | A instalação foi interrompida | Installation was interrupted |
| setup.error.engine.message | O motor do instalador relatou: {message} | The installer engine reported: {message} |
| setup.error.step | Etapa: {step} | Step: {step} |
| setup.error.details | Detalhes técnicos | Technical details |
| setup.error.copy_log | Copiar log | Copy log |
| setup.error.try_again | Tentar novamente | Try again |
| setup.error.close | Fechar instalador | Close installer |
| setup.error.reboot | Reiniciar | Restart |
| setup.error.reinstall | Voltar ao início | Return to start |
| setup.error.log_hint | O log completo está em {path}. | The full log is at {path}. |
| setup.error.unknown | Ocorreu um erro inesperado no instalador. | An unexpected installer error occurred. |
| setup.error.secure_boot.reminder | Lembrete: o sistema instalado não é compatível com Secure Boot nesta versão. Desative o Secure Boot no firmware para iniciar. | Reminder: the installed system does not support Secure Boot in this version. Disable Secure Boot in the firmware to boot it. |

### 5.11 Avisos de segurança

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.warning.erase.short | Apaga todas as partições e arquivos de {disk}. | Erases all partitions and files on {disk}. |
| setup.warning.erase.backup | Faça backup dos arquivos importantes antes de continuar. | Back up important files before continuing. |
| setup.warning.secureboot.badge | Secure Boot ativo | Secure Boot enabled |
| setup.warning.secureboot.recommended | Recomendação: desative o Secure Boot no firmware antes de reiniciar. | Recommendation: disable Secure Boot in the firmware before restarting. |
| setup.warning.encryption.body | A criptografia protege os dados do disco, mas não tem recuperação de senha. Guarde a senha em local seguro. | Encryption protects disk data but has no password recovery. Keep the password somewhere safe. |
| setup.warning.encryption.luks | A senha de criptografia será pedida a cada inicialização. | The encryption password will be requested at every boot. |
| setup.warning.password | A senha será gravada no sistema instalado. Não há recuperação de senha. | The password will be set on the installed system. There is no password recovery. |
| setup.warning.partial | O disco pode ficar com uma instalação incompleta. | The disk may be left with an incomplete installation. |
| setup.warning.manual_format | Formatar {device} apaga todos os dados nele. | Formatting {device} erases all data on it. |
| setup.warning.alongside_backup | Redimensionar partições pode causar perda de dados se houver falha de energia. Conecte o computador à tomada e faça backup. | Resizing partitions can cause data loss if power fails. Connect the computer to power and make a backup. |
| setup.warning.live_medium | O disco da mídia ao vivo não será usado como destino. | The live medium disk will not be used as a destination. |
| setup.warning.no_network | A instalação é offline. Não é necessário conectar à internet. | Installation is offline. No internet connection is required. |
| setup.warning.root.same | A conta root terá a mesma senha do usuário. | The root account will have the same password as the user. |
| setup.warning.root.locked | A conta root fica bloqueada. Use sudo na sua conta para tarefas administrativas. | The root account is locked. Use sudo from your account for administrative tasks. |

### 5.12 Erros acionáveis

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.error.probe.missing.title | Motor do instalador não encontrado | Installer engine not found |
| setup.error.probe.missing.body | O executável roseus-setup-engine não foi encontrado em /usr/libexec nem no PATH. Reinstale o pacote roseus-setup e tente novamente. | The roseus-setup-engine executable was not found in /usr/libexec or on PATH. Reinstall the roseus-setup package and try again. |
| setup.error.probe.failed.title | Falha ao ler os discos | Failed to read disks |
| setup.error.probe.failed.body | O motor retornou um erro ao inspecionar o armazenamento. Atualize a lista. Se persistir, copie os detalhes técnicos. | The engine returned an error while inspecting storage. Refresh the list. If it persists, copy the technical details. |
| setup.error.probe.timeout | O motor demorou demais para responder. Atualize os discos e tente novamente. | The engine took too long to respond. Refresh disks and try again. |
| setup.error.probe.invalid | O motor devolveu dados inválidos. Reinstale o pacote roseus-setup e tente novamente. | The engine returned invalid data. Reinstall the roseus-setup package and try again. |
| setup.error.not_live.title | Ambiente ao vivo não detectado | Live environment not detected |
| setup.error.not_live.body | A instalação precisa ser iniciada a partir da mídia ao vivo do Roseus. Reinicie pelo ISO e abra o instalador novamente. | Installation must be started from the Roseus live medium. Reboot from the ISO and open the installer again. |
| setup.error.no_squashfs.title | Imagem do sistema não encontrada | System image not found |
| setup.error.no_squashfs.body | O arquivo filesystem.squashfs não foi encontrado em /run/live/medium/live. Verifique a integridade da mídia e reinicie. | The filesystem.squashfs file was not found in /run/live/medium/live. Check the medium's integrity and restart. |
| setup.error.ram.title | Memória insuficiente | Not enough memory |
| setup.error.ram.body | Este computador tem {found_gib} GiB de RAM; o mínimo é 2 GiB. Feche aplicativos ou use um computador com mais memória. | This computer has {found_gib} GiB of RAM; the minimum is 2 GiB. Close applications or use a computer with more memory. |
| setup.error.disk_small.title | Espaço insuficiente no disco | Not enough disk space |
| setup.error.disk_small.body | O disco {disk} tem {size}, abaixo do mínimo de 12 GiB. Escolha outro disco. | Disk {disk} has {size}, below the 12 GiB minimum. Choose another disk. |
| setup.error.plan.invalid.title | Plano de instalação inválido | Invalid installation plan |
| setup.error.plan.invalid.body | Alguma escolha não passou na validação: {reason}. Volte à etapa indicada e ajuste. | A choice failed validation: {reason}. Go back to the indicated step and adjust. |
| setup.error.pkexec.cancelled.title | Autorização cancelada | Authorization cancelled |
| setup.error.pkexec.cancelled.body | A instalação não começou porque a senha de administrador não foi confirmada. Tente novamente quando estiver pronto. | Installation did not start because the administrator password was not confirmed. Try again when ready. |
| setup.error.pkexec.denied.title | Autorização recusada | Authorization denied |
| setup.error.pkexec.denied.body | Não foi possível obter permissão para gravar no disco. Verifique se sua conta pode administrar o sistema e tente novamente. | Could not get permission to write to the disk. Check that your account can administer the system and try again. |
| setup.error.pkexec.missing.title | Ferramenta de autorização ausente | Authorization tool missing |
| setup.error.pkexec.missing.body | O programa pkexec não foi encontrado. Reinstale o pacote pkexec e tente novamente. | The pkexec program was not found. Reinstall the pkexec package and try again. |
| setup.error.protocol.title | Versão de protocolo incompatível | Incompatible protocol version |
| setup.error.protocol.body | A interface e o motor do instalador têm versões diferentes. Atualize o pacote roseus-setup e tente novamente. | The interface and installer engine versions differ. Update the roseus-setup package and try again. |
| setup.error.disk.busy.title | Disco em uso | Disk in use |
| setup.error.disk.busy.body | O disco {disk} está montado ou em uso pelo sistema ao vivo. Feche programas que o usem ou escolha outro disco. | Disk {disk} is mounted or in use by the live system. Close programs using it or choose another disk. |
| setup.error.disk.partition.title | Falha ao preparar as partições | Failed to prepare partitions |
| setup.error.disk.partition.body | Não foi possível gravar a tabela de partições em {disk}. Verifique a integridade do disco e tente novamente com outro disco, se possível. | Could not write the partition table to {disk}. Check the disk's health and try again with another disk, if possible. |
| setup.error.fs.format.title | Falha ao formatar a partição | Failed to format the partition |
| setup.error.fs.format.body | Não foi possível criar o sistema de arquivos {filesystem} em {device}. Verifique o disco e tente novamente com outro sistema de arquivos ou outro disco. | Could not create the {filesystem} file system on {device}. Check the disk and try again with another file system or disk. |
| setup.error.crypto.title | Falha ao configurar a criptografia | Failed to set up encryption |
| setup.error.crypto.body | Não foi possível criar o volume criptografado em {device}. Verifique o disco e tente novamente. Os dados do disco podem ter sido alterados. | Could not create the encrypted volume on {device}. Check the disk and try again. Data on the disk may have been changed. |
| setup.error.lvm.title | Falha ao configurar o LVM | Failed to set up LVM |
| setup.error.lvm.body | Não foi possível criar os volumes lógicos em {device}. Verifique o disco e tente novamente. | Could not create logical volumes on {device}. Check the disk and try again. |
| setup.error.swap.title | Falha ao configurar o swap | Failed to set up swap |
| setup.error.swap.body | Não foi possível criar a área de swap. Escolha outro modo de swap ou outro disco e tente novamente. | Could not create swap space. Choose another swap option or disk and try again. |
| setup.error.unpack.title | Falha ao copiar o sistema | Failed to copy the system |
| setup.error.unpack.body | Não foi possível extrair a imagem do sistema para o disco. Verifique se há espaço suficiente e se a mídia está íntegra. | Could not extract the system image to the disk. Check that there is enough space and that the medium is intact. |
| setup.error.configure.title | Falha ao configurar o sistema | Failed to configure the system |
| setup.error.configure.body | O sistema foi copiado, mas a configuração falhou em {step}. Copie o log e tente reinstalar. | The system was copied, but configuration failed at {step}. Copy the log and try reinstalling. |
| setup.error.bootloader.title | Falha ao instalar o carregador de inicialização | Failed to install the bootloader |
| setup.error.bootloader.body | Não foi possível configurar o GRUB para {firmware}. Em UEFI, confirme que a partição EFI existe e está montada em /boot/efi. Copie o log para diagnóstico. | Could not configure GRUB for {firmware}. On UEFI, confirm the EFI partition exists and is mounted at /boot/efi. Copy the log for diagnostics. |
| setup.error.cleanup.title | Falha ao finalizar a instalação | Failed to finish installation |
| setup.error.cleanup.body | A instalação foi copiada, mas a limpeza ou desmontagem falhou. O sistema pode ainda iniciar. Reinicie pelo sistema instalado; se não iniciar, reinstale. | Installation was copied, but cleanup or unmounting failed. The system may still boot. Restart into the installed system; if it does not boot, reinstall. |
| setup.error.generic.title | Erro inesperado | Unexpected error |
| setup.error.generic.body | O instalador encontrou um erro que não sabe explicar. Copie o log e informe o problema. | The installer hit an error it cannot explain. Copy the log and report the problem. |

### 5.13 Acessibilidade (rótulos e anúncios)

| key | pt_BR | en_US |
| --- | --- | --- |
| setup.a11y.window | Instalador do Roseus Linux | Roseus Linux installer |
| setup.a11y.step_indicator | Etapa {current} de {total}: {title} | Step {current} of {total}: {title} |
| setup.a11y.step_changed | Etapa {current} de {total}: {title} | Step {current} of {total}: {title} |
| setup.a11y.disk_list | Lista de discos disponíveis | Available disk list |
| setup.a11y.disk_option | Disco {disk}, {model}, {size}, {mode} | Disk {disk}, {model}, {size}, {mode} |
| setup.a11y.disk_selected | Disco selecionado: {disk} | Selected disk: {disk} |
| setup.a11y.password_visibility | Mostrar ou ocultar senha | Show or hide password |
| setup.a11y.progress | Instalação em andamento, {percent} por cento. {title} | Installation in progress, {percent} percent. {title} |
| setup.a11y.error_alert | Erro: {message} | Error: {message} |
| setup.a11y.log | Log da instalação, {lines} linhas | Installation log, {lines} lines |
| setup.a11y.required | Campo obrigatório | Required field |
| setup.a11y.invalid | Campo com erro: {message} | Field has an error: {message} |
| setup.a11y.busy | Ocupado | Busy |
| setup.a11y.secureboot | Aviso: Secure Boot ativo | Warning: Secure Boot enabled |
| setup.a11y.destructive | Ação destrutiva: apaga dados do disco | Destructive action: erases disk data |
| setup.a11y.confirm_checkbox | Confirmação obrigatória antes de instalar | Required confirmation before installing |
| setup.a11y.keyboard_test | Campo para testar o teclado | Field to test the keyboard |
| setup.a11y.log_expanded | Log da instalação expandido | Installation log expanded |
| setup.a11y.log_collapsed | Log da instalação recolhido | Installation log collapsed |
| setup.a11y.cancel_unavailable | Cancelamento indisponível: a gravação no disco já começou | Cancel unavailable: writing to the disk has started |

---

## 6. Avisos de segurança

### 6.1 Apagar disco (EraseDisk)

- **Quando:** sempre que `mode == EraseDisk`; aviso na tela Disco e repetido em
  destaque no Resumo com nome, caminho e tamanho do disco, partições detectadas
  e frase "Não há como desfazer".
- **Visual:** token `CORAL`/`RED` para ícone e borda, texto `TEXT` sobre
  `BG_CARD`, nunca só vermelho (ícone + título + corpo). Não usar rosa de CTA
  para ação destrutiva; o botão Instalar no Resumo só habilita após o checkbox.
- **Comportamento:** sem checkbox não há instalação. Trocar disco ou modo
  limpa o checkbox. O diálogo de pkexec é separado e não pode ser pulado.
- **Copy:** `setup.disk.erase.warning.*`, `setup.summary.erase.warning.*`,
  `setup.warning.erase.*`.

### 6.2 Secure Boot

- **Quando:** `ProbeResult.firmware == Uefi && ProbeResult.secure_boot == true`.
  O aviso aparece no Resumo (obrigatório pelo contrato) e é lembrado na tela
  Fim e na tela de erro quando relevante. Também pode aparecer como badge
  informativo na tela Disco.
- **Conteúdo obrigatório e honesto:** o sistema instalado não tem suporte a
  Secure Boot nesta versão; o caminho recomendado é desativar o Secure Boot no
  firmware antes de reiniciar. Não prometer que "vai funcionar" com Secure
  Boot ativo nem mandar mexer em MOK/chaves como se fosse automático.
- **Tom:** atenção (`AMBER`), não erro bloqueante. A instalação pode continuar;
  o aviso prepara a pessoa para o primeiro boot.
- **Copy:** `setup.summary.secure_boot.*`, `setup.finish.secure_boot.reminder`,
  `setup.error.secure_boot.reminder`, `setup.warning.secureboot.*`.

### 6.3 Criptografia (LUKS)

- **Quando:** `encrypt == true` na tela Opções avançadas, no Resumo e na Conta
  (quando a senha será usada também para desbloquear o disco).
- **Conteúdo:** explica que protege os dados em repouso com LUKS, que a senha
  será pedida a cada inicialização, que não há chave de recuperação nem
  recuperação de senha, e que a senha é a mesma da conta de usuário definida na
  etapa Conta. Não vender como "criptografia total" nem prometer proteção contra
  tudo.
- **Comportamento:** ativar criptografia mostra aviso persistente; a senha
  continua mascarada por padrão; nunca exibir senha em log ou janela de erro.
  Aviso de senha sem recuperação permanece visível no Resumo.
- **Copy:** `setup.advanced.encrypt.*`, `setup.summary.encryption.on`,
  `setup.account.password.encrypt_note`, `setup.warning.encryption.*`.

### 6.4 Cancelamento

- **Antes do commit:** botão Cancelar abre diálogo explicando que a instalação
  para antes de alterar o disco e que nenhum dado foi apagado. Confirmar envia
  `Cancel` (se o motor já estiver ativo) e leva ao estado "Instalação
  cancelada".
- **Depois do commit:** botão desabilitado com explicação visível e acessível:
  a gravação já começou e interromper pode deixar o disco em estado parcial.
  Fechar a janela também é bloqueado com `setup.window.close_blocked.*`.
- **Falha ao cancelar e encerramento:** a UI nunca envia sinal para matar o
  motor durante a instalação. Antes do commit, se o motor já estiver ativo,
  envia `Cancel`, aguarda o encerramento e só então descarta o processo; nunca
  começa gravação. Se o motor já tiver entrado em etapa destrutiva, a UI não
  envia `Cancel`, mostra a explicação de indisponibilidade e deixa o motor
  concluir a etapa crítica e a limpeza. Cliques tardios não viram `SIGKILL`.
- **Copy:** `setup.install.cancel.*`, `setup.install.cancel.dialog.*`,
  `setup.window.close_blocked.*`, `setup.a11y.cancel_unavailable`.

### 6.5 Redimensionamento (Alongside) e formatação manual

- Alongside avisa que a partição será reduzida, recomenda backup e tomada,
  mostra o novo tamanho em GiB e o espaço que ficará para o Roseus (mínimo
  12 GiB). Se não houver partição/espaço viável, o modo aparece desabilitado
  com explicação, nunca some sem motivo.
- Manual avisa por partição marcada para formatar e no Resumo lista os
  dispositivos que serão apagados. Partições existentes sem `format=true` não
  são apagadas nem reformatadas.
- Copy: `setup.disk.mode.alongside.*`, `setup.disk.alongside.*`,
  `setup.summary.alongside.warning`, `setup.summary.manual.warning`,
  `setup.warning.manual_format`, `setup.warning.alongside_backup`.

### 6.6 Senha e root

- Senha privada por padrão (campo mascarado), botão mostrar/ocultar com rótulo
  acessível, confirmação obrigatória. Nunca registrar senha em log, argumento,
  ambiente, arquivo temporário ou título.
- `SameAsUser`: aviso de que root terá a mesma senha do usuário.
  `Locked`: aviso de que root fica bloqueada e a administração é via sudo.
- Copy: `setup.account.password.*`, `setup.account.root.*`,
  `setup.warning.password`, `setup.warning.root.*`.

### 6.7 Mídia ao vivo e offline

- Informar que a instalação é offline e usa a mídia; não exigir rede nem
  prometer atualizações online. O disco que contém a mídia ao vivo/removível
  não é oferecido como destino. Se o ambiente não for live ou o squashfs não
  existir, bloquear com erro acionável.
- Copy: `setup.welcome.offline`, `setup.welcome.no_network_note`,
  `setup.warning.no_network`, `setup.warning.live_medium`,
  `setup.error.not_live.*`, `setup.error.no_squashfs.*`.

---

## 7. Mensagens de erro acionáveis

Regra de apresentação: título curto do problema, corpo com causa provável e
próxima ação concreta. O texto técnico original (stderr, detalhe do motor, JSON
inválido) fica no painel "Detalhes técnicos", copiável junto com o log. Nunca
mostrar apenas um código ou stack trace como mensagem principal. Em erro de
campo, a mensagem fica junto ao campo e o foco vai para o primeiro inválido.

| ID/chave | Gatilho | Mensagem principal | Próxima ação | Bloqueia avanço |
| --- | --- | --- | --- | --- |
| `setup.error.probe.missing.*` | Binário do engine ausente | Motor do instalador não encontrado | Reinstalar roseus-setup e tentar novamente | Sim |
| `setup.error.probe.failed.*` | Probe saiu != 0 | Falha ao ler os discos | Atualizar lista, copiar detalhes | Sim |
| `setup.error.probe.timeout` | Probe sem resposta no timeout | O motor demorou demais para responder | Atualizar e tentar novamente | Sim |
| `setup.error.probe.invalid` | JSON inválido/schema quebrado | O motor devolveu dados inválidos | Reinstalar roseus-setup | Sim |
| `setup.error.not_live.*` | `is_live == false` | Ambiente ao vivo não detectado | Reiniciar pelo ISO | Sim |
| `setup.error.no_squashfs.*` | `live_squashfs` ausente | Imagem do sistema não encontrada | Verificar mídia e reiniciar | Sim |
| `setup.error.ram.*` | `total_ram_mib < 2048` | Memória insuficiente | Fechar apps ou usar máquina com mais RAM | Sim |
| `setup.error.disk_small.*` | Disco elegível < 12 GiB | Espaço insuficiente no disco | Escolher outro disco | Sim |
| `setup.error.plan.invalid.*` | `plan.validate()` falhou | Plano de instalação inválido | Voltar à etapa indicada em `{reason}` | Sim |
| `setup.error.pkexec.cancelled.*` | pkexec cancelado | Autorização cancelada | Tentar novamente quando estiver pronto | Sim (retry) |
| `setup.error.pkexec.denied.*` | pkexec negou | Autorização recusada | Verificar conta administradora | Sim (retry) |
| `setup.error.pkexec.missing.*` | pkexec ausente | Ferramenta de autorização ausente | Reinstalar pacote pkexec | Sim |
| `setup.error.protocol.*` | Versão de protocolo/plano diverge | Versão de protocolo incompatível | Atualizar roseus-setup | Sim |
| `setup.error.disk.busy.*` | Disco montado/em uso | Disco em uso | Fechar programas ou escolher outro disco | Sim |
| `setup.error.disk.partition.*` | Falha ao gravar tabela | Falha ao preparar as partições | Verificar disco, tentar outro | Depende do momento |
| `setup.error.fs.format.*` | mkfs falhou | Falha ao formatar a partição | Verificar disco/FS | Depende do momento |
| `setup.error.crypto.*` | cryptsetup falhou | Falha ao configurar a criptografia | Verificar disco, avisar dados alterados | Depende do momento |
| `setup.error.lvm.*` | LVM falhou | Falha ao configurar o LVM | Verificar disco | Depende do momento |
| `setup.error.swap.*` | Swap falhou | Falha ao configurar o swap | Trocar opção de swap/disco | Depende do momento |
| `setup.error.unpack.*` | unsquashfs falhou | Falha ao copiar o sistema | Verificar espaço/mídia | Depende do momento |
| `setup.error.configure.*` | Configuração pós-cópia falhou | Falha ao configurar o sistema | Copiar log, reinstalar | Sim (falha parcial) |
| `setup.error.bootloader.*` | GRUB falhou | Falha ao instalar o carregador de inicialização | Conferir EFI em /boot/efi, copiar log | Sim (falha parcial) |
| `setup.error.cleanup.*` | Umount/limpeza falhou | Falha ao finalizar a instalação | Reiniciar no sistema instalado; se não iniciar, reinstalar | Não bloqueia necessariamente boot |
| `setup.error.generic.*` | Erro sem classificação | Erro inesperado | Copiar log e informar | Depende do momento |
| `setup.account.*` | Validação de campo | Mensagens inline específicas (seção 5.7) | Corrigir campo | Sim |
| `setup.disk.manual.error.*` | Validação do particionamento | Mensagens inline específicas (seção 5.5) | Corrigir partição | Sim |
| `setup.disk.alongside.too_small` | Alvo < 12 GiB | Espaço escolhido menor que o mínimo | Aumentar espaço ou trocar modo | Sim |
| `setup.disk.manual.error.format` | Formatar existente sem confirmar | Formatar partição existente exige confirmação | Confirmar opção | Sim |
| `setup.install.cancel.unavailable` | Cancelar após commit | Cancelamento indisponível | Aguardar conclusão/erro | Não se aplica |

Detalhes do painel de erro: mostrar `EngineMessage::Error { step, message, detail }`
quando houver; incluir caminho do log `/var/log/roseus-setup.log`; botão
`Copiar log` copia linhas recebidas de `EngineMessage::Log` mais metadados de
etapa (step, percent, timestamps da UI se úteis), sanitizados sem senha. Se não
houver log, copiar a mensagem/detalhe.

---

## 8. Acessibilidade

Checklist detalhado complementar: [ACCESSIBILITY.md](ACCESSIBILITY.md).

### 8.1 Teclado e foco

- Todo controle é alcançável por Tab/Shift+Tab na ordem visual: conteúdo
  principal, ações secundárias, ação primária. Nenhum controle só com mouse.
- Labels visíveis de campos e botões usam mnemônico (`_`) sem duplicatas na
  mesma tela, ligados ao controle; botões só com ícone têm nome acessível e
  tooltip. O foco inicial nunca vai para ação destrutiva.
- Foco visível com o token de foco do tema (realce `ROSE_SOFT`/borda de foco
  do kit) com contraste >= 3:1 contra superfícies `BG_CONTENT`/`BG_CARD`;
  nunca remover outline sem substituto.
- Ao trocar de tela, foco vai para o título da tela (ou primeiro campo, em
  formulário) e um anúncio lê "Etapa N de 8: Título".
- Enter ativa o botão focado; em formulário de texto, Enter avança quando não
  há risco destrutivo. No Resumo, Enter não marca o checkbox nem dispara
  Instalar por acidente: a ação Instalar exige foco/ativação explícita após o
  checkbox marcado.
- Escape abre o diálogo de cancelamento/fechamento, nunca cancela
  silenciosamente nem fecha a janela durante a instalação.
- Diálogos prendem o foco (foco inicial no botão seguro, ex.: "Continuar
  instalando" no cancelamento; "Continuar instalando" para fechar antes do
  commit), fecham com Escape apenas quando seguro e devolvem o foco ao botão que
  abriu o diálogo.
- Atalhos opcionais: Alt+S? Não usar letras reservadas. Se houver mnemonics,
  documentar apenas os não conflitantes; navegação completa via Tab/Enter/Space
  é obrigatória.

### 8.2 Leitores de tela

- Cada campo tem `label` associado e descrição/hint acessível; erros usam
  relação de descrição e são anunciados ao aparecer.
- Botões de mostrar/ocultar senha têm nome acessível ("Mostrar senha"/"Ocultar
  senha") e estado comunicado; a senha mascarada não é lida em voz alta.
- Mensagens de erro usam papel de alerta/live region assertiva uma vez, sem
  repetir a cada tecla; mensagens de sucesso usam live region educada.
- Progresso: anunciar mudança de etapa e percentual em marcos (não a cada
  décimo), com `setup.a11y.progress`; a barra tem valor textual e
  `setup.common.percent`.
- Lista de discos: cada item anuncia disco, modelo, tamanho e estado de seleção
  via `setup.a11y.disk_option`; itens inelegíveis anunciam o motivo.
- Log expansível: botão comunica estado expandido/recolhido; linhas em
  monoespaçada são acessíveis, sem depender de cor. Avisos destrutivos e de
  Secure Boot têm nome acessível além do texto visual.
- Nunca depender de cor isolada: estados usam texto + ícone com nome acessível
  (erro, atenção, sucesso, selecionado, inelegível).

### 8.3 Redução de movimento e contraste

- Movimento restrito a 120–180 ms (transições de tela, abertura de diálogo e
  barra de progresso); sem animação contínua decorativa, sem parallax, sem
  auto-avanço de etapas.
- Respeitar redução de movimento do sistema/GTK: com animações desabilitadas
  (`gtk-enable-animations=false` ou preferência equivalente do ambiente),
  usar corte seco, sem transições. A barra de progresso pode atualizar sem
  animação.
- Dark e light: componentes usam apenas tokens do tema; verificar contraste
  de texto (`TEXT`/`TEXT_2`) sobre `BG_WINDOW`/`BG_CARD`/`BG_FIELD` e de
  botão primário (tinta sobre rosa). Avisos âmbar e erros coral/vermelho sempre
  acompanhados de texto.
- Suportar zoom/escala de fonte do ambiente: conteúdo reflui em coluna única
  com rolagem vertical, sem cortar texto nem sobrepor a barra inferior.

---

## 9. Tamanhos e layout responsivo (1024×600 a 1920×1080)

- **Mínimo:** janela 1024×600; conteúdo não pode exigir mais que isso. Testar
  também 1280×720, 1366×768, 1440×900 e 1920×1080, além de 1024×600 com fonte
  ampliada.
- **Estrutura:** cabeçalho compacto (~48–56 px), área de conteúdo rolável
  (padding 16 px em 1024×600; 24–32 px em larguras maiores), barra inferior
  fixa (~56–64 px) com botões de no mínimo 36×36 px de alvo (ideal 44 px).
- **Coluna:** largura máxima de conteúdo ~920 px centralizada; em 1024×600
  ocupa a largura disponível menos margens de 16 px. Nada de rolagem horizontal.
  Grids (ex.: cartões de modo de disco) viram 1 coluna abaixo de ~900 px de
  conteúdo e 2 colunas em telas mais largas.
- **Telas densas:** Resumo, Partições e Log usam rolagem vertical interna na
  área de conteúdo; a barra de ações permanece sempre visível. Listas longas de
  discos/partições têm altura mínima de 2 itens visíveis e rolagem própria.
- **Diálogos:** largura máxima ~480 px, cabem em 1024×600 com margem; corpo com
  quebra de linha; botões empilham verticalmente se faltar largura, com ação
  primária/destrutiva claramente identificada e foco inicial seguro.
- **Tipografia:** Inter no corpo; JetBrains Mono em dados técnicos, dispositivos,
  tamanhos, percentual e log. Títulos de tela ~1.25–1.6 rem; corpo ~0.95–1rem;
  hints ~0.85–0.9rem com `TEXT_2`. Sentence case e tracking negativo leve nos
  títulos conforme tokens; sem hex solto.
- **Espaçamento e raios:** base 4/8/12/16/24/32; cartões raio 10–12; janela/
  diálogos 14–16; botões 6–8; foco e bordas conforme `setup-ui-kit`.
- **Estados visuais:** spinner/barra de progresso do tema; status pages com
  ícone simbólico + título + corpo + ação; nunca decorar com pílulas/docks
  extras. Em 1024×600, Welcome e erro devem caber sem esconder a ação principal
  atrás de rolagem desnecessária.

---

## 10. Paridade com o Calamares atual e decisões de produto

| Calamares atual | Fluxo Roseus | Observação |
| --- | --- | --- |
| `welcome.conf`: 12 GiB de armazenamento, 2 GiB de RAM | Tela Welcome + validação de disco | Coberto pelos prefixos `setup.warning.*` e `setup.error.*`; mantém mínimos |
| `locale.conf`: America/Sao_Paulo; live pt_BR.UTF-8 | Padrões Locale | Fuso e locale editáveis; en_US disponível |
| Live: keyboard `br`/`abnt2` (`auto/config`) | Padrões Locale | Layout/variante editáveis com teste |
| `partition.conf`: ext4, btrfs, xfs, f2fs; swap none/small/suspend/file; LUKS 1; LVM; EFI 300 MiB recomendado | Disco + Opções avançadas | Mesmas opções expostas; default swap none, ext4; EFI sugerido 300 MiB no editor manual |
| `partition.conf`: `initialPartitioningChoice: none` | Escolha explícita EraseDisk/Alongside/Manual | Não iniciar instalação sem escolha de modo |
| `mount.conf`: subvolumes Btrfs @, @home, @cache, @log; swap @swap | Partições/Opções avançadas | Prévia de partições reflete o planner/default_erase_partitions |
| `users.conf`: 8–64 caracteres, minclass 3, maxrepeat 3; root/localhost proibidos; hostname `${first}-roseus`; shell /bin/bash; grupos padrão | Conta | UI valida antes de enviar; sugestão de hostname via usuário, editável |
| `settings.conf`: welcome, locale, keyboard, partition, users, summary, exec, finished | 8 telas equivalentes | Opções avançadas agrupam filesystem/encrypt/lvm/swap; instalação mostra Steps do motor |
| `finished.conf`: reboot marcado pelo usuário | Fim com Reiniciar agora + confirmação | Também oferece Fechar instalador |
| Branding/show.qml com slides | Sem slideshow no instalador novo | Evidência > decoração; foco em clareza e estados |

Fora do escopo desta onda: remover Calamares do repositório, alterar
`.github/workflows`, empacotamento ou código Rust.

---

## 11. Critérios de aceitação para T4 e T1-04

- [ ] Todas as 8 telas e todos os estados de 3.1/3.2 existem, incluindo vazio,
      carregando, erro, sem disco elegível, confirmação destrutiva, cancelamento
      bloqueado e falha parcial.
- [ ] Todos os campos de `InstallPlan` e `ProbeResult` de 4.2–4.4 estão
      mapeados; `plan.validate()` é chamado antes de `Start`; nenhum campo
      inventado fora do contrato.
- [ ] Chaves `setup.*` da matriz existem em pt_BR e en_US, com placeholders
      idênticos e sem exclamações/emoji; troca de idioma ao vivo preserva estado.
- [ ] Aviso Secure Boot aparece exatamente quando UEFI + secure_boot, com texto
      honesto; aviso de apagamento e checkbox obrigatório no Resumo; LUKS alerta
      ausência de recuperação e usa senha da Conta.
- [ ] Cancelar só antes do commit; depois disso botão e fechamento bloqueados
      com explicação visível e acessível.
- [ ] Erros têm título, corpo acionável, detalhe técnico copiável e ação; falha
      parcial não finge que o disco não foi alterado.
- [ ] Acessibilidade: tab/enter/escape, foco visível e gerido, rótulos e erros
      anunciados, progresso acessível, redução de movimento respeitada.
- [ ] Layout validado em 1024×600 e 1920×1080 (e escalas intermediárias), sem
      rolagem horizontal, sem cortes, dark/light só com tokens do tema, sem hex
      solto e sem emoji.
