# Ícones da Roseus

O tema de ícones `Roseus` é **derivado** do `mint-y-icons` 1.8.3-1 (o pacote
que o Debian trixie oferece) e mora em
`overlay/includes.chroot/usr/share/icons/Roseus/`.

Nada aqui é editado à mão: a árvore é gerada por `generate.py` a partir do
`.deb` da base. O que está versionado no repositório é o gerador, os SVGs dos
ícones próprios (`src/`) e a árvore gerada (necessária para o build da ISO).

## Ícones do sistema na ISO

Em `auto/config`, `launchers.py` aplica o acabamento Roseus à cópia da árvore
usada pelo live-build. Para adicionar um nome, use `APPS` ou `TILES` para
lançadores e `system-icons.txt` para os demais. Cada linha desse arquivo
contém a cor e o glifo Fluent, ou `pack` e o nome de um SVG de `src/pack/`,
seguidos pelos nomes que compartilham esse desenho.

A mesma fonte produz as variantes PNG, SVG e HiDPI. Os nomes simbólicos
continuam monocromáticos para respeitar a cor de texto dos controles.

## A camada Fluent

Por cima da base, `generate-fluent.py` reescreve os ícones mais visíveis
(pastas, unidades, avisos, sessão, categorias do menu) com o desenho do
[Fluent System Icons](https://github.com/microsoft/fluentui-system-icons).

O Fluent é MIT e o pacote npm `@fluentui/svg-icons` é versionado em
`vendor/fluent-svg-icons/` — o build não depende de rede nem de conta em
serviço nenhum. A camada roda **depois** do `generate.py`:

```sh
/usr/bin/python3 resources/icons/generate.py --base /tmp/roseus-icons/minty
/usr/bin/python3 resources/icons/generate-fluent.py        # aplica o Fluent
/usr/bin/python3 resources/icons/generate-fluent.py --check # valida sem escrever
```

Duas decisões que não são óbvias:

- **cor.** Os SVGs do Fluent não declaram `fill`, então renderizam preto — que
  some no painel escuro e não é a identidade da distro. O gerador injeta
  `fill="#e978a0"` na raiz do SVG (os paths herdam). Os `-symbolic` ficam em
  `currentColor` para o GTK tingir conforme o estado e o tema claro/escuro.
- **tamanho.** O Fluent desenha em 16/20/24/28/32/48. Cada tamanho do tema usa
  o nativo mais próximo (22→20, 64 e 96→48) em vez de reaproveitar o 24: um
  ícone de 48px desenhado em 24 sai com traço grosso demais, e o de 16 sai fino.

`--check` falha em duas condições que passariam despercebidas na tela: um nome
no `fluent-map.py` que o tema não tem (mapa inventado) e um alvo que o pacote
Fluent não tem (mapa velho). Nenhum dos dois quebra o build por si só — os dois
deixam ícones sem substituição, em silêncio.

O `vendor/fluent-svg-icons/` tem 87 MB dos 21.847 SVGs. É o preço de um build
reproduzível sem rede; se o tamanho do repositório incomodar, o caminho é
vendorizar só os ~1.500 arquivos que o mapa alcança.

## Ícones de app no desenho do pack

O pack de referência da Roseus desenha cada app como um campo 96×96 arredondado,
com gradiente e um glifo claro. A distro adota esse desenho para os apps que ela
instala e que têm equivalente no pack; o pack em si é um conceito de portfólio,
não um conjunto de assets para redistribuir (ver *Licença*, abaixo).

| fonte (`src/pack/`) | nome canônico | aliases |
| --- | --- | --- |
| `filer.svg` | `nemo` | `system-file-manager` |
| `terminal.svg` | `org.gnome.Terminal` | `gnome-terminal`, `utilities-terminal`, `terminal`, `Terminal`, `terminal-tango`, `gnome-xterm`, `gnome-eterm` |
| `photos.svg` | `org.gnome.eog` | `eog` |
| `video.svg` | `vlc` | `mpv`, `celluloid`, `mpv-icon-8bit-64x64` |
| `write.svg` | `libreoffice-writer` | `libreoffice-startcenter`, `libreoffice3-writer`, `libreoffice34-writer` |
| `settings.svg` | `cinnamon-settings` | `preferences-desktop`, `gnome-settings`, `gnome-control-center`, `gtk-preferences`, `kcontrol`, `xfce4-settings`, `org.xfce.settings.manager`, `redhat-preferences` |
| `software.svg` | `org.gnome.Software` | `gnome-software` |

O gerador copia cada canônico para `apps/scalable/` e cria os aliases como
symlink relativo para ele, então o menu, o dock e o painel acham o mesmo desenho
pelo nome que cada `.desktop` pede. O gerador também cuida de três detalhes:

- **só SVG, sem raster.** O GTK prefere o PNG de tamanho fixo ao SVG em
  `scalable/` (medido com `Gtk.IconTheme.lookup_icon`: um pedido de 48 px devolve
  `apps/48/<nome>.png`). Por isso o gerador não copia os PNGs da base com esses
  nomes: o ícone existe só em `apps/scalable/` e o GTK escala para todos os
  tamanhos. Rasterizar 7 tamanhos × 7 ícones só duplicaria peso no repositório
  sem ganho visual — o desenho é feito para ler a partir de 16 px.
- **cache refeito.** `icon-theme.cache` guarda nome e `mtime` de cada arquivo.
  Como os PNGs da base saem da árvore, o gerador roda
  `gtk-update-icon-cache -f -t` no fim; um cache velho mandaria o GTK abrir
  justamente o PNG removido, e o ícone sumiria do menu.
- **links mortos.** Os symlinks da base que apontavam para os PNGs removidos
  (`xfce4-settings`, `libreoffice3-writer`, `terminal`…`) deixam de resolver e
  são apagados pelo mesmo passo que já limpava links quebrados; os nomes
  continuam cobertos pelos aliases em `scalable/`.

## Ícones próprios dos cinco apps Roseus

Os apps em Rust da distro usam uma família própria de ícones 128×128: tile
grafite arredondado com aro rosa, glifo em creme e rosa e um detalhe de marca
por app (marca da distro para Boas-vindas, monitor com pulso para Monitor, anel de
ocupação para Uso de Disco, teclado de calculadora para Calculator e seta
sobre base para o instalador roseus-setup). As fontes canônicas e as cópias
que precisam ficar em sincronia:

| app | fonte canônica | cópias sincronizadas |
| --- | --- | --- |
| Boas-vindas (mesma marca da distro, `roseus-mark.svg`) | `resources/welcome/data/org.roseus.Welcome.svg` | `resources/icons/src/org.roseus.Welcome.svg`, `src/pack/welcome.svg`, `overlay/.../Roseus/apps/scalable/`, `overlay/.../hicolor/scalable/apps/`, `docs/assets/apps/welcome.svg` |
| Monitor | `resources/icons/src/org.roseus.Monitor.svg` | `src/pack/monitor.svg`, `overlay/.../Roseus/apps/scalable/`, `overlay/.../hicolor/scalable/apps/`, `docs/assets/apps/monitor.svg` |
| Uso de Disco | `resources/icons/src/pack/disk.svg` | `overlay/.../Roseus/apps/scalable/org.roseus.Disk.svg`, `docs/assets/apps/disk.svg` |
| Calculator | `resources/icons/src/pack/calculator.svg` | `resources/icons/src/org.roseus.Calculator.svg`, `overlay/.../Roseus/apps/scalable/`, `docs/assets/apps/calculator.svg` |
| Instalador | `resources/setup/data/roseus-setup.svg` | `src/pack/setup.svg`, `overlay/.../Roseus/apps/scalable/roseus-setup.svg`, `docs/assets/apps/setup.svg` |

Os PNGs fixos dos ícones próprios em `overlay/.../Roseus/apps/<tamanho>/` são
rasterizados a partir do SVG; se mudar um SVG, regenere os PNGs (com
`rsvg-convert` ou outro renderizador SVG) ou remova os fixos para o GTK usar o
scalable. `resources/icons/launchers.py` aplica os SVGs de `src/pack/` às
cópias do tema no build; `generate.py` reproduz os SVGs de Welcome, Monitor e
Calculator em `src/`.

## Como regenerar

A base é grande (~70 MB de `.deb`, ~126 MB extraídos) e **não** é versionada.
Baixe uma vez:

```sh
mkdir -p /tmp/roseus-icons && cd /tmp/roseus-icons
curl -O https://deb.debian.org/debian/pool/main/m/mint-y-icons/mint-y-icons_1.8.3-1_all.deb
dpkg-deb -x mint-y-icons_1.8.3-1_all.deb minty
```

Depois, da raiz do repositório:

```sh
/usr/bin/python3 resources/icons/generate.py \
  --base-dir /tmp/roseus-icons/minty/usr/share/icons
```

O script é determinístico (sem rede, sem data, `mtime` fixo em
`SOURCE_DATE_EPOCH`), roda em ~9 s e reescreve:

- `overlay/includes.chroot/usr/share/icons/Roseus/` — a árvore completa,
  incluindo o `icon-theme.cache` refeito no fim;
- `resources/icons/src/*.svg` — os 12 ícones próprios (fonte da verdade);
- `overlay/includes.chroot/usr/share/icons/Roseus/apps/scalable/*.svg` — os
  7 ícones de app no desenho do pack e seus aliases, copiados de
  `resources/icons/src/pack/` (que **não** é reescrito pelo gerador);
- `overlay/includes.chroot/usr/share/icons/hicolor/scalable/apps/`
  **não** é tocado por este script: `org.roseus.Welcome.svg` e
  `org.roseus.Monitor.svg` são cópias manuais de `src/`, feitas porque os
  `.desktop` desses apps apontam direto para o hicolor (e o `build-monitor-deb.sh`
  empacota a de `src/org.roseus.Monitor.svg` dentro do `.deb`). Se você mudar um
  deles, copie de novo:

```sh
for nome in org.roseus.Welcome org.roseus.Monitor; do
  cp "resources/icons/src/$nome.svg" \
     "overlay/includes.chroot/usr/share/icons/hicolor/scalable/apps/$nome.svg"
done
```

Para conferir que a árvore está coerente:

```sh
gtk-update-icon-cache -f -t "overlay/includes.chroot/usr/share/icons/Roseus"
bash scripts/checks/icons.sh
```

## O que o gerador faz

1. **Base**: `Mint-Y` para todos os contextos. As pastas verdes do Mint-Y viram
   `ROSE #e978a0` pela recoloração, então o tema inteiro tem **um só** matiz de
   acento (o `Mint-Y-Pink` traria um rosa diferente do ROSE e sairia da paleta).
   Symlinks internos são preservados (é assim que o Mint-Y aponta `nemo.png` →
   `folder.png`, por exemplo); os que apontariam para apps filtrados são
   removidos no fim, então a árvore não tem link quebrado.
2. **Recoloração**: pixels de **acento** são convertidos para `ROSE #e978a0`.
   - verde (matiz 58°–162°) em todos os contextos;
   - azul de acento (192°–252°) **só** nos contextos de UI
     (`places`, `actions`, `status`, `categories`, `devices`, `mimetypes`).
     Em `apps/` o azul é preservado: ali ele costuma ser marca de terceiro
     (Discord, Telegram, VS Code) e recolorir quebraria o ícone.
   - A conversão ancora a **mediana** de V e S dos pixels mapeados no V/S do
     ROSE. Isso dá matiz alvo com contraste ≥ 4.5:1 sobre `PLUM_DARK`
     (`#1a0f16`) sem estourar para branco. Neutros (cinza/branco/preto) e o
     canal alfa ficam intactos.
3. **Recorte**: apps curados (Cinnamon, Nemo, configurações, apps do
   metapacote, Firefox, LibreOffice, VLC…) em 16–256; contextos de UI em todos
   os tamanhos que a base tem. O que não está na árvore é herdado —
   `index.theme` declara `Inherits=Adwaita,hicolor`, então nenhum ícone fica
   quebrado.
4. **Ícones próprios**: desenhados como SVG vetorial com `viewBox 0 0 48 48`
   e rasterizados com `rsvg-convert` nos tamanhos fixos (para menus que só
   olham PNG). A rosa geométrica é a mesma de `scripts/gen-assets.py`
   (`draw_rose_filled`: `r = R · escala · |cos(5θ/2)|`, quatro camadas
   encolhendo 22% e indo de `ROSE_DEEP` a `ROSE_LIGHT`).

## Escolha da variante de recoloração (métrica, não olho)

Testamos 36 combinações de gama/ganho/offset/saturação medindo, nos ícones de
48 px com acento, (a) distância média de matiz até o alvo, (b) contraste WCAG
contra `#1a0f16`, (c) fração de pixels que viraram cinza. A abordagem de
**ancoragem por mediana** (a que ficou) foi a única que fecha as três:

| abordagem | Δmatiz | contraste médio | contraste mínimo | acinzentados |
| --- | --- | --- | --- | --- |
| rotação de matiz pura (matriz RGB) | 0,3° | 3,5:1 | 1,5:1 | 0% |
| gama+ganho fixos (melhor dos 36) | 6,4° | 6,3:1 | 3,2:1 | 0,4% |
| **ancoragem por mediana (atual)** | **0,1°** | **6,8:1** | **6,8:1** | **0%** |

A rotação pura acerta o matiz mas escurece demais (o verde do Mint-Y é claro;
girar para 339° o leva a um vinho de contraste 3,5:1). Gama/ganho fixos não
servem para todos os ícones porque cada um tem um V/S de partida. Ancorar na
mediana normaliza cada ícone antes de girar: todos chegam ao mesmo matiz com o
mesmo brilho do `ROSE`, e o mínimo de 6,8:1 vem de o ícone mais escuro
recolorido ser exatamente `#e978a0`.

## Ícones próprios

| arquivo | contexto | por quê |
| --- | --- | --- |
| `org.roseus.Welcome` | apps | app de boas-vindas; o `.desktop` usa `Icon=org.roseus.Welcome` |
| `org.roseus.Calculator` | apps | calculadora da distro (`Icon=@app_id@` no `.desktop`) |
| `org.roseus.Monitor` | apps | monitor de sistema (substitui o `gnome-system-monitor`); `.desktop` usa `Icon=org.roseus.Monitor` e o `.deb` leva a cópia do hicolor |
| `com.flectar.mail` | apps | cliente de email empacotado em `packages.chroot` |
| `helium` | apps | navegador; cobre o PNG do `hicolor` com a paleta da distro |
| `roseus-logo` | apps | marca, usado no `about` e no menu |
| `distributor-logo` | apps | logo da distro (instalador, greeter, `lsb_release`) |
| `start-here` | places | botão/menu do Cinnamon |
| `folder` | places | pasta genérica |
| `user-home` | places | atalho da pasta pessoal |
| `computer` | devices | "Computador" no Nemo |
| `network-workgroup` | places | "Rede" no Nemo |

Todos usam só a paleta oficial (`PLUM_DARK`, `PLUM`, `ROSE_DEEP`, `ROSE`,
`ROSE_LIGHT`, `CREAM`) mais interpolações lineares entre elas nos gradientes.

## Licença

A base `mint-y-icons` é **GPL-3+** (código) e **CC-BY-SA-4** (os ícones, de
Alexey Varfolomeev e Sam Hewitt) — ver `usr/share/doc/mint-y-icons/copyright`
no `.deb`. A árvore derivada mantém essas licenças: os PNGs recoloridos e os
symlinks copiados são obra derivada do Mint-Y, e os 12 SVGs próprios são
licenciados sob os mesmos termos para que o pacote inteiro possa ser
distribuído sem ambiguidade.

Os 7 ícones de app no desenho do pack (`src/pack/`) também são **originais
desta implementação**, licenciados sob os mesmos termos. O pack da Roseus foi
usado só como referência visual: `specs/credits.md` do pack declara que não há
licença de redistribuição para os assets dele ("Não há licença de software ou de
marca declarada para redistribuição comercial"), então nenhum SVG, gradiente
nomeado ou glifo do pack foi copiado. O que se reaproveita é a linguagem — campo
96×96 com raio 22, gradiente, rim de 2 px e glifo claro — com as cores dos
tokens da distro. Se o pack for relicenciado no futuro, estes arquivos podem ser
substituídos pelos originais sem tocar no gerador.
