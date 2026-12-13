# Evidências — Dynamic Island de notificações

Capturas de tela e log de um cenário automatizado que exercita todos os estados
da ilha do applet `roseus-island@roseus`.

## Como foram obtidas

Não houve build de ISO nem boot em QEMU: a máquina de desenvolvimento não
comporta. As capturas vêm de uma **sessão real do Cinnamon 6.4.10**
(`cinnamon 6.4.10-2+deb13u1`, o pacote do Debian trixie), rodando aninhada em
`Xvfb` a partir de um prefixo de usuário (pacotes extraídos com `dpkg -x`, sem
root), com o tema, os ícones e o applet copiados do overlay desta branch.

- Painéis: `panels-enabled` e `panels-height` como no `00-roseus` (topo 27px,
  base 56px); a ilha em `panel2:center` no lugar do `notifications@cinnamon.org`.
- Dock: menu, lista de janelas, systray, xapp-status, teclado e calendário. Os
  applets que dependem de serviços do barramento de sistema (rede, som, energia,
  impressoras, unidades removíveis) ficaram de fora porque a sessão aninhada não
  tem esses serviços.
- Notificações: `gdbus call org.freedesktop.Notifications.Notify`.
- Cliques e teclas: `xdotool`. Capturas: `xwd` na raiz do X.
- Estado do applet: `org.Cinnamon.Eval` (LookingGlass); cada passo imprime um
  JSON com geometria da ilha, tamanho da pill, tamanho do histórico, timer e
  menu. É isso que está em `cenario.log`.

## Arquivos

| Arquivo | O que mostra |
|---|---|
| `01-pill-vazia.png` | Pill de 27px com o sino, sem notificações |
| `02-expandida-comum.png` | Notificação comum: ícone, horário relativo, título, texto, fechar |
| `02-morf-expansao.png` | 8 quadros do tween (40ms): a pill cresce do centro do topo |
| `03-expandida-acoes.png` | Notificação com botões de ação e indicador de fila |
| `03b-apos-acao.png` | Depois de clicar em "Responder" (`ActionInvoked` no log) |
| `04-urgente.png` | Notificação crítica: borda e sombra rosadas, sem timer |
| `05-historico.png` | Menu de histórico aberto (Super+N) |
| `06-fila.png`, `06b-fila-anterior.png` | Fila de 3 e navegação para a anterior |
| `07-recolhida.png` | Ilha recolhida depois do timer |
| `08-clique-abre-historico.png` | Clique no corpo da ilha abriu o histórico |
| `09-apos-fechar.png` | Depois de fechar uma: o histórico continua com as outras |
| `10-limpo.png` | Depois de Shift+Super+C |
| `11-sem-animacao.png` | `Main.animations_enabled=false`: a ilha já nasce no tamanho final |
| `12-menu-teclado.png` | Menu aberto por teclado com a ilha expandida |
| `cenario.log` | Passo a passo com o estado do applet |
| `cinnamon-avisos.log` | Avisos do Cinnamon durante o cenário (sem erro de JS) |

## Sessão live em QEMU (1024x600)

Além do Xvfb, o cenário completo (12 etapas + D-Bus) rodou dentro da sessão
live da ISO 0.4.0 publicada, inicializada no QEMU/KVM com `-kernel`/`-initrd`
da própria ISO. Os arquivos desta branch (applet, tema Roseus e o banco dconf
compilado a partir do `local.d` da ISO) foram injetados por um hook de
initramfs (`init-bottom`) montado sobre a raiz live antes do `switch_root`,
sem rebuild da imagem. Um autostart rodou o mesmo roteiro `qa-island-final.sh`
e serviu os resultados por HTTP local; `cenario.log` dessa pasta é o registro
completo (`resumo: 0 falha(s)`). As capturas mostram a sessão live de verdade
(papel de parede, Boas-vindas aberto, dock completo).

## Limites destas evidências

- As sessões Xvfb não são a sessão live da ISO: papel de parede e sons não
  entram (não há `cinnamon-settings-daemon` na sessão aninhada). A pasta
  `live-qemu-1024x600/` cobre a sessão live real.
- Teclado dentro da ilha: Tab/Enter/Escape **não** foram exercitados na própria
  ilha. Sem janela focada, o muffin põe o foco X numa janela própria de 1x1 e o
  Clutter só recebe teclas quando há grab (o do menu). O caminho de teclado
  validado é Super+N (menu) e Escape.
- A resolução é a do Xvfb (1024x600 e 1920x1080), com um único modo.