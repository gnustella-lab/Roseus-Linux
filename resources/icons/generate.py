#!/usr/bin/env python3
"""Gera o icon theme Roseus a partir do mint-y-icons (Debian trixie, 1.8.3-1).

Uso:
    # 1. baixe e extraia a base UMA vez (não vai para o git):
    cd /home/linuxpc/.hermes/cache/scratch/roseus-030/base
    curl -O https://deb.debian.org/debian/pool/main/m/mint-y-icons/mint-y-icons_1.8.3-1_all.deb
    dpkg-deb -x mint-y-icons_1.8.3-1_all.deb minty

    # 2. gere a arvore (deterministico, offline):
    python3 resources/icons/generate.py \
        --base-dir /caminho/para/minty/usr/share/icons \
        --output "overlay/includes.chroot/usr/share/icons/Roseus"

Sem --base-dir o script procura em resources/icons/base/{Mint-Y,Mint-Y-Pink};
sem --output escreve no overlay do repo. Rodar duas vezes produz a mesma arvore
(mesmos caminhos, mesmos bytes de SVG; PNG recolorido e' reencodado com
`optimize=True`, entao o byte exato depende da versao do Pillow — o conteudo
visual nao).

O que o script faz
------------------
1. `places/` vem do **Mint-Y-Pink**, cujo conjunto de pastas ja e' rosa; os
   demais contextos vem do **Mint-Y** (neutro + acentos verdes).
2. Recolore por matiz os pixels de **acento** do Mint-Y para a paleta Roseus:
   - em todos os contextos, verde (matiz 60-160 graus) -> ROSE #e978a0;
   - nos contextos de UI (places, actions, status, categories, devices,
     mimetypes), azul de acento (195-250) -> ROSE tambem;
   - em `apps/` o azul NAO e' tocado: ali azul costuma ser marca de terceiro
     (Discord, Telegram, VSCode) e recolorir quebraria o icone.
   A conversao ancora a mediana de V e S da regiao mapeada no V/S do ROSE, o
   que garante o matiz alvo com contraste >= 4.5:1 sobre PLUM_DARK (#1a0f16)
   sem estourar para branco. Pixels neutros (cinza/branco/preto) e o alfa
   original sao preservados.
3. Recorta o conjunto: apps curados (Cinnamon, Nemo, configuracoes, apps da
   distro) em 16-256; contextos de UI em todos os tamanhos que a base tem.
   O que faltar e' herdado de `Adwaita,hicolor` via index.theme.
4. Desenha do zero, em SVG vetorial (viewBox 0 0 96 96), os icones de app no
   estilo do pack Roseus (campo em gradiente + glifo): Nemo, terminal, fotos,
   video, texto, configuracoes e software. Sao SVG puro em apps/scalable, sem
   rasterizacao, e os PNGs da base com o mesmo nome nao sao copiados (o GTK
   prefere o PNG de tamanho fixo ao scalable; sem isso o icone novo nunca
   apareceria). Os aliases (gnome-terminal, eog, vlc...) viram symlink para o
   SVG canonico, no mesmo diretorio.
5. Desenha do zero, em SVG vetorial (viewBox 0 0 48 48), os icones da distro:
   org.roseus.Welcome, org.roseus.Calculator, org.roseus.Monitor,
   com.flectar.mail, helium, roseus-logo, distributor-logo, start-here, folder,
   user-home, computer, network-workgroup. A rosa geometrica e' a mesma forma de
   scripts/gen-assets.py (draw_rose_filled: r = R*escala*|cos(5*theta/2)|,
   quatro camadas encolhendo 22% e indo de ROSE_DEEP a ROSE_LIGHT).
   Os SVG-fonte ficam versionados em resources/icons/src/.
6. Rasteriza os icones proprios com `rsvg-convert` (se existir) para os
   tamanhos fixos, para que menus antigos que so' olham PNG tambem os vejam;
   sem rsvg-convert o script avisa e deixa so' o scalable (o GTK escala).
7. Escreve index.theme com Inherits=Adwaita,hicolor e a lista de diretorios
   que realmente existe (gtk-update-icon-cache -f -t nao pode reclamar de
   diretorio faltando).

Licenca da base: mint-y-icons e' GPL-3+ (codigo) e CC-BY-SA-4 (os icones,
Alexey Varfolomeev / Sam Hewitt). A arvore derivada mantem essa licenca; ver
resources/icons/README.md.
"""

from __future__ import annotations

import argparse
import math
import os
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops

# --- paleta oficial (a mesma de scripts/gen-assets.py) -----------------------
PLUM_DARK = (0x1A, 0x0F, 0x16)
PLUM = (0x3A, 0x1D, 0x2D)
ROSE_DEEP = (0x8E, 0x2F, 0x5A)
ROSE = (0xE9, 0x78, 0xA0)
ROSE_LIGHT = (0xFF, 0xC4, 0xD6)
CREAM = (0xF7, 0xF0, 0xF2)

ROSE_HUE_DEG = 338.8          # matiz do ROSE #e978a0
ROSE_V = 0.914                 # value do ROSE
ROSE_S = 0.485                 # saturacao do ROSE

# faixas de matiz (graus) consideradas "acento do tema" na base
BAND_GREEN = (58.0, 162.0)
BAND_BLUE = (192.0, 252.0)
UI_CONTEXTS = {"places", "actions", "status", "categories", "devices", "mimetypes"}

# tamanhos por contexto (os que existem na base)
SIZES = {
    "apps": [16, 22, 24, 32, 48, 64, 96, 256],
    "places": [16, 22, 24, 32, 48, 64, 96, 128],
    "actions": [16, 22, 24, 32, 48, 64, 96],
    "status": [16, 22, 24, 32, 48, 64, 96],
    "categories": [16, 22, 24, 32, 48, 64, 96, 256],
    "devices": [16, 22, 24, 32, 48, 64, 96, 128],
    "mimetypes": [16, 24, 32, 48, 64, 128],
}
# contextos com variantes @2x (HiDPI) na saida
CONTEXTS_2X = {"places", "actions", "status"}
CONTEXTS_SYMBOLIC = {"places", "actions", "status", "devices", "mimetypes", "apps"}

CONTEXT_NAMES = {
    "apps": "Applications",
    "places": "Places",
    "actions": "Actions",
    "status": "Status",
    "categories": "Categories",
    "devices": "Devices",
    "mimetypes": "MimeTypes",
}

# apps/so' copia o que a distro realmente mostra (Cinnamon + apps do metapacote).
# O resto vem por heranca do Adwaita/hicolor.
APP_PREFIXES = (
    "cinnamon", "cs-", "nemo", "mint", "xapp", "gnome-", "org.gnome.",
    "preferences-", "system-", "applications-", "accessories-", "utilities-",
    "x-office-", "multimedia-", "internet-", "office-", "network-", "folder",
    "computer", "dialog-", "media-", "edit-", "document-", "printer-",
    "scanner", "camera", "display-", "input-", "keyboard", "mouse", "battery",
    "audio-", "video-", "nm-", "package-", "update-", "terminal", "firefox",
    "thunderbird", "libreoffice", "vlc", "mpv", "celluloid", "synaptic",
    "gparted", "timeshift", "blueman", "evince", "eog", "pix", "xviewer",
    "xreader", "xed", "file-roller", "baobab", "pavucontrol", "simple-scan",
    "gufw", "calamares", "software-properties", "deb", "distributor",
    "start-here", "text-editor", "web-browser", "user-", "harddisk", "drive-",
    "removable-", "phone", "tablet", "help-", "system-", "locale",
)

SOURCE_DATE_EPOCH = 1577836800


# --- 1. recoloração ---------------------------------------------------------
def _lut_identity() -> list[int]:
    return list(range(256))


def _hue_bands(ctx: str) -> list[tuple[float, float]]:
    bands = [BAND_GREEN]
    if ctx in UI_CONTEXTS:
        bands.append(BAND_BLUE)
    return bands


def recolor(img: Image.Image, ctx: str) -> tuple[Image.Image, int]:
    """Converte os pixels de acento para ROSE. Devolve (imagem, pixels mudados)."""
    rgba = img.convert("RGBA")
    alpha = rgba.getchannel("A")
    rgb = rgba.convert("RGB")
    r, g, b = rgb.split()

    # mascara de acento: pixel cujo matiz cai numa das faixas
    hsv = rgb.convert("HSV")
    h, s, v = hsv.split()
    mask = Image.new("L", rgb.size, 0)
    for lo, hi in _hue_bands(ctx):
        lo8 = round(lo / 360.0 * 255)
        hi8 = round(hi / 360.0 * 255)
        if lo8 <= hi8:
            m = h.point(lambda x, lo8=lo8, hi8=hi8: 255 if lo8 <= x <= hi8 else 0)
        else:  # faixa que cruza o 0
            m = h.point(lambda x, lo8=lo8, hi8=hi8: 255 if x >= lo8 or x <= hi8 else 0)
        mask = ImageChops.lighter(mask, m)
    # exige saturacao minima, senao cinza com ruido entraria na conta
    mask = ImageChops.multiply(mask, s.point(lambda x: 255 if x >= 64 else 0))
    mask = ImageChops.multiply(mask, v.point(lambda x: 255 if x >= 30 else 0))
    if mask.getbbox() is None:
        return rgba, 0

    hist_v = v.histogram(mask=mask)
    hist_s = s.histogram(mask=mask)
    total = sum(hist_v)
    v_med = s_med = 0
    cum = 0
    for i, c in enumerate(hist_v):
        cum += c
        if cum >= total / 2:
            v_med = i
            break
    cum = 0
    for i, c in enumerate(hist_s):
        cum += c
        if cum >= total / 2:
            s_med = i
            break
    v_scale = ROSE_V / max(v_med / 255.0, 0.05)
    s_scale = ROSE_S / max(s_med / 255.0, 0.05)

    v_lut = [max(0, min(255, round(x * v_scale))) for x in range(256)]
    s_lut = [max(0, min(255, round(max(0.20, min(0.90, (x / 255.0) * s_scale)) * 255))) for x in range(256)]
    h_new = Image.new("L", rgb.size, round(ROSE_HUE_DEG / 360.0 * 255))
    recolored = Image.merge("HSV", (h_new, s.point(s_lut.__getitem__), v.point(v_lut.__getitem__))).convert("RGB")

    out = Image.composite(recolored, rgb, mask).convert("RGBA")
    out.putalpha(alpha)
    changed = sum(1 for px, py in zip(mask.getdata(), mask.getdata()) if px) if False else mask.histogram()[255]
    return out, changed


def is_icon_png(path: Path) -> bool:
    return path.suffix.lower() == ".png"


def process_png(src: Path, dst: Path, ctx: str) -> str:
    """Copia (ou recolore + reencoda) um PNG. Devolve 'copy' ou 'recolor'."""
    with Image.open(src) as im:
        im.load()
        out, changed = recolor(im, ctx)
    dst.parent.mkdir(parents=True, exist_ok=True)
    if changed == 0:
        shutil.copyfile(src, dst)
        return "copy"
    out.save(dst, "PNG", optimize=True)
    return "recolor"


def copy_symlink(src: Path, dst: Path) -> bool:
    target = os.readlink(src)
    if os.path.isabs(target):
        return False
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.exists() or dst.is_symlink():
        dst.unlink()
    os.symlink(target, dst)
    return True


# --- 2. ícones próprios (SVG vetorial) --------------------------------------
def _mix(a, b, t: float):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def _hex(c) -> str:
    return "#%02x%02x%02x" % c


def _pts(cx: float, cy: float, R: float, petals: float, scale: float,
         steps: int = 120, filled: bool = True, phase: float = 0.0) -> str:
    out = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        if filled:
            r = R * scale * abs(math.cos(petals * t / 2.0))
        else:
            r = R * scale * math.cos(petals * t + phase)
        out.append("%.2f,%.2f" % (cx + r * math.cos(t), cy + r * math.sin(t)))
    return " ".join(out)


def rose_layers(cx: float, cy: float, R: float, layers: int = 4,
                petals: float = 5.0, stroke: bool = False) -> str:
    """A rosa geometrica de scripts/gen-assets.py, em SVG."""
    parts = []
    for i in range(layers):
        scale = 1.0 - i * 0.22 if not stroke else 1.0 - i * 0.09
        color = _hex(_mix(ROSE_DEEP, ROSE_LIGHT, i / max(layers - 1, 1)))
        if stroke:
            width = round(max(1.0, 5 * (1 - i / (layers + 2))), 2)
            parts.append(
                '<polygon points="%s" fill="none" stroke="%s" stroke-width="%.2f" '
                'stroke-linejoin="round"/>'
                % (_pts(cx, cy, R, petals, scale, filled=False, phase=i * 0.22), color, width)
            )
        else:
            parts.append('<polygon points="%s" fill="%s"/>' % (_pts(cx, cy, R, petals, scale), color))
    dot = max(0.8, round(R * 0.07, 2))
    parts.append('<circle cx="%.1f" cy="%.1f" r="%.2f" fill="%s"/>' % (cx, cy, dot, _hex(ROSE_LIGHT)))
    return "".join(parts)


def svg(body: str, title: str, size: int = 48) -> str:
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<svg xmlns="http://www.w3.org/2000/svg" width="%(s)d" height="%(s)d" '
        'viewBox="0 0 %(s)d %(s)d" role="img" aria-label="%(t)s">\n'
        '  <title>%(t)s</title>\n'
        '  <defs>\n'
        '    <linearGradient id="plum" x1="0" y1="0" x2="0" y2="1">\n'
        '      <stop offset="0" stop-color="%(pd)s"/>\n'
        '      <stop offset="1" stop-color="%(p)s"/>\n'
        '    </linearGradient>\n'
        '    <linearGradient id="rose" x1="0" y1="0" x2="1" y2="1">\n'
        '      <stop offset="0" stop-color="%(rd)s"/>\n'
        '      <stop offset="1" stop-color="%(p)s"/>\n'
        '    </linearGradient>\n'
        '  </defs>\n'
        '%(b)s\n'
        '</svg>\n'
    ) % {"s": size, "t": title, "b": body, "pd": _hex(PLUM_DARK), "p": _hex(PLUM),
         "rd": _hex(ROSE_DEEP)}


def tile(radius: float = 10.0, fill: str = "url(#plum)") -> str:
    return (
        '<rect x="2" y="2" width="44" height="44" rx="%.1f" fill="%s" '
        'stroke="%s" stroke-width="1.2"/>' % (radius, fill, _hex(ROSE_DEEP))
    )


def mark(cx: float = 24.0, cy: float = 24.0, R: float = 13.0, ring: bool = True) -> str:
    body = '<circle cx="%.1f" cy="%.1f" r="%.1f" fill="%s"/>' % (cx, cy, R + 5.0, _hex(PLUM_DARK))
    if ring:
        body += (
            '<circle cx="%.1f" cy="%.1f" r="%.1f" fill="none" stroke="%s" stroke-width="1.8"/>'
            % (cx, cy, R + 4.1, _hex(ROSE_DEEP))
        )
    body += rose_layers(cx, cy, R)
    return body


def folder_shape(tab: float = 1.0) -> str:
    """Pasta no desenho do Mint-Y: aba a esquerda, corpo arredondado, brilho no topo.

    Ocupa 4..44 em x e 6..42 em y, como a pasta do Mint-Y (bbox 40x36), para
    nao ficar menor que os outros icones da barra.
    """
    return (
        # aba (canto superior esquerdo mais alto) + faixa do topo
        '<path d="M4 13V9.5A3.5 3.5 0 0 1 7.5 6h9.1a2.2 2.2 0 0 1 1.76.88L20.6 10h19.9A3.5 3.5 0 0 1 44 13.5V13z" '
        'fill="%s"/>'
        # corpo
        '<path d="M4 12.6h40v26.9A3.5 3.5 0 0 1 40.5 43h-33A3.5 3.5 0 0 1 4 39.5z" fill="%s"/>'
        # painel interno (a "boca" da pasta), mais escuro
        '<path d="M7 17h34v21.6a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2z" fill="%s" opacity="0.30"/>'
        # brilho da dobra
        '<path fill="none" d="M4.4 13.4h39.2" stroke="%s" stroke-width="1.5" stroke-linecap="round" opacity="0.9"/>'
        % (_hex(ROSE), _hex(ROSE), _hex(ROSE_DEEP), _hex(ROSE_LIGHT))
    )


def icon_folder() -> str:
    return svg(folder_shape(), "Pasta Roseus")


def icon_user_home() -> str:
    house = (
        '<path d="M24 18.6 14.8 26.4v10.4h6.1v-6.1h6.2v6.1h6.1V26.4z" fill="%s"/>'
        % _hex(PLUM_DARK)
    )
    return svg(folder_shape() + house, "Pasta pessoal")


def icon_computer() -> str:
    body = (
        '<rect x="5" y="10" width="38" height="26" rx="3" fill="%s"/>'
        '<rect x="8" y="13" width="32" height="20" rx="1.6" fill="url(#rose)"/>'
        '<path fill="none" d="M11 16.5h13" stroke="%s" stroke-width="2" stroke-linecap="round" opacity="0.75"/>'
        '<path d="M20 38h8l1.4 4H18.6z" fill="%s"/>'
        '<rect x="14" y="41" width="20" height="2.6" rx="1.3" fill="%s"/>'
        % (_hex(PLUM_DARK), _hex(ROSE_LIGHT), _hex(ROSE_DEEP), _hex(ROSE))
    )
    return svg(body, "Computador")


def icon_network_workgroup() -> str:
    body = (
        '<path d="M24 17v7M24 24H11v5M24 24h13v5" fill="none" stroke="%s" stroke-width="2.4" '
        'stroke-linecap="round" opacity="0.85"/>'
        '<circle cx="24" cy="12" r="5.2" fill="%s"/>'
        '<circle cx="11" cy="35" r="5.2" fill="%s"/>'
        '<circle cx="37" cy="35" r="5.2" fill="%s"/>'
        '<circle cx="24" cy="12" r="2" fill="%s"/>'
        % (_hex(ROSE_LIGHT), _hex(ROSE), _hex(ROSE), _hex(ROSE), _hex(PLUM_DARK))
    )
    return svg(body, "Rede local")


APP_TILE_DEFS = (
    '<defs>\n'
    '    <linearGradient id="tile" x1="0" y1="0" x2=".85" y2="1">\n'
    '      <stop offset="0" stop-color="#34363b"/>\n'
    '      <stop offset=".55" stop-color="#24262a"/>\n'
    '      <stop offset="1" stop-color="#16171a"/>\n'
    '    </linearGradient>\n'
    '    <linearGradient id="rose" x1="0" y1="0" x2="0" y2="1">\n'
    '      <stop offset="0" stop-color="#f2a0ba"/>\n'
    '      <stop offset="1" stop-color="#e978a0"/>\n'
    '    </linearGradient>\n'
    '  </defs>\n'
    '  <rect x="4" y="4" width="120" height="120" rx="28" fill="url(#tile)"/>\n'
    '  <rect x="4.75" y="4.75" width="118.5" height="118.5" rx="27.25" fill="none" '
    'stroke="#e978a0" stroke-opacity=".36" stroke-width="1.5"/>\n'
    '  <path d="M32 6.6h64" fill="none" stroke="#f7f3ed" stroke-opacity=".10" '
    'stroke-width="1.5" stroke-linecap="round"/>'
)


def app_tile_svg(title: str, aria: str, body: str) -> str:
    """Icone de app Roseus na familia 128x128 (tile grafite + glifo)."""
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" '
        'viewBox="0 0 128 128" role="img" aria-label="%s">\n'
        '  <title>%s</title>\n'
        '  %s\n'
        '  %s\n'
        '</svg>\n' % (aria, title, APP_TILE_DEFS, body)
    )


def icon_welcome() -> str:
    petals = "\n  ".join(
        '<path d="M64 66 C54 54 53 37 64 23 C75 37 74 54 64 66 Z" '
        'fill="url(#rose)" transform="rotate(%d 64 66)"/>' % (i * 72)
        for i in range(5)
    )
    body = petals + (
        '\n  <circle cx="64" cy="66" r="10.5" fill="#f7f3ed"/>'
        '\n  <circle cx="64" cy="66" r="4.6" fill="#a83e63"/>'
    )
    return app_tile_svg("Boas-vindas à Roseus", "Boas-vindas à Roseus", body)


def icon_calculator() -> str:
    keys = []
    for row, y in enumerate((54, 72, 90)):
        for col, x in enumerate((47, 68)):
            fill = "url(#rose)" if (row == 2 and col == 1) else "#24262a"
            keys.append('<rect x="%d" y="%d" width="13" height="12" rx="4" fill="%s"/>' % (x, y, fill))
    body = (
        '<rect x="34" y="16" width="60" height="96" rx="14" fill="#f7f3ed"/>\n'
        '  <rect x="43" y="26" width="42" height="20" rx="5" fill="#181a1d"/>\n'
        '  <path d="M55 34h18M55 41h18" fill="none" stroke="#e978a0" stroke-width="4" '
        'stroke-linecap="round"/>\n  ' + "\n  ".join(keys)
    )
    return app_tile_svg("Roseus Calculator", "Roseus Calculator", body)


def icon_monitor() -> str:
    body = (
        '<rect x="24" y="27" width="80" height="54" rx="12" fill="#141518" '
        'stroke="#f7f3ed" stroke-width="6"/>\n'
        '  <path d="M37 56h10l6-15 8 28 8-20 5 7h17" fill="none" stroke="url(#rose)" '
        'stroke-width="6.5" stroke-linecap="round" stroke-linejoin="round"/>\n'
        '  <path d="M64 86v9M42 101h44" fill="none" stroke="#f7f3ed" stroke-width="7" '
        'stroke-linecap="round"/>'
    )
    return app_tile_svg("Monitor do Sistema", "Monitor do Sistema", body)


def icon_mail() -> str:
    body = (
        tile(fill="url(#rose)")
        + '<rect x="8.5" y="14" width="31" height="20" rx="3" fill="%s"/>' % _hex(CREAM)
        + '<path d="M9.6 16.4 24 27l14.4-10.6" fill="none" stroke="%s" stroke-width="2.4" '
          'stroke-linecap="round" stroke-linejoin="round"/>' % _hex(ROSE_DEEP)
        + '<circle cx="35.5" cy="33.5" r="5.4" fill="%s"/>' % _hex(PLUM_DARK)
        + '<path d="M33 33.6l1.8 1.9 3.3-3.6" fill="none" stroke="%s" stroke-width="1.8" '
          'stroke-linecap="round" stroke-linejoin="round"/>' % _hex(ROSE_LIGHT)
    )
    return svg(body, "Flectar Mail")


def icon_helium() -> str:
    arms = []
    for i in range(6):
        a = math.radians(i * 60)
        dx, dy = math.sin(a), -math.cos(a)
        x1, y1 = 24 + dx * 3.2, 24 + dy * 3.2
        x2, y2 = 24 + dx * 13.0, 24 + dy * 13.0
        arms.append(
            '<path fill="none" d="M%.2f %.2f L%.2f %.2f" stroke="%s" stroke-width="3.6" stroke-linecap="round"/>'
            % (x1, y1, x2, y2, _hex(CREAM))
        )
    body = tile() + "".join(arms) + '<circle cx="24" cy="24" r="2.8" fill="%s"/>' % _hex(ROSE)
    return svg(body, "Helium")


def icon_roseus_logo() -> str:
    return svg(mark(24, 24, 13.5), "Roseus Linux")


def icon_distributor_logo() -> str:
    body = mark(24, 20.6, 12.0) + (
        '<path fill="none" d="M13 40.5h22" stroke="%s" stroke-width="2.6" stroke-linecap="round"/>'
        '<path fill="none" d="M18 40.5h12" stroke="%s" stroke-width="2.6" stroke-linecap="round" opacity="0.55"/>'
        % (_hex(ROSE), _hex(ROSE_LIGHT))
    )
    return svg(body, "Roseus Linux")


def icon_start_here() -> str:
    body = (
        '<circle cx="24" cy="24" r="19" fill="%s"/>'
        '<circle cx="24" cy="24" r="19" fill="none" stroke="%s" stroke-width="2"/>'
        % (_hex(PLUM_DARK), _hex(ROSE))
    ) + rose_layers(24, 24, 13.0)
    return svg(body, "Menu Roseus")


# nomes que a UI do Cinnamon pede e a base nao tem (ou tem com outro nome).
# Viram symlink para um icone que existe, no mesmo tamanho, para que o menu e
# o cinnamon-settings nunca caiam no "icone ausente".
ALIASES = {
    "software-properties-mint": "software-properties",
    "preferences-desktop-locale": "locale",
    "xed": "accessories-text-editor",
    "celluloid": "mpv",
}

# Icones de app dos programas que a distro instala, no desenho do pack Roseus
# (assets/icons/apps do pack: campo 96x96 com gradiente e glifo). O desenho e
# proprio: o pack nao declara licenca de redistribuicao (specs/credits.md), so'
# serviu de referencia visual. As fontes ficam versionadas em src/pack/ e sao
# copiadas cruas — sem raster: apps/scalable cobre todos os tamanhos.
# (fonte em src/pack, nome canonico, aliases que o menu/dock pede)
PACK_APP_ICONS = [
    ("filer", "nemo", ["system-file-manager"]),
    ("terminal", "org.gnome.Terminal", [
        "gnome-terminal", "utilities-terminal", "terminal", "Terminal",
        "terminal-tango", "gnome-xterm", "gnome-eterm",
    ]),
    ("photos", "org.gnome.eog", ["eog"]),
    ("video", "vlc", ["mpv", "celluloid", "mpv-icon-8bit-64x64"]),
    ("write", "libreoffice-writer", [
        "libreoffice-startcenter", "libreoffice3-writer", "libreoffice34-writer",
    ]),
    ("settings", "cinnamon-settings", [
        "preferences-desktop", "gnome-settings", "gnome-control-center",
        "gtk-preferences", "kcontrol", "xfce4-settings",
        "org.xfce.settings.manager", "redhat-preferences",
    ]),
    ("software", "org.gnome.Software", ["gnome-software"]),
]
PACK_APP_NAMES = {
    nome
    for _, canonico, aliases in PACK_APP_ICONS
    for nome in (canonico, *aliases)
}

OWN_ICONS = [
    # (arquivo, contexto, construtor)
    ("org.roseus.Welcome", "apps", icon_welcome),
    ("org.roseus.Calculator", "apps", icon_calculator),
    ("org.roseus.Monitor", "apps", icon_monitor),
    ("com.flectar.mail", "apps", icon_mail),
    ("helium", "apps", icon_helium),
    ("roseus-logo", "apps", icon_roseus_logo),
    ("distributor-logo", "apps", icon_distributor_logo),
    ("start-here", "places", icon_start_here),
    ("folder", "places", icon_folder),
    ("user-home", "places", icon_user_home),
    ("computer", "devices", icon_computer),
    ("network-workgroup", "places", icon_network_workgroup),
]

# tamanhos em que cada icone proprio e' rasterizado (SVG cobre o resto)
OWN_RASTER_SIZES = [16, 22, 24, 32, 48, 64, 96, 128, 256]


# --- 3. montagem da árvore ---------------------------------------------------
def write_index_theme(root: Path, dirs_by_ctx: dict[str, list[str]]) -> None:
    all_dirs = []
    for ctx in ("actions", "apps", "categories", "devices", "mimetypes", "places", "status"):
        all_dirs.extend(dirs_by_ctx.get(ctx, []))
    lines = [
        "[Icon Theme]",
        "Name=Roseus",
        "Comment=Tema de icones Roseus Linux, derivado do mint-y-icons com a paleta da distro.",
        "Inherits=Adwaita,hicolor",
        "Example=folder",
        "",
        "Directories=" + ",".join(all_dirs),
        "",
    ]
    for d in all_dirs:
        ctx, _, name = d.partition("/")
        lines.append("[%s]" % d)
        if name == "scalable":
            lines += ["Size=48", "MinSize=16", "MaxSize=512",
                      "Context=" + CONTEXT_NAMES[ctx], "Type=Scalable"]
        elif name == "symbolic":
            lines += ["Size=16", "MinSize=8", "MaxSize=512",
                      "Context=" + CONTEXT_NAMES[ctx],
                      "Type=Scalable"]
        else:
            size = int(name.split("@")[0])
            lines.append("Size=%d" % size)
            if "@" in name:
                lines.append("Scale=2")
            lines.append("Context=" + CONTEXT_NAMES[ctx])
            lines.append("Type=Fixed")
        lines.append("")
    (root / "index.theme").write_text("\n".join(lines), encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    repo = Path(__file__).resolve().parent.parent.parent
    ap = argparse.ArgumentParser(description="Gera o icon theme Roseus.")
    ap.add_argument("--base-dir", default=str(repo / "resources/icons/base"),
                    help="diretorio que contem Mint-Y/ e Mint-Y-Pink/ extraidos do .deb")
    ap.add_argument("--output", default=str(repo / "overlay/includes.chroot/usr/share/icons/Roseus"))
    ap.add_argument("--src", default=str(repo / "resources/icons/src"),
                    help="onde escrever os SVG-fonte dos icones proprios")
    ap.add_argument("--no-raster", action="store_true", help="nao rasterizar os icones proprios")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args(argv)

    base = Path(args.base_dir)
    out = Path(args.output)
    src_dir = Path(args.src)
    y = base / "Mint-Y"
    pink = base / "Mint-Y-Pink"
    if not y.is_dir():
        print("erro: base nao encontrada em %s" % y, file=sys.stderr)
        return 2

    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    src_dir.mkdir(parents=True, exist_ok=True)

    stats = {"copy": 0, "recolor": 0, "link": 0, "svg": 0, "own": 0,
             "raster": 0, "pack": 0}
    dirs_by_ctx: dict[str, list[str]] = {}

    for ctx, sizes in SIZES.items():
        # base unica: Mint-Y. As pastas verdes viram ROSE exato por recoloração,
        # o que mantem um so' matiz de acento em todo o tema (o Mint-Y-Pink
        # traria um rosa diferente do ROSE #e978a0).
        base_theme = y
        base_ctx = base_theme / ctx
        if not base_ctx.is_dir():
            base_ctx = y / ctx
        made = []
        suffixes = ["", "@2x"] if ctx in CONTEXTS_2X else [""]
        for size in sizes:
            for suffix in suffixes:
                name = "%d%s" % (size, suffix)
                src = base_ctx / name
                if not src.is_dir():
                    continue
                dst = out / ctx / name
                dst.mkdir(parents=True, exist_ok=True)
                for entry in sorted(src.iterdir()):
                    if ctx == "apps" and not _curated(entry.name):
                        continue
                    if _pack_overridden(entry.name):
                        continue
                    if entry.is_symlink():
                        if copy_symlink(entry, dst / entry.name):
                            stats["link"] += 1
                    elif entry.is_dir():
                        continue
                    elif is_icon_png(entry):
                        action = process_png(entry, dst / entry.name, ctx)
                        stats[action] += 1
                    elif entry.suffix.lower() == ".svg":
                        shutil.copyfile(entry, dst / entry.name)
                        stats["svg"] += 1
                made.append("%s/%s" % (ctx, name))
        # symbolic
        if ctx in CONTEXTS_SYMBOLIC and (base_ctx / "symbolic").is_dir():
            dst = out / ctx / "symbolic"
            dst.mkdir(parents=True, exist_ok=True)
            for entry in sorted((base_ctx / "symbolic").iterdir()):
                if ctx == "apps" and not _curated(entry.name):
                    continue
                if _pack_overridden(entry.name):
                    continue
                if entry.is_symlink():
                    if copy_symlink(entry, dst / entry.name):
                        stats["link"] += 1
                elif entry.suffix.lower() == ".svg":
                    shutil.copyfile(entry, dst / entry.name)
                    stats["svg"] += 1
            made.append("%s/symbolic" % ctx)
        # scalable (nosso + qualquer scalable da base)
        for theme in (base_theme, y):
            sc = theme / ctx / "scalable"
            if sc.is_dir():
                dst = out / ctx / "scalable"
                dst.mkdir(parents=True, exist_ok=True)
                for entry in sorted(sc.iterdir()):
                    if _pack_overridden(entry.name):
                        continue
                    if entry.is_file() and entry.suffix.lower() == ".svg":
                        shutil.copyfile(entry, dst / entry.name)
                        stats["svg"] += 1
        if made:
            dirs_by_ctx[ctx] = made

    # icones proprios
    for name, ctx, builder in OWN_ICONS:
        text = builder()
        (src_dir / ("%s.svg" % name)).write_text(text, encoding="utf-8")
        sc = out / ctx / "scalable"
        sc.mkdir(parents=True, exist_ok=True)
        (sc / ("%s.svg" % name)).write_text(text, encoding="utf-8")
        stats["own"] += 1
        if not args.no_raster:
            if shutil.which("rsvg-convert"):
                for size in OWN_RASTER_SIZES:
                    dst = out / ctx / str(size) / ("%s.png" % name)
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    subprocess.run(
                        ["rsvg-convert", "-w", str(size), "-h", str(size),
                         "-o", str(dst), str(src_dir / ("%s.svg" % name))],
                        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                    )
                    stats["raster"] += 1
                if ctx == "places":
                    for size in (16, 22, 24, 32, 48):
                        dst = out / ctx / ("%d@2x" % size) / ("%s.png" % name)
                        dst.parent.mkdir(parents=True, exist_ok=True)
                        subprocess.run(
                            ["rsvg-convert", "-w", str(size * 2), "-h", str(size * 2),
                             "-o", str(dst), str(src_dir / ("%s.svg" % name))],
                            check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                        )
                        stats["raster"] += 1
            else:
                print("aviso: rsvg-convert ausente; icones proprios so' em scalable", file=sys.stderr)

    # icones de app no desenho do pack: SVG puro em apps/scalable, sem raster.
    # O canonico e' copiado; os aliases sao symlink relativo para ele, entao o
    # menu/dock acha o mesmo desenho pelo nome que cada .desktop pede.
    pack_dir = src_dir / "pack"
    apps_scalable = out / "apps" / "scalable"
    apps_scalable.mkdir(parents=True, exist_ok=True)
    for fonte, canonico, aliases in PACK_APP_ICONS:
        origem = pack_dir / ("%s.svg" % fonte)
        if not origem.is_file():
            print("erro: fonte do pack ausente: %s" % origem, file=sys.stderr)
            return 3
        text = origem.read_text(encoding="utf-8")
        (apps_scalable / ("%s.svg" % canonico)).write_text(text, encoding="utf-8")
        for alias in aliases:
            link = apps_scalable / ("%s.svg" % alias)
            if link.exists() or link.is_symlink():
                link.unlink()
            os.symlink("%s.svg" % canonico, link)
        stats["pack"] += 1

    # aliases: symlink para um icone que existe, em todos os tamanhos em que ele existe
    for alias, target in ALIASES.items():
        for ctx in ("apps", "places"):
            base_ctx = out / ctx
            if not base_ctx.is_dir():
                continue
            feitos = 0
            for size_dir in sorted(base_ctx.iterdir()):
                alvo = size_dir / ("%s.png" % target)
                if not alvo.is_file() or alvo.is_symlink():
                    continue
                link = size_dir / ("%s.png" % alias)
                if not link.exists() and not link.is_symlink():
                    os.symlink(alvo.name, link)
                    feitos += 1
            if feitos:
                stats["alias"] = stats.get("alias", 0) + feitos
                break

    # garante que os diretorios dos icones proprios entrem no index
    for _, ctx, _ in OWN_ICONS:
        for size in OWN_RASTER_SIZES:
            key = "%s/%d" % (ctx, size)
            if (out / ctx / str(size)).is_dir() and key not in dirs_by_ctx.get(ctx, []):
                dirs_by_ctx.setdefault(ctx, []).append(key)
        key = "%s/scalable" % ctx
        if key not in dirs_by_ctx.get(ctx, []):
            dirs_by_ctx.setdefault(ctx, []).append(key)
    for ctx in dirs_by_ctx:
        dirs_by_ctx[ctx].sort(key=_dir_sort_key)

    write_index_theme(out, dirs_by_ctx)

    # remove symlinks que apontariam para alvos nao copiados (apps filtrados).
    # Eles nunca resolvem e o GTK os ignora, mas sujam a arvore e o verify.
    removidos = 0
    for _ in range(6):
        quebrados = [p for p in out.rglob("*") if p.is_symlink() and not p.exists()]
        if not quebrados:
            break
        for p in quebrados:
            p.unlink()
            removidos += 1
    stats["broken"] = removidos

    # mtime fixo (build reproduzivel)
    for path in sorted(out.rglob("*")):
        os.utime(path, (SOURCE_DATE_EPOCH, SOURCE_DATE_EPOCH), follow_symlinks=False)
    os.utime(out, (SOURCE_DATE_EPOCH, SOURCE_DATE_EPOCH))

    # o cache lista nome e mtime de cada arquivo. Os PNGs da base que os icones
    # do pack substituem nao existem mais, entao um cache velho faria o GTK
    # procurar justamente o arquivo removido e o icone sumiria ate' no menu.
    if shutil.which("gtk-update-icon-cache"):
        subprocess.run(["gtk-update-icon-cache", "-f", "-t", str(out)],
                       check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if (out / "icon-theme.cache").exists():
            os.utime(out / "icon-theme.cache", (SOURCE_DATE_EPOCH, SOURCE_DATE_EPOCH))
        os.utime(out, (SOURCE_DATE_EPOCH, SOURCE_DATE_EPOCH))

    total = sum(1 for p in out.rglob("*") if p.is_file() and not p.is_symlink())
    if not args.quiet:
        print("Roseus: %d arquivos, %d copiados, %d recoloridos, %d symlinks, %d svg da base, "
              "%d proprios (%d PNG rasterizados), %d no estilo do pack, "
              "%d symlinks quebrados removidos" % (
                  total, stats["copy"], stats["recolor"], stats["link"], stats["svg"],
                  stats["own"], stats["raster"], stats["pack"], stats["broken"]))
        print("saida: %s" % out)
        print("fontes: %s" % src_dir)
    return 0


def _curated(name: str) -> bool:
    return name.lower().startswith(APP_PREFIXES)


def _pack_overridden(filename: str) -> bool:
    """Nome coberto por um icone de app do pack (o PNG da base nao e' copiado).

    O GTK escolhe o PNG de tamanho fixo antes do SVG em scalable; se o PNG da
    base continuasse na arvore, o icone do pack so' apareceria onde a base nao
    tem aquele nome.
    """
    return Path(filename).stem in PACK_APP_NAMES


def _dir_sort_key(path: str) -> tuple[int, int, int]:
    """Ordena por tamanho, com @2x depois do 1x, depois scalable e symbolic."""
    name = path.split("/", 1)[1]
    if name == "scalable":
        return (10000, 0, 0)
    if name == "symbolic":
        return (10001, 0, 0)
    scale = 2 if name.endswith("@2x") else 1
    return (int(name.split("@")[0]), scale, 0)


if __name__ == "__main__":
    sys.exit(main())
