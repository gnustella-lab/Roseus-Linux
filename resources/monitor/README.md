# roseus-monitor

Monitor de recursos da Roseus Linux 0.4.0, em Rust + GTK4/libadwaita.
Substitui o `gnome-system-monitor` no metapacote `roseus-desktop`.

O binário continua sendo `roseus-monitor`, o id de aplicação é
`org.roseus.Monitor` e o `data/org.roseus.Monitor.desktop` não mudou: quem
instala o `.deb` vê o mesmo item de menu e o mesmo `Exec=`.

## O que mostra

- **Processador**: uso total, carga média de 1 minuto e o gráfico dos últimos
  dois minutos; cada núcleo em uma barra própria, que muda de cor quando passa
  de 70% e de 90%.
- **Memória**: uso atual, barra, histórico de dois minutos e swap — esta só
  aparece quando a máquina tem swap.
- **Rede**: taxa recebida e enviada por segundo, somando todas as interfaces
  menos o loopback.
- **Armazenamento**: cada ponto de montagem real, com usado, total, livres e
  barra. `tmpfs`, `squashfs` de live, `proc`, `sysfs` e laços (`/dev/loop*`)
  ficam de fora para a lista não virar ruído.
- **Processos reais** do sistema, com busca por nome ou PID, ordenação por
  CPU, memória, nome ou PID (e botão para inverter a direção), pausa da
  atualização e encerramento com confirmação.

A janela abre em 1000×560 e foi desenhada para 1024×600. As duas colunas
rolam de forma independente e a largura mínima é 860×500, então ela continua
utilizável em telas pequenas.

## Decisões que não são óbvias

- **`sysinfo` 0.36.1 em vez de ler `/proc`.** O parser de `/proc` é fácil de
  errar (campos que mudam entre kernels, `cpuN` esparso, `MemAvailable`
  calculado diferente). As features são explícitas em `Cargo.toml`
  (`system`, `disk`, `network`) porque o pacote usa `default-features = false`.
- **A coleta roda fora da thread GTK.** Cada amostra percorre `/proc` e monta
  centenas de processos; fazer isso na main loop faria a janela engasgar a
  cada segundo. A thread manda apenas dados (`Evento`) por um canal `mpsc`; a
  main loop drena o canal a cada 150 ms com `glib::timeout_add_local` e é a
  única que toca em widgets — widgets GTK não são `Send`.
- **A thread espera comando, não faz polling.** `recv_timeout(1 s)` atende
  pausa e encerramento na hora e tira uma amostra quando o tempo esgota.
- **Pausa de verdade.** O botão manda `Comando::Pausar` para a thread. Pausado,
  o app não lê `/proc` nem registra histórico; não é só a tela que congela.
- **O primeiro tick é descartado naturalmente.** O `Coletor::new` já faz a
  leitura inicial e serve de base para o delta; a amostra seguinte, um segundo
  depois, tem CPU e uso por processo válidos.
- **Gráficos sem dependência extra.** São `gtk::DrawingArea` desenhadas com o
  Cairo re-exportado pelo gtk4. `collect::pontos` converte a série 0..100 em
  coordenadas e é testado sem display.
- **Encerrar é assíncrono e protegido.** O pedido vai para a thread de coleta,
  que responde com `Evento::Encerrado`. Antes do SIGTERM, o `start_time` do
  processo é comparado com o valor que a linha mostrava: se o PID já pertence a
  outro programa, nada é enviado. O monitor também recusa encerrar a si mesmo
  e o PID 1. O `System` usado nessa checagem é novo, para não reaproveitar uma
  entrada velha do mapa.
- **Erro de leitura não vira número velho.** `Coletor::sample` devolve
  `Result`; se a leitura falhar, a UI mostra um banner com "Tentar de novo"
  (que sobe uma nova thread) e um toast. Pânico na thread também chega à UI.
- **`glib` vem de `gtk::glib`** e `gtk`/`adw` são alias de crate no
  `Cargo.toml` (`gtk4`, `libadwaita`). Declarar `glib` direto arriscaria fixar
  uma versão diferente da que o gtk4 usa.
- **O bloco de tokens do tema é replicado.** `welcome`, `monitor` e `disk` são
  pacotes Cargo independentes; o CSS canônico é copiado e só as regras do app
  mudam no fim de `src/theme.rs`. A identidade 0.4.0 usa grafite `#24262a`,
  rosa `#e978a0`, tinta `#0e0e10`, Inter na interface e JetBrains Mono nos
  números. O wordmark é o "r" rosa seguido de "oseus", sem ponto.

## Testes

`cargo test --locked` roda a lógica sem precisar de display: formatação de
bytes e taxas, percentuais, truncamento seguro de UTF-8, normalização de CPU
por núcleo, histórico circular e mapeamento dos pontos do gráfico, ordenação
nos quatro critérios, busca por nome/PID, limites da lista, assinatura usada
para não reconstruir as linhas à toa, filtro de pontos de montagem e os casos
perigosos do encerramento (PID inexistente, PID reaproveitado, o próprio
monitor e o PID 1).

## Como construir

```sh
./scripts/build-monitor-deb.sh              # compila, testa e grava em overlay/packages.chroot
./scripts/build-monitor-deb.sh --skip-build # reaproveita o binário
./scripts/build-monitor-deb.sh --check      # só valida o .deb existente
```

O script roda `cargo test --locked` antes do build de release: um `.deb` que
entra na imagem não pode sair de uma árvore com teste vermelho. O `.deb` é
determinístico (mesmo binário, mesmo sha256).

Dependências de build no host: `cargo rustc build-essential pkg-config
libgtk-4-dev libadwaita-1-dev`.