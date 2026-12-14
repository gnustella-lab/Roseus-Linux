# Acessibilidade — instalador Roseus (GTK4/libadwaita)

Checklist prático para as páginas T4 (`setup-ui`) e para os widgets do kit
(`setup-ui-kit`). Vale como critério de aceite: uma tela só está pronta quando
todos os itens aplicáveis abaixo forem verificados manualmente.

Regras gerais: nenhuma cor em hex solto no código da UI — usar exclusivamente os
tokens/classes do tema do kit (`ROSE`, `INK`, `TEXT`, `BG_*` etc.). Textos em
português calmo e direto, sem emoji e sem exclamações.

## 1. Foco inicial

- [ ] Ao abrir o instalador e a cada troca de página, o foco vai para o controle
      mais útil: primeiro campo da página, título/primeira ação quando a tela é
      informativa, ou o campo inválido após erro. Nunca iniciar o foco no botão
      destrutivo (`Apagar`, `Instalar`, `Cancelar`).
- [ ] Chamar `grab_focus()` somente depois que o widget estiver visível/mapeado
      (após trocar a página do `GtkStack`/`AdwNavigationView`), não durante a
      construção.
- [ ] Não roubar foco enquanto o usuário digita; em erro de validação, focar o
      campo problemático ou o resumo de erros.
- [ ] Diálogos e popovers recebem foco e o devolvem ao controle que os abriu ao
      fechar (Esc ou botão). Não deixar foco em widget invisível ou insensível.
- [ ] Anel de foco sempre visível e com pelo menos 2 px/3:1 de contraste contra
      a superfície adjacente; não remover `outline` no CSS sem substituto.

## 2. Ordem de tabulação

- [ ] A ordem dos widgets no container acompanha a leitura visual (cima para
      baixo, esquerda para direita). Se necessário, ajustar a ordem de foco dos
      filhos em vez de confiar em posição absoluta.
- [ ] Tab e Shift+Tab alcançam todos os controles interativos (botões, entradas,
      checks, switches, listas, abas, rolagem quando aplicável); não há armadilhas
      de foco. Enter/Espaço ativam ações e seleções; setas navegam listas/radios.
- [ ] Controles apenas informativos (labels, títulos, cartões) não entram na
      ordem de Tab.
- [ ] O conteúdo focado é rolado para a área visível em telas de 1024×600 e com
      texto ampliado.
- [ ] Barra de navegação inferior mantém ordem previsível: Voltar, ação
      secundária, ação primária; durante a instalação, o cancelamento
      desabilitado/warning não é alcançável como ação destrutiva acidental.

## 3. Mnemônicos e atalhos

- [ ] Labels visíveis de campos e botões usam mnemônico (`_`) com
      `set_use_underline(true)` e `set_mnemonic_widget(...)` ligando o label ao
      controle. Sem mnemônicos duplicados na mesma tela.
- [ ] Atalhos previsíveis e documentados em uma janela de atalhos
      (`GtkShortcutsWindow` quando disponível): Esc volta/cancela (quando
      seguro), Enter aciona a ação padrão da página sem disparar ação
      irreversível sem confirmação, e Ctrl+C copia log/seleção.
- [ ] Não usar atalhos de letra única sem modificador que conflitem com o Orca
      ou com edição de texto.
- [ ] Botões só com ícone têm tooltip, nome acessível e, se relevante, atalho;
      ícones decorativos não capturam foco nem recebem clique.

## 4. Labels acessíveis

- [ ] Todo controle tem nome acessível: campos ligados ao label visível;
      botões com texto ou, se só ícone, label acessível (ex.:
      `setup_i18n::tr(locale, "account.show_password")`) via propriedades
      acessíveis do GTK4. Placeholder não substitui label.
- [ ] Títulos de página são expostos como heading para navegação por cabeçalhos
      no leitor de tela; grupos de opções têm label de grupo; barra de progresso
      tem nome acessível e valor/percentual atual; área de log tem nome.
- [ ] Descrições acessíveis para avisos destrutivos (apagar disco, Secure Boot)
      e requisitos de senha/usuário, não apenas texto visual distante.
- [ ] Erros de validação têm texto visível associado ao campo e são anunciados
      (região viva/status acessível do GTK4); mensagens de erro do motor e o
      botão `Copiar log` têm nomes claros.
- [ ] Widgets customizados/desenhados (se houver) expõem papel, nome, estado e
      valor acessíveis; nenhuma informação depende só de um desenho.

## 5. Contraste AA (texto tinta sobre rosa)

Alvo WCAG 2.1 AA: texto normal ≥ 4,5:1; texto grande (≥ 18pt ou 14pt em negrito)
e componentes/ícones de interface/foco ≥ 3:1. Medições atuais dos tokens do tema
(arredondadas; se o tema mudar, remeasure):

| Combinação | Contraste | Uso |
|---|---:|---|
| `INK` sobre `ROSE` (`accent_fg_color` / `accent_bg_color`) | 7,03:1 | botões de destaque/CTA: atende AA e AAA |
| `INK` sobre `ROSE_STRONG` | 4,90:1 | botão pressionado/hover |
| `TEXT` sobre `BG_WINDOW` | 13,65:1 | texto principal |
| `TEXT` sobre `BG_CARD` | 10,89:1 | texto principal em cartões |
| `TEXT_2` sobre `BG_WINDOW` | 5,53:1 | texto secundário |
| `TEXT_2` sobre `BG_CARD` | 4,41:1 | não usar em texto normal pequeno; preferir `TEXT` |
| `TEXT_3` sobre `BG_WINDOW` | 3,16:1 | só metadados grandes/não essenciais |
| `ROSE` sobre `BG_WINDOW` | 5,53:1 | links/realce em superfície escura |
| `CORAL` sobre `BG_WINDOW` | 4,96:1 | aviso/perigo em texto |
| `RED` sobre `BG_WINDOW` | 4,45:1 | margem; usar com ícone/texto ou superfície de erro |

- [ ] Nunca usar branco/branco acinzentado sobre `ROSE`: o par aprovado para
      texto sobre rosa é tinta (`INK`), conforme tokens do tema.
- [ ] Todo botão primário usa `accent_bg_color` com `accent_fg_color`; se o
      gradiente/estado mudar, verificar `ROSE_STRONG`.
- [ ] Texto essencial, dicas e erros usam `TEXT` ou `TEXT_2` sobre superfícies
      onde o contraste passe; `TEXT_3`/`TEXT_4` ficam restritos a detalhes
      decorativos/não essenciais e tamanhos grandes.
- [ ] Cores de estado (`GREEN`, `AMBER`, `CORAL`, `RED`) são usadas com
      superfícies/ícones/texto do tema e sempre acompanhadas de texto ou ícone
      (não só cor). Em superfícies escuras, preferir `CORAL` a `RED` para texto
      pequeno, ou superfície de erro com `error_fg_color`.
- [ ] Verificar tema escuro e claro do libadwaita, além de alto contraste do
      sistema quando disponível; o anel de foco também mantém 3:1 contra o fundo.

## 6. Redução de movimento

- [ ] Animações são curtas (120–180 ms), funcionais e não decorativas; nada de
      movimento contínuo, loops ou parallax.
- [ ] Consultar a preferência do sistema/GTK (`gtk-enable-animations` /
      `org.gnome.desktop.interface enable-animations`): quando animações estão
      desligadas, usar duração 0, trocar páginas imediatamente e substituir
      spinners/transições por texto de estado (ex.: `common.loading`) e avanço
      direto da barra de progresso. Centralizar isso no helper do kit.
- [ ] Não depender de movimento para indicar progresso, sucesso, erro ou
      mudança de etapa; o texto/estado deve bastar.
- [ ] Testar com animações desligadas nas configurações do GNOME/GTK e restaurar
      depois.

## 7. Não usar só cor para estado

- [ ] Seleção de disco/opção/modo: checkmark ou ícone + texto + cor (não apenas
      mudança de cor de fundo).
- [ ] Erro, aviso, sucesso e etapa concluída/em andamento exibem texto
      explícito e ícone distinto (ex.: “Concluído”, “Falhou”, “Em andamento”),
      com cor como reforço.
- [ ] Validação de formulário: mensagem textual junto ao campo e indicador de
      erro com forma/ícone, não apenas borda vermelha.
- [ ] Barra de progresso e lista de etapas mostram percentual/nome da etapa e
      estado textual; foco é visível independentemente da cor de estado.
- [ ] Verificar em escala de cinza/visualização para daltonismo: estados ainda
      distinguíveis.

## 8. Escala de texto

- [ ] Layout mínimo 1024×600; páginas rolam quando necessário e não cortam
      texto/botões. Não usar alturas fixas para blocos de texto.
- [ ] Labels e mensagens usam quebra de linha (`set_wrap(true)`,
      `WordChar` se necessário); evitar ellipsis em títulos, instruções, avisos e
      erros. Botões crescem conforme o texto.
- [ ] Tamanhos relativos/classes CSS (`em`), sem larguras fixas que quebrem
      com fonte maior; `TEXT`/`TEXT_2` da tabela de contraste permanecem
      legíveis nos dois temas.
- [ ] Testar fator de escala 1,0, 1,25, 1,5 e 2,0 (ex.:
      `gsettings set org.gnome.desktop.interface text-scaling-factor 2.0`),
      navegando por todas as telas, resumo, progresso, erro e fim; restaurar o
      valor original ao terminar.

## 9. Leitor de tela (Orca)

- [ ] Testar o fluxo completo com o Orca ativo (`orca --replace` ou atalho do
      leitor de tela), incluindo modo de revisão e navegação por Tab.
- [ ] Cada foco anuncia nome, papel, estado e descrição; troca de página
      anuncia o título da página; grupos e listas têm contexto.
- [ ] Progresso e etapas são anunciados de forma educada e sem spam (anunciar
      mudança de etapa e marcos, não cada incremento de percentual).
- [ ] Erros e avisos destrutivos são anunciados de forma assertiva; foco vai
      para o diálogo/resumo de erro. Conclusão da instalação é anunciada.
- [ ] Campos de senha anunciam que são protegidos; botão `Mostrar senha` tem
      nome e estado acessíveis. Log é selecionável, `Copiar log` funciona e o
      texto do log não contém senhas.
- [ ] Ícones/botões sem texto têm nome acessível; diálogos têm título e foco
      preso até fechar; Esc fecha sem prender o foco.

## 10. Testes manuais

Executar a matriz abaixo a cada entrega de UI relevante (mouse, teclado e Orca):

| Cenário | Como testar | Esperado |
|---|---|---|
| Só teclado | Sem mouse, avançar/voltar pelo fluxo, abrir diálogos, confirmar instalação, copiar log em erro | Foco sempre visível e lógico, sem armadilhas, todas as ações alcançáveis |
| Orca | Ativar Orca e percorrer boas-vindas → fim/erro | Nomes/estados corretos, título de página e erros anunciados, sem ruído excessivo |
| Escala 2,0 | `text-scaling-factor` em 2.0, janela 1024×600 | Nenhum texto cortado, rolagem disponível, CTA principal alcançável |
| Temas | Alternar tema claro/escuro e alto contraste | Contraste AA mantido, foco visível, nenhum hex solto |
| Movimento reduzido | Desligar animações do GNOME/GTK | Sem transições/spinner animado; estado claro por texto |
| Só cor | Conferir estados em cinza/daltonismo | Seleção, erro, aviso e sucesso distinguíveis por texto/ícone |
| Validações | Usuário inválido, senha curta/divergente, hostname inválido, disco ausente | Mensagem junto ao campo, anúncio acessível, foco no erro |
| Cancelamento | Cancelar antes do commit e clicar cancelar durante a instalação | Antes: cancela limpo; durante: aviso claro e botão desabilitado |
| Erro do motor | Simular falha no engine | Tela de erro com mensagem, detalhe técnico, `Copiar log` acessível e foco no erro |

Comandos úteis (restaurar os valores originais depois):

```bash
gsettings get org.gnome.desktop.interface text-scaling-factor
gsettings set org.gnome.desktop.interface text-scaling-factor 2.0
gsettings set org.gnome.desktop.interface enable-animations false
orca --replace &
GTK_DEBUG=interactive roseus-setup   # inspetor do GTK para checar widgets/estados
```

## Critérios de bloqueio

- Controle interativo sem nome acessível ou inalcançável por teclado.
- Foco inicial em ação destrutiva, foco perdido/armadilha ou anel de foco invisível.
- Texto essencial com contraste abaixo de 4,5:1, inclusive texto claro sobre `ROSE`.
- Estado comunicado apenas por cor, ou animação obrigatória para entender o fluxo.
- Texto cortado em 1024×600 com escala 2,0.
- Hex solto em código de UI ou texto com exclamação/emoji no catálogo.
