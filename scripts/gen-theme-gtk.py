#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Gera o tema GTK do Roseus a partir do Adwaita embutido na libgtk.

Uso:
    python3 scripts/gen-theme-gtk.py --out DIR

DIR recebe gtk-3.0/{gtk.css,gtk-dark.css} e gtk-4.0/{gtk.css,gtk-dark.css}.
O default de --out e o diretorio do tema dentro do overlay do repositorio.

Por que derivar do Adwaita: o Adwaita do GTK3 e um CSS de ~2000 regras que cobre
todos os widgets do GTK3. Reescrever isso a mao produz um tema pior e incompleto.
O procedimento (o mesmo de Mint-Y, Arc e Numix) e extrair o CSS do gresource da
libgtk e sobrescrever a paleta. O roseus faz a substituicao de forma deterministica
para o resultado ser reproduzivel: mesmas entradas -> mesmo arquivo, byte a byte.

O CSS gerado e versionado no repo (overlay/...), entao a build da ISO nao precisa
de libgtk instalada. Este script existe para que a derivacao seja auditavel e
reproduzivel, nao para rodar no CI.
"""

import argparse
import os
import re
import subprocess
import sys

# ---------------------------------------------------------------- paleta ----

# Fonte: tokens/tokens.css do Roseus Design Pack (aparencia escura), com o
# acento rosa do Roseus Seda (#e978a0). O GTK consome so estas cores:
# superficies neutras, rosa de marca/acento, azul de link e os semanticos.
# Nenhum cinza novo e inventado aqui.
INK = "#0e0e10"
ROSE = "#e978a0"
ROSE_SOFT = "#f2a0bd"
ROSE_STRONG = "#bd6383"  # mix(ROSE, INK, 0.20); 4.85:1 com tinta
BLUE = "#0a84ff"
BLUE_SOFT = "#5aa9ff"
RED = "#ff453a"
AMBER = "#ffb224"
GREEN = "#34c759"

BG_WINDOW = "#24262a"
BG_CHROME = "#232428"
BG_CONTENT = "#212327"
BG_SIDEBAR = "#1f2125"
BG_CARD = "#34363b"
BG_FIELD = "#303238"
BG_ELEVATED = "#383a40"
BG_HOVER = "#2c2e33"
BG_SELECTED = "#3b3e45"
TEXT = "#f2f3f5"
TEXT_2 = "#9a9ca3"
TEXT_3 = "#70727a"
TEXT_4 = "#55575e"


def _rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def _hex(rgb):
    return "#%02x%02x%02x" % tuple(max(0, min(255, round(v))) for v in rgb)


def mix(a, b, t):
    """Mistura linear em sRGB. t=0 -> a, t=1 -> b."""
    ca, cb = _rgb(a), _rgb(b)
    return _hex([ca[i] + (cb[i] - ca[i]) * t for i in range(3)])


def shade(c, f):
    """Clareia (f>1) ou escurece (f<1) mantendo o matiz."""
    return _hex([v * f for v in _rgb(c)])


# superficies, do mais fundo ao mais alto
BG_DEEP = BG_SIDEBAR
BG = BG_WINDOW
BG_RAISED = BG_CARD
BASE = BG_CONTENT
BASE_DEEP = mix(BG_SIDEBAR, INK, 0.35)
SURFACE_HI = BG_HOVER
# O token de borda e branco translucido; sobre as superficies escuras ele vira
# um cinza quente opaco, porque o GTK3 nao compoe alpha() em todo widget.
BORDER = mix(BG_WINDOW, "#ffffff", 0.09)
BORDER_STRONG = mix(BG_WINDOW, "#ffffff", 0.16)
BORDER_DARK = mix(BG_WINDOW, "#000000", 0.30)
INSENSITIVE_BG = mix(BG, BG_CARD, 0.30)
INSENSITIVE_FG = mix(TEXT_2, BG, 0.12)  # mais apagado que TEXT_2, ainda 4.6:1
INSENSITIVE_BASE = mix(BASE, BG_CARD, 0.30)

# semanticos: derivados dos acentos do pack, sempre legiveis sobre BG.
ERROR_FG = mix(RED, TEXT, 0.35)      # 6.2:1 sobre BG
ERROR_BG = mix(RED, INK, 0.55)
WARNING_FG = mix(AMBER, TEXT, 0.30)  # 9.6:1 sobre BG
WARNING_BG = mix(AMBER, INK, 0.55)
SUCCESS_FG = mix(GREEN, TEXT, 0.30)  # 8.2:1 sobre BG
SUCCESS_BG = mix(GREEN, INK, 0.55)

# Linha selecionada usa --bg-selected (neutro), nao o azul: texto sobre
# #0a84ff ficaria em 3.6:1. SELECTED_* alimenta tambem o mapa do Adwaita.
SELECTED = BG_SELECTED
SELECTED_HOVER = mix(BG_SELECTED, TEXT, 0.10)
SELECTED_ACTIVE = mix(BG_SELECTED, INK, 0.25)
SELECTED_FG = TEXT

# CTA de marca: rosa do Roseus Seda com tinta (7.0:1). Branco sobre rosa fica
# em 2.6:1, entao o texto do botao e sempre a tinta.
CTA = ROSE
CTA_HOVER = ROSE_SOFT
# pressionado e um tom mais fechado (4.85:1 com tinta), ainda AA.
CTA_ACTIVE = ROSE_STRONG
CTA_FG = INK

# Controles ligados (check, switch, escala, progresso): o mesmo rosa, com
# glifo/slider em tinta para passar AA.
CONTROL = ROSE
CONTROL_HOVER = ROSE_SOFT
CONTROL_ACTIVE = ROSE_STRONG
CONTROL_FG = INK

LINK = BLUE_SOFT
TOOLTIP_BG = TEXT
TOOLTIP_FG = INK
INFO_BG = mix(BLUE, INK, 0.65)
INFO_FG = TEXT

RADIUS = "6px"  # --r-sm do pack; o check de tema exige um raio unico


# --------------------------------------------------- mapa Adwaita -> Roseus --

# Cores literais do adwaita-dark do GTK3 com o papel que exercem. A chave e a
# cor do Adwaita; o valor, a cor Roseus equivalente.
COLOR_MAP = {
    # --- superficies ---
    "#353535": BG,
    "#323232": BG_RAISED,
    "#303030": mix(BG, BASE, 0.5),
    "#313131": BASE,
    "#2d2d2d": BASE,
    "#2f2f2f": BG_RAISED,
    "#2e2e2e": mix(BG_RAISED, BG_ELEVATED, 0.4),
    "#2b2b2b": mix(BG_RAISED, BG_ELEVATED, 0.25),
    "#2a2a2a": mix(BG_RAISED, BG_ELEVATED, 0.15),
    "#282828": mix(BG_RAISED, BG_ELEVATED, 0.10),
    "#262626": mix(BG_ELEVATED, BG_CHROME, 0.45),
    "#252525": BG_DEEP,
    "#232323": mix(BG_ELEVATED, BG_CHROME, 0.62),
    "#222222": mix(BG_ELEVATED, BG_CHROME, 0.68),
    "#202020": mix(BG_ELEVATED, BG_CHROME, 0.75),
    "#1e1e1e": BASE_DEEP,
    "#1b1b1b": mix(BG_CHROME, "#000000", 0.30),
    "#141414": mix(BG_CHROME, "#000000", 0.45),
    "#111111": mix(BG_CHROME, "#000000", 0.55),
    "#070707": BORDER_DARK,
    "#020202": mix(BG_CHROME, "#000000", 0.70),
    "#3c3c3c": mix(BG_ELEVATED, TEXT_2, 0.30),
    "#3f3f3f": SURFACE_HI,
    "#404040": SURFACE_HI,
    "#424242": mix(SURFACE_HI, TEXT_2, 0.12),
    "#444444": mix(SURFACE_HI, TEXT_2, 0.22),
    "#4c4c4c": mix(SURFACE_HI, TEXT_2, 0.32),
    "#4e4e4e": mix(SURFACE_HI, TEXT_2, 0.40),
    "#3a3a3a": mix(BG_ELEVATED, TEXT_2, 0.25),
    "#373737": mix(BG_RAISED, TEXT_2, 0.10),
    "#3e3b37": mix(BG_ELEVATED, WARNING_FG, 0.12),
    "#44403b": mix(BG_ELEVATED, WARNING_FG, 0.18),
    # --- texto ---
    "#eeeeec": TEXT,
    "#ffffff": TEXT,
    "#f7f7f7": TEXT,
    "#d6d6d6": mix(TEXT, TEXT_2, 0.45),
    "#dbdbd9": mix(TEXT, TEXT_2, 0.40),
    "#c9c9c7": mix(TEXT, TEXT_2, 0.55),
    "#c7c7c6": mix(TEXT, TEXT_2, 0.55),
    "#bebebd": mix(TEXT, TEXT_2, 0.62),
    "#a7a7a7": TEXT_2,
    "#a4a4a3": TEXT_2,
    "#919190": INSENSITIVE_FG,
    "#8e8e8d": mix(INSENSITIVE_FG, TEXT_2, 0.25),
    "#8a8a89": mix(INSENSITIVE_FG, BG_ELEVATED, 0.20),
    "#878786": mix(INSENSITIVE_FG, BG_ELEVATED, 0.30),
    "#7e7e7d": mix(INSENSITIVE_FG, BG_ELEVATED, 0.40),
    "#747473": mix(INSENSITIVE_FG, BG_ELEVATED, 0.50),
    "#737373": mix(INSENSITIVE_FG, BG_ELEVATED, 0.52),
    "#6c6c6c": mix(INSENSITIVE_FG, BG_ELEVATED, 0.60),
    "#636362": mix(INSENSITIVE_FG, BG_ELEVATED, 0.68),
    "#606060": mix(INSENSITIVE_FG, BG_ELEVATED, 0.72),
    "#5b5b5b": mix(INSENSITIVE_FG, BG_CHROME, 0.45),
    "#5a5a59": mix(INSENSITIVE_FG, BG_CHROME, 0.50),
    "#545453": mix(INSENSITIVE_FG, BG_CHROME, 0.60),
    # --- selecao (azul do Adwaita -> --bg-selected do pack) ---
    "#15539e": SELECTED,
    "#155099": SELECTED_ACTIVE,
    "#1655a2": SELECTED_HOVER,
    "#16447c": shade(SELECTED, 0.82),
    "#143f73": shade(SELECTED, 0.76),
    "#103e75": shade(SELECTED, 0.72),
    "#0f3b71": shade(SELECTED, 0.68),
    "#092444": shade(SELECTED, 0.45),
    "#194d8d": shade(SELECTED, 0.88),
    "#1961b9": SELECTED_HOVER,
    "#185cb0": SELECTED_HOVER,
    "#1b6acb": SELECTED_HOVER,
    "#1e74dd": mix(SELECTED, BLUE, 0.35),
    "#1f76e1": mix(SELECTED, BLUE, 0.38),
    "#3181e3": mix(SELECTED, BLUE, 0.45),
    "#3584e4": BLUE,
    "#2b62a6": mix(SELECTED, BLUE, 0.22),
    "#124787": shade(SELECTED, 0.80),
    "#185fb4": mix(SELECTED, BLUE, 0.20),
    "#1b68c6": mix(SELECTED, BLUE, 0.28),
    # texto sobre acento (azuis claros do Adwaita)
    "#d7e6fa": TEXT,
    "#eff5fd": TEXT,
    "#d0ddec": mix(TEXT, BLUE_SOFT, 0.4),
    "#d0dae5": mix(TEXT, BLUE_SOFT, 0.3),
    "#b9cbe2": mix(TEXT, BLUE_SOFT, 0.5),
    "#a4c4ea": mix(TEXT, BLUE_SOFT, 0.6),
    "#8aa9ce": mix(BLUE_SOFT, BLUE, 0.45),
    "#8ca6c6": mix(BLUE_SOFT, BLUE, 0.40),
    "#9cafc5": mix(BLUE_SOFT, BLUE, 0.35),
    "#a1b2c7": mix(BLUE_SOFT, BLUE, 0.30),
    "#7398c5": mix(BLUE_SOFT, SELECTED, 0.45),
    "#6885aa": mix(BLUE_SOFT, SELECTED, 0.30),
    "#6a8bb5": mix(BLUE_SOFT, SELECTED, 0.35),
    "#629fea": mix(BLUE_SOFT, BLUE, 0.55),
    "#4f7aaf": mix(SELECTED, BLUE_SOFT, 0.30),
    # --- destrutivo / erro ---
    "#cc0000": ERROR_FG,
    "#b2161d": ERROR_BG,
    "#b7161d": mix(ERROR_BG, ERROR_FG, 0.20),
    "#ae151c": mix(ERROR_BG, ERROR_FG, 0.10),
    "#8a1116": shade(ERROR_BG, 0.80),
    "#8c161c": shade(ERROR_BG, 0.82),
    "#84151a": shade(ERROR_BG, 0.75),
    "#851015": shade(ERROR_BG, 0.62),
    "#570b0e": shade(ERROR_BG, 0.45),
    "#1a0000": shade(ERROR_BG, 0.30),
    "#b5686b": mix(ERROR_FG, TEXT_2, 0.45),
    # --- aviso / sucesso ---
    "#f57900": WARNING_FG,
    "#432100": shade(WARNING_BG, 0.45),
    "#4e9a06": SUCCESS_FG,
    "#26ab62": SUCCESS_FG,
}

# rgba() com triplas do Adwaita -> equivalente Roseus. O alfa e preservado.
RGBA_MAP = {
    (238, 238, 236): _rgb(TEXT),
    (255, 255, 255): _rgb(BLUE_SOFT),
    (21, 83, 158): _rgb(SELECTED),
    (15, 59, 113): _rgb(shade(SELECTED, 0.68)),
    (53, 53, 53): _rgb(BG),
    (38, 38, 38): _rgb(mix(BG_ELEVATED, BG_CHROME, 0.45)),
    (32, 32, 32): _rgb(BG_CHROME),
    (2, 2, 2): (2, 2, 2),
    (68, 68, 68): _rgb(SURFACE_HI),
    (58, 58, 57): _rgb(mix(BG_ELEVATED, BG_CHROME, 0.30)),
    (90, 90, 90): _rgb(TEXT_2),
}


def map_colors(css):
    """Troca as cores literais do Adwaita pela paleta Roseus."""
    # 6 digitos apenas: '#add-color-button' e um seletor, nao uma cor.
    def hex_sub(m):
        lit = m.group(0).lower()
        return COLOR_MAP.get(lit, lit) or lit

    css = re.sub(r"#[0-9a-fA-F]{6}\b", hex_sub, css)

    def rgba_sub(m):
        r, g, b = int(m.group(1)), int(m.group(2)), int(m.group(3))
        alpha = m.group(4)
        triple = RGBA_MAP.get((r, g, b))
        if triple is None:
            return m.group(0)
        return "rgba(%d, %d, %d, %s)" % (triple[0], triple[1], triple[2], alpha)

    css = re.sub(
        r"rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)", rgba_sub, css
    )
    return css


# -------------------------------------------- troca de assets por CSS puro --

# O Adwaita do GTK3 desenha check/radio/slider com PNGs GdkPixdata embutidos na
# libgtk. Esses arquivos nao existem em disco como PNG valido, entao nao da para
# copia-los para assets/. Trocamos por equivalentes em CSS puro + icones
# simbolicos do tema de icones, que se recolorem com a cor do texto.
ASSET_RULES = [
    # check marcado / indeterminado
    (
        r"check:checked\s*\{[^}]*\}",
        "check:checked {\n"
        "  -gtk-icon-source: -gtk-icontheme(\"object-select-symbolic\");\n"
        "}",
    ),
    (
        r"check:indeterminate\s*\{[^}]*\}",
        "check:indeterminate {\n"
        "  -gtk-icon-source: -gtk-icontheme(\"radio-mixed-symbolic\");\n"
        "}",
    ),
    (
        r"treeview\.view radio:checked:selected,\s*radio:checked\s*\{[^}]*\}",
        "treeview.view radio:checked:selected, radio:checked {\n"
        "  -gtk-icon-source: -gtk-icontheme(\"radio-checked-symbolic\");\n"
        "}",
    ),
    (
        r"treeview\.view radio:indeterminate:selected,\s*radio:indeterminate\s*\{[^}]*\}",
        "treeview.view radio:indeterminate:selected, radio:indeterminate {\n"
        "  -gtk-icon-source: -gtk-icontheme(\"radio-mixed-symbolic\");\n"
        "}",
    ),
]

# Regras que dependem de PNG/GdkPixdata embutido na libgtk: removidas do base e
# substituidas por equivalentes em CSS puro. O Adwaita guarda esses assets como
# GdkPixdata dentro da .so — nao existem como PNG valido em disco, e referenciar
# um caminho inexistente faz o GTK3 pintar o marcador de imagem quebrada
# (retangulos #ff0000) no lugar do check/radio/slider.
ASSET_RULE_RE = re.compile(
    r"^[^\n{}]*\{[^}]*url\(\"?assets/[^}]*\}\s*$",
    re.M,
)


def strip_asset_rules(css):
    """Remove toda regra cujo corpo usa assets/ (PNG do Adwaita)."""
    css = ASSET_RULE_RE.sub("", css)
    for pattern, repl in ASSET_RULES:
        css = re.sub(pattern, repl, css, count=1)
    return css


def normalize_radius(css):
    """Raio unico de 6px. Circulos (50%/100%/9999px) ficam intactos."""

    def sub(m):
        v = m.group(1).strip()
        if v in ("0", "50%", "100%", "9999px"):
            return m.group(0)
        parts = v.split()
        out = []
        for p in parts:
            if p == "0":
                out.append("0")
            elif p in ("50%", "100%", "9999px"):
                out.append(p)
            else:
                out.append(RADIUS)
        return "border-radius: " + " ".join(out) + ";"

    return re.sub(r"border-radius:\s*([^;]+);", sub, css)


def normalize_shadow_radius(css):
    """-gtk-outline-radius do GTK3 tambem passa a 6px para casar com a borda."""
    return re.sub(r"-gtk-outline-radius:\s*[^;]+;", "-gtk-outline-radius: %s;" % RADIUS, css)


# ------------------------------------------------------- bloco de polimento --

# O que o Adwaita nao expressa so com cor: estados completos de hover/active/
# checked/insensitive/focus, bordas visiveis, headerbar, tabs, menus, etc.
# Sem este bloco o tema "so troca o fundo" e o resto continua com cara de Adwaita.
POLISH_GTK3 = """
/*************************** Roseus: estados e acabamento * */

/* Foco visivel: 2px de azul em todo widget focavel. O Adwaita usa outline
   tracejado de 1px, que some num fundo escuro. */
*:focus {
  outline-style: solid;
  outline-width: 2px;
  outline-offset: -2px;
  outline-color: alpha(@roseus_rose, 0.75);
  -gtk-outline-radius: 6px;
}

button:focus,
entry:focus,
spinbutton:focus,
check:focus,
radio:focus,
scale:focus,
switch:focus,
treeview.view:focus,
row:focus,
menuitem:focus {
  outline-color: @roseus_rose;
}

/* ---- botoes: repouso, hover, active, checked, insensitive ---- */
button {
  color: @roseus_text;
  border-color: @roseus_border;
  border-bottom-color: @roseus_border_dark;
  background-image: linear-gradient(to top, @roseus_bg_card 2px, shade(@roseus_bg_card, 1.08));
  text-shadow: none;
}

button:hover {
  color: @roseus_text;
  border-color: @roseus_border_strong;
  background-image: linear-gradient(to top, shade(@roseus_bg_hover, 0.95), @roseus_bg_hover);
}

button:active,
button:checked {
  color: @roseus_text;
  border-color: @roseus_border_strong;
  background-image: image(@roseus_selected_active);
  box-shadow: inset 0 1px 2px alpha(@roseus_ink, 0.55);
}

button:active:hover,
button:checked:hover {
  background-image: image(@roseus_selected);
}

button:disabled {
  color: @roseus_insensitive_fg;
  border-color: @roseus_border_dark;
  background-image: image(@roseus_insensitive_bg);
  text-shadow: none;
}

button:disabled label,
button:disabled image {
  color: inherit;
}

button.flat,
button.titlebutton,
button.sidebar-button {
  background-image: none;
  background-color: transparent;
  border-color: transparent;
  text-shadow: none;
}

button.flat:hover,
button.titlebutton:hover {
  background-color: alpha(@roseus_rose, 0.14);
  border-color: alpha(@roseus_rose, 0.30);
}

button.flat:active,
button.flat:checked,
button.titlebutton:active {
  background-color: alpha(@roseus_rose_strong, 0.55);
  border-color: alpha(@roseus_rose, 0.45);
}

button.circular {
  border-radius: 9999px;
  -gtk-outline-radius: 9999px;
}

button.suggested-action {
  color: @roseus_cta_fg;
  border-color: shade(@roseus_cta, 0.72);
  border-bottom-color: shade(@roseus_cta, 0.55);
  background-image: linear-gradient(to top, @roseus_cta_hover, @roseus_cta);
  text-shadow: none;
}

button.suggested-action:hover {
  background-image: linear-gradient(to top, shade(@roseus_cta_hover, 1.08), @roseus_cta_hover);
}

button.suggested-action:active,
button.suggested-action:checked {
  color: @roseus_cta_fg;
  background-image: image(@roseus_cta_active);
}

button.destructive-action {
  color: @roseus_text;
  border-color: shade(@roseus_error_bg, 0.55);
  border-bottom-color: shade(@roseus_error_bg, 0.40);
  background-image: linear-gradient(to top, shade(@roseus_error_bg, 0.85), @roseus_error_bg);
  text-shadow: none;
}

button.destructive-action:hover {
  background-image: linear-gradient(to top, @roseus_error_bg, shade(@roseus_error_bg, 1.15));
  color: @roseus_text;
}

/* ---- entradas de texto ---- */
entry,
spinbutton:not(.vertical),
spinbutton.vertical > text,
textview text,
textview {
  color: @roseus_text;
  caret-color: @roseus_rose;
  background-color: @roseus_bg_field;
  border-color: @roseus_border;
  border-radius: 6px;
}

/* listas e areas de documento continuam no fundo de conteudo */
textview text,
textview {
  background-color: @roseus_base;
}

entry:hover,
spinbutton:not(.vertical):hover {
  border-color: @roseus_border_strong;
}

entry:focus,
spinbutton:not(.vertical):focus,
spinbutton.vertical > text:focus {
  border-color: @roseus_rose;
  box-shadow: inset 0 0 0 1px alpha(@roseus_rose, 0.55);
}

entry:disabled,
spinbutton:disabled {
  color: @roseus_insensitive_fg;
  background-color: @roseus_insensitive_base;
  border-color: @roseus_border_dark;
}

entry selection,
entry selection:focus,
textview text selection,
label selection {
  background-color: @roseus_selected;
  color: @roseus_text;
}

entry.error,
spinbutton.error {
  color: @roseus_error_fg;
  border-color: @roseus_error_bg;
}

entry.warning,
spinbutton.warning {
  color: @roseus_warning_fg;
  border-color: @roseus_warning_bg;
}

/* ---- barra de titulo ---- */
headerbar,
.titlebar:not(headerbar) {
  color: @roseus_text;
  border-color: @roseus_border_dark;
  background: linear-gradient(to bottom, shade(@roseus_bg_chrome, 1.35), @roseus_bg_chrome);
  box-shadow: inset 0 1px alpha(@roseus_text, 0.05),
              inset 0 -1px alpha(#000000, 0.35);
}

headerbar:backdrop,
.titlebar:backdrop:not(headerbar) {
  color: @roseus_text_2;
  background-image: image(@roseus_bg_chrome);
}

headerbar .title,
headerbar .subtitle {
  color: inherit;
}

headerbar entry,
headerbar button:not(.flat):not(.titlebutton) {
  border-color: @roseus_border;
}

/* ---- abas ---- */
notebook > header {
  background-color: @roseus_bg_chrome;
  border-color: @roseus_border_dark;
}

notebook > header > tabs > tab {
  color: @roseus_text_2;
  border-color: transparent;
  background-color: transparent;
}

notebook > header > tabs > tab:hover {
  color: @roseus_rose_soft;
  background-color: alpha(@roseus_rose, 0.10);
}

notebook > header > tabs > tab:checked {
  color: @roseus_text;
  background-color: @roseus_bg;
  border-color: @roseus_border;
  border-bottom-color: @roseus_bg;
}

notebook > header > tabs > tab:checked:hover {
  background-color: shade(@roseus_bg, 1.08);
}

/* ---- menus, popovers, tooltips ---- */
menu,
.menu,
.context-menu,
popover.background,
popover.background > contents {
  color: @roseus_text;
  background-color: shade(@roseus_bg_elevated, 1.05);
  border-color: @roseus_border;
}

menuitem {
  color: @roseus_text;
}

menuitem:hover {
  color: @roseus_text;
  background-color: @roseus_selected;
}

menuitem:disabled {
  color: @roseus_insensitive_fg;
  background-color: transparent;
}

menubar > menuitem:hover {
  color: @roseus_rose_soft;
  box-shadow: inset 0 -3px @roseus_rose;
}

/* O tooltip do pack inverte: fundo claro, texto em tinta. */
tooltip,
tooltip.background {
  color: @roseus_tooltip_fg;
  background-color: @roseus_tooltip_bg;
  border: 1px solid @roseus_border;
  border-radius: 6px;
  box-shadow: 0 2px 6px alpha(#000000, 0.55);
}

tooltip label {
  color: @roseus_tooltip_fg;
}

/* ---- listas, arvores, barras laterais ---- */
.view,
iconview,
list,
listbox,
treeview.view {
  color: @roseus_text;
  background-color: @roseus_base;
}

.view:selected,
iconview:selected,
list row:selected,
listbox row:selected,
treeview.view:selected,
row:selected {
  color: @roseus_text;
  background-color: @roseus_selected;
  border-radius: 6px;
  -gtk-outline-radius: 6px;
}

.view:selected:hover,
list row:selected:hover,
listbox row:selected:hover,
row:selected:hover {
  background-color: @roseus_selected_hover;
}

.view:hover,
list row:hover,
listbox row:hover,
row:hover {
  background-color: alpha(@roseus_rose, 0.09);
}

.view:disabled,
list row:disabled,
row:disabled,
treeview.view:disabled {
  color: @roseus_insensitive_fg;
  background-color: @roseus_insensitive_base;
}

.sidebar,
.sidebar list,
.sidebar .view {
  background-color: @roseus_bg_sidebar;
  border-color: @roseus_border_dark;
}

.sidebar row:selected,
.sidebar .view:selected {
  background-color: @roseus_selected;
  color: @roseus_text;
}

/* ---- check / radio ---- */
check,
radio {
  min-width: 14px;
  min-height: 14px;
  color: @roseus_text;
  border: 1px solid @roseus_border_strong;
  background-color: @roseus_bg_field;
  border-radius: 6px;
  -gtk-outline-radius: 6px;
  box-shadow: inset 0 1px alpha(@roseus_text, 0.06);
}

/* O bloco de -gtk-icon-source fica no FIM deste arquivo (ver ultimo bloco),
   depois de qualquer regra do Adwaita que possa repor -gtk-icon-source: none. */

radio {
  border-radius: 9999px;
  -gtk-outline-radius: 9999px;
}

check:hover,
radio:hover {
  border-color: @roseus_rose;
  background-color: alpha(@roseus_rose, 0.12);
}

check:checked,
check:indeterminate,
radio:checked,
radio:indeterminate {
  color: @roseus_control_fg;
  border-color: @roseus_control_active;
  background-image: linear-gradient(to bottom, @roseus_control_hover, @roseus_control);
}

check:checked:hover,
check:indeterminate:hover,
radio:checked:hover,
radio:indeterminate:hover {
  background-image: linear-gradient(to bottom, shade(@roseus_control_hover, 1.06), @roseus_control);
  color: @roseus_control_fg;
}

check:checked:active,
radio:checked:active {
  background-image: image(@roseus_control);
  color: @roseus_control_fg;
  box-shadow: inset 0 1px 2px alpha(@roseus_ink, 0.35);
}

check:disabled,
radio:disabled {
  border-color: @roseus_border_dark;
  background-color: @roseus_insensitive_bg;
  color: @roseus_insensitive_fg;
}

check:checked:disabled,
radio:checked:disabled {
  background-image: image(@roseus_insensitive_bg);
  border-color: @roseus_border_dark;
  color: @roseus_insensitive_fg;
}

/* ---- switch ---- */
switch {
  color: @roseus_text_2;
  border: 1px solid @roseus_border;
  background-color: @roseus_bg_field;
  border-radius: 9999px;
  -gtk-outline-radius: 9999px;
}

switch:hover {
  border-color: @roseus_border_strong;
}

switch:checked {
  color: @roseus_control_fg;
  border-color: @roseus_control_active;
  background-image: linear-gradient(to bottom, @roseus_control_hover, @roseus_control);
}

switch:checked:hover {
  background-image: image(@roseus_control_hover);
}

switch:disabled {
  color: @roseus_insensitive_fg;
  border-color: @roseus_border_dark;
  background-color: @roseus_insensitive_bg;
}

switch:checked:disabled {
  background-image: image(@roseus_insensitive_bg);
}

switch slider {
  color: @roseus_text;
  background-color: @roseus_text;
  border: 1px solid shade(@roseus_bg_chrome, 0.6);
  border-radius: 9999px;
  box-shadow: 0 1px 2px alpha(#000000, 0.45);
}

switch:checked slider {
  background-color: @roseus_ink;
  border-color: @roseus_ink;
}

switch:disabled slider {
  background-color: @roseus_insensitive_fg;
}

/* ---- sliders e escalas (desenhados em CSS, sem PNG) ---- */
scale {
  color: @roseus_text;
}

scale trough {
  min-height: 6px;
  min-width: 6px;
  border-radius: 6px;
  border: 1px solid @roseus_border_dark;
  background-color: @roseus_bg_field;
}

scale trough:hover {
  background-color: shade(@roseus_bg_field, 1.12);
}

scale trough highlight {
  border-radius: 6px;
  background-image: linear-gradient(to right, @roseus_control, @roseus_control_hover);
}

scale trough:disabled highlight {
  background-image: image(@roseus_insensitive_bg);
}

scale trough:disabled {
  background-color: @roseus_insensitive_bg;
}

scale slider {
  min-width: 16px;
  min-height: 16px;
  margin: -6px;
  border: 2px solid @roseus_text;
  border-radius: 9999px;
  background-image: linear-gradient(to bottom, @roseus_control_hover, @roseus_control);
  box-shadow: 0 1px 3px alpha(#000000, 0.5);
}

scale slider:hover {
  border-color: @roseus_control_hover;
  background-image: linear-gradient(to bottom, @roseus_control_hover, @roseus_control);
}

scale slider:active {
  border-color: @roseus_text;
  background-image: image(@roseus_control_active);
}

scale slider:disabled {
  border-color: @roseus_insensitive_fg;
  background-image: image(@roseus_insensitive_bg);
  box-shadow: none;
}

/* marks de scale continuam legiveis */
scale indicator {
  background-color: @roseus_border_strong;
  min-height: 6px;
  min-width: 1px;
}

scale.horizontal indicator {
  min-height: 6px;
  min-width: 1px;
}

scale.vertical indicator {
  min-height: 1px;
  min-width: 6px;
}

/* ---- scrollbar ---- */
scrollbar {
  background-color: @roseus_bg_chrome;
  border-color: @roseus_border_dark;
}

scrollbar slider {
  min-width: 8px;
  min-height: 8px;
  margin: -1px;
  border: 4px solid transparent;
  border-radius: 9999px;
  background-clip: padding-box;
  background-color: @roseus_border_strong;
}

scrollbar slider:hover {
  background-color: @roseus_rose_soft;
}

scrollbar slider:hover:active {
  background-color: @roseus_rose;
}

scrollbar slider:disabled {
  background-color: transparent;
}

scrollbar trough {
  background-color: @roseus_bg_chrome;
}

/* ---- progresso / levelbar ---- */
progressbar trough {
  border-radius: 6px;
  border: 1px solid @roseus_border_dark;
  background-color: @roseus_bg_field;
}

progressbar progress {
  border-radius: 6px;
  background-image: linear-gradient(to right, @roseus_control, @roseus_control_hover);
}

levelbar block.filled,
levelbar block.high,
levelbar block.full {
  border-color: @roseus_control_active;
  background-color: @roseus_control;
}

levelbar block.low {
  border-color: shade(@roseus_warning_bg, 0.7);
  background-color: @roseus_warning_fg;
}

levelbar block.empty {
  background-color: @roseus_insensitive_bg;
  border-color: @roseus_border_dark;
}

/* ---- banners / infobar ---- */
infobar.info > revealer > box,
infobar.question > revealer > box {
  background-color: @roseus_info_bg;
  color: @roseus_info_fg;
}

infobar.warning > revealer > box {
  background-color: @roseus_warning_bg;
  color: @roseus_text;
}

infobar.error > revealer > box {
  background-color: @roseus_error_bg;
  color: @roseus_text;
}

/* ---- separadores, frames, cartoes ---- */
separator {
  background-color: @roseus_border_dark;
  min-width: 1px;
  min-height: 1px;
}

frame > border,
.frame {
  border-color: @roseus_border;
  border-radius: 6px;
}

card,
.card {
  background-color: @roseus_bg_card;
  border: 1px solid @roseus_border;
  border-radius: 6px;
}

/* ---- links ---- */
*:link,
*:visited,
link,
label link {
  color: @roseus_link;
}

*:link:hover {
  color: shade(@roseus_link, 1.12);
}

/* ---- utilitarios ---- */
.dim-label {
  color: @roseus_text_2;
}

.accent {
  color: @roseus_link;
}

.destructive {
  color: @roseus_error_fg;
}

.success {
  color: @roseus_success_fg;
}

.warning {
  color: @roseus_warning_fg;
}

.error {
  color: @roseus_error_fg;
}

/* ---- OSD e overlays ---- */
.osd {
  color: @roseus_text;
  background-color: alpha(@roseus_bg_chrome, 0.88);
  border: 1px solid @roseus_border;
  border-radius: 6px;
}

.osd button {
  color: @roseus_text;
  border-color: @roseus_border;
  background-image: image(alpha(@roseus_bg_elevated, 0.85));
}

/* ---- tooltip e drag-and-drop ---- */
*:drop(active) {
  border-color: @roseus_rose;
  box-shadow: inset 0 0 0 1px @roseus_rose;
}

/* ---- transicoes coerentes ---- */
button,
entry,
check,
radio,
switch,
scale slider,
headerbar {
  transition: background-color 160ms ease-out,
              border-color 160ms ease-out,
              color 160ms ease-out,
              box-shadow 160ms ease-out;
}
"""

# Este bloco TEM de ser o ultimo do arquivo. O Adwaita repoe
# "-gtk-icon-source: none" em check/radio (e em variantes .content-view) e
# essas regras vem depois das nossas; e o -gtk-icon-source do GTK3 nao tem
# especificidade por camada. Deixar por ultimo garante que o check/radio
# desenhe um icone simbolico de verdade em vez do marcador de imagem quebrada
# (#ff0000) que aparece quando se aponta para um PNG inexistente.
ICON_SOURCE_BLOCK = """
/*************************** Roseus: glifos de check e radio * */

/* Os glifos sao SVGs proprios em assets/. Nao usamos -gtk-icontheme porque o
   tema de icones pode nao estar instalado (a ISO usa IconTheme=Roseus, que
   pode faltar num host de desenvolvimento) e nao usamos -gtk-recolor porque
   ele nao resolve url() relativa no GTK3. background-image resolve relativo ao
   gtk.css e funciona em todos os estados. Como o SVG tem cor fixa, existem duas
   variantes: a normal (tinta, sobre o azul) e a apagada, para :disabled. */
check:checked {
  -gtk-icon-source: none;
  background-image: url("assets/check-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 14px 14px;
}

check:indeterminate {
  -gtk-icon-source: none;
  background-image: url("assets/dash-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 12px 12px;
}

radio:checked {
  -gtk-icon-source: none;
  background-image: url("assets/bullet-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 12px 12px;
}

radio:indeterminate {
  -gtk-icon-source: none;
  background-image: url("assets/dash-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 12px 12px;
}

check:checked:disabled,
check:indeterminate:disabled {
  background-image: url("assets/check-symbolic-disabled.svg");
}

check:indeterminate:disabled,
radio:indeterminate:disabled {
  background-image: url("assets/dash-symbolic-disabled.svg");
}

radio:checked:disabled {
  background-image: url("assets/bullet-symbolic-disabled.svg");
}
"""

# SVGs dos glifos, nas variantes normal (creme) e apagada (disabled).
_ASSET_NORMAL = INK       # glifo sobre o azul dos controles ligados
_ASSET_DIM = TEXT_3       # glifo de check/radio desabilitado

ASSETS = {
    "check-symbolic.svg": """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <path d="M13.1 4.4 6.4 11.1 2.9 7.6" fill="none" stroke="%s"
        stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>
</svg>
""" % _ASSET_NORMAL,
    "check-symbolic-disabled.svg": """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <path d="M13.1 4.4 6.4 11.1 2.9 7.6" fill="none" stroke="%s"
        stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>
</svg>
""" % _ASSET_DIM,
    "dash-symbolic.svg": """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <path d="M4 8h8" fill="none" stroke="%s"
        stroke-width="2.1" stroke-linecap="round"/>
</svg>
""" % _ASSET_NORMAL,
    "dash-symbolic-disabled.svg": """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <path d="M4 8h8" fill="none" stroke="%s"
        stroke-width="2.1" stroke-linecap="round"/>
</svg>
""" % _ASSET_DIM,
    "bullet-symbolic.svg": """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <circle cx="8" cy="8" r="3.4" fill="%s"/>
</svg>
""" % _ASSET_NORMAL,
    "bullet-symbolic-disabled.svg": """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <circle cx="8" cy="8" r="3.4" fill="%s"/>
</svg>
""" % _ASSET_DIM,
}

# Named colors ficam no topo do arquivo: @define-color precisa vir antes do uso.
DEFINES_GTK3 = """/* Roseus — tema GTK3 derivado do Adwaita (gtk-contained-dark.css).
 *
 * Gerado por scripts/gen-theme-gtk.py. Nao edite a mao: rode o gerador.
 * Paleta oficial: tokens/tokens.css (Roseus Design Pack), aparencia escura.
 */

@define-color roseus_ink %(ink)s;
@define-color roseus_rose %(rose)s;
@define-color roseus_rose_soft %(rose_soft)s;
@define-color roseus_rose_strong %(rose_strong)s;
/* mantidas para widgets antigos que ainda consultam estes nomes */
@define-color roseus_blue %(blue)s;
@define-color roseus_blue_soft %(blue_soft)s;
@define-color roseus_blue_deep %(blue_deep)s;

@define-color roseus_text %(text)s;
@define-color roseus_text_2 %(text_2)s;
@define-color roseus_bg %(bg)s;
@define-color roseus_bg_chrome %(bg_chrome)s;
@define-color roseus_bg_sidebar %(bg_sidebar)s;
@define-color roseus_bg_elevated %(bg_elevated)s;
@define-color roseus_bg_card %(bg_card)s;
@define-color roseus_bg_field %(bg_field)s;
@define-color roseus_bg_hover %(bg_hover)s;
@define-color roseus_base %(base)s;
@define-color roseus_border %(border)s;
@define-color roseus_border_strong %(border_strong)s;
@define-color roseus_border_dark %(border_dark)s;
@define-color roseus_insensitive_bg %(insensitive_bg)s;
@define-color roseus_insensitive_fg %(insensitive_fg)s;
@define-color roseus_insensitive_base %(insensitive_base)s;

@define-color roseus_selected %(selected)s;
@define-color roseus_selected_hover %(selected_hover)s;
@define-color roseus_selected_active %(selected_active)s;
@define-color roseus_selected_fg %(selected_fg)s;
@define-color roseus_cta %(cta)s;
@define-color roseus_cta_hover %(cta_hover)s;
@define-color roseus_cta_active %(cta_active)s;
@define-color roseus_cta_fg %(cta_fg)s;
@define-color roseus_control %(control)s;
@define-color roseus_control_hover %(control_hover)s;
@define-color roseus_control_active %(control_active)s;
@define-color roseus_control_fg %(control_fg)s;
@define-color roseus_link %(link)s;
@define-color roseus_tooltip_bg %(tooltip_bg)s;
@define-color roseus_tooltip_fg %(tooltip_fg)s;
@define-color roseus_info_bg %(info_bg)s;
@define-color roseus_info_fg %(info_fg)s;
@define-color roseus_error_fg %(error_fg)s;
@define-color roseus_error_bg %(error_bg)s;
@define-color roseus_warning_fg %(warning_fg)s;
@define-color roseus_warning_bg %(warning_bg)s;
@define-color roseus_success_fg %(success_fg)s;
""" % dict(
    ink=INK,
    rose=ROSE,
    rose_soft=ROSE_SOFT,
    rose_strong=ROSE_STRONG,
    blue=BLUE,
    blue_soft=BLUE_SOFT,
    blue_deep=CONTROL_ACTIVE,
    text=TEXT,
    text_2=TEXT_2,
    bg=BG,
    bg_chrome=BG_CHROME,
    bg_sidebar=BG_SIDEBAR,
    bg_elevated=BG_ELEVATED,
    bg_card=BG_CARD,
    bg_field=BG_FIELD,
    bg_hover=BG_HOVER,
    base=BASE,
    border=BORDER,
    border_strong=BORDER_STRONG,
    border_dark=BORDER_DARK,
    insensitive_bg=INSENSITIVE_BG,
    insensitive_fg=INSENSITIVE_FG,
    insensitive_base=INSENSITIVE_BASE,
    selected=SELECTED,
    selected_hover=SELECTED_HOVER,
    selected_active=SELECTED_ACTIVE,
    selected_fg=SELECTED_FG,
    cta=CTA,
    cta_hover=CTA_HOVER,
    cta_active=CTA_ACTIVE,
    cta_fg=CTA_FG,
    control=CONTROL,
    control_hover=CONTROL_HOVER,
    control_active=CONTROL_ACTIVE,
    control_fg=CONTROL_FG,
    link=LINK,
    tooltip_bg=TOOLTIP_BG,
    tooltip_fg=TOOLTIP_FG,
    info_bg=INFO_BG,
    info_fg=INFO_FG,
    error_fg=ERROR_FG,
    error_bg=ERROR_BG,
    warning_fg=WARNING_FG,
    warning_bg=WARNING_BG,
    success_fg=SUCCESS_FG,
)

# O Adwaita declara as suas proprias @define-color; as nossas vem antes e as do
# Adwaita sao reescritas para apontar para a paleta Roseus.
DEFINE_REMAP = {
    "theme_fg_color": TEXT,
    "theme_text_color": TEXT,
    "theme_bg_color": BG,
    "theme_base_color": BASE,
    "theme_selected_bg_color": SELECTED,
    "theme_selected_fg_color": TEXT,
    "insensitive_bg_color": INSENSITIVE_BG,
    "insensitive_fg_color": INSENSITIVE_FG,
    "insensitive_base_color": INSENSITIVE_BASE,
    "theme_unfocused_fg_color": INSENSITIVE_FG,
    "theme_unfocused_text_color": TEXT,
    "theme_unfocused_bg_color": BG,
    "theme_unfocused_base_color": mix(BG, BASE, 0.5),
    "theme_unfocused_selected_bg_color": SELECTED,
    "theme_unfocused_selected_fg_color": TEXT,
    "unfocused_insensitive_color": mix(INSENSITIVE_FG, BG_CHROME, 0.45),
    "borders": BORDER_DARK,
    "unfocused_borders": mix(BORDER_DARK, BORDER, 0.35),
    "warning_color": WARNING_FG,
    "error_color": ERROR_FG,
    "success_color": SUCCESS_FG,
    "content_view_bg": BASE,
    "text_view_bg": BASE_DEEP,
}

GTK3_BASE_RESOURCE = "/org/gtk/libgtk/theme/Adwaita/gtk-contained-dark.css"

# Raiz do repositorio, derivada da localizacao DESTE arquivo (scripts/..).
# Nao use os.getcwd(): o script tem de achar a base do Adwaita mesmo quando
# chamado de outro diretorio (o verify e o CI chamam de formas diferentes).
SCRIPT_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# O CSS base do Adwaita fica VERSIONADO em resources/theme/base/, e nao e lido
# do gresource da libgtk-3 em tempo de build.
#
# Motivo: o container do CI instala libgtk-4-dev (para o roseus-welcome), nao
# libgtk-3-dev — logo nao existe /usr/lib/x86_64-linux-gnu/libgtk-3.so.0 la, e
# o `gresource extract` morria com FileNotFoundError. O verify roda o gerador
# para conferir que o CSS commitado esta em sincronia, entao isso quebrava o
# build inteiro por uma dependencia que so existia na maquina do mantenedor.
#
# O arquivo versionado e o Adwaita dark cru (LGPL, do proprio GTK), sem
# alteracao: a derivacao acontece toda em Python depois dele. Para atualizar,
# rode `gresource extract` num host com GTK3 e substitua o arquivo.
GTK3_BASE_FILE = os.path.join(
    SCRIPT_ROOT,
    "resources",
    "theme",
    "base",
    "gtk3-adwaita-dark.css",
)


def read_adwaita_gtk3():
    """Le o CSS base do Adwaita dark, do arquivo versionado.

    Cai no gresource da libgtk-3 apenas se o arquivo nao existir, para nao
    quebrar quem tem o GTK3 instalado e ainda nao regenerou a base.
    """
    if os.path.exists(GTK3_BASE_FILE):
        with open(GTK3_BASE_FILE, encoding="utf-8") as handle:
            return handle.read()

    lib = "/usr/lib/x86_64-linux-gnu/libgtk-3.so.0"
    if not os.path.exists(lib):
        sys.exit(
            "resources/theme/base/gtk3-adwaita-dark.css nao existe e a libgtk-3.so.0\n"
            "tambem nao: rode `gresource extract <libgtk-3.so.0> "
            + GTK3_BASE_RESOURCE
            + " > resources/theme/base/gtk3-adwaita-dark.css`\n"
            "num host com GTK3 instalado."
        )
    out = subprocess.run(
        ["gresource", "extract", lib, GTK3_BASE_RESOURCE],
        capture_output=True,
        check=True,
    )
    return out.stdout.decode("utf-8")


def build_gtk3(base):
    css = strip_asset_rules(base)
    css = map_colors(css)
    css = normalize_radius(css)
    css = normalize_shadow_radius(css)

    # reaponta as named colors do Adwaita para a paleta Roseus
    for name, value in DEFINE_REMAP.items():
        css = re.sub(
            r"@define-color\s+%s\s+[^;]+;" % re.escape(name),
            "@define-color %s %s;" % (name, value),
            css,
        )
    # named colors do Adwaita que sobraram (wm_*) seguem a paleta
    css = css.replace("@define-color wm_bg_a shade(#%s, 1.2)" % BG.lstrip("#"),
                      "@define-color wm_bg_a shade(%s, 1.2)" % BG)
    css = css.replace("@define-color wm_bg_b %s;" % BG, "@define-color wm_bg_b %s;" % BG)

    header = DEFINES_GTK3 + "\n"
    # o base ja traz um comentario de licenca do Adwaita no topo? nao traz; ok.
    return header + css.rstrip() + "\n" + POLISH_GTK3 + ICON_SOURCE_BLOCK


# -------------------------------------------------------------- GTK4 --------

# O Adwaita do GTK4 tambem usa cores literais e nao named colors, entao um tema
# curto que so redefine @define-color nao pinta nada. Este arquivo e escrito a
# mao com os seletores que o GTK4 usa. O tema cobre as superficies principais;
# o resto herda do Adwaita embutido na libgtk-4 (que fica por baixo).
GTK4_CSS = """/* Roseus — tema GTK4.
 *
 * Paleta oficial: tokens/tokens.css (Roseus Design Pack), aparencia escura.
 * Raio 6px. Todo seletor aqui usa cor literal da paleta (o Adwaita do GTK4 nao
 * le @define-color do tema), mas as named colors tambem sao definidas para que
 * apps libadwaita e widgets que consultam @theme_bg_color fiquem coerentes.
 */

/* ---------- named colors (libadwaita / widgets que consultam) ---------- */
@define-color theme_fg_color %(text)s;
@define-color theme_text_color %(text)s;
@define-color theme_bg_color %(bg)s;
@define-color theme_base_color %(base)s;
@define-color theme_selected_bg_color %(selected)s;
@define-color theme_selected_fg_color %(text)s;
@define-color insensitive_bg_color %(insensitive_bg)s;
@define-color insensitive_fg_color %(insensitive_fg)s;
@define-color insensitive_base_color %(insensitive_base)s;
@define-color theme_unfocused_fg_color %(insensitive_fg)s;
@define-color theme_unfocused_text_color %(text)s;
@define-color theme_unfocused_bg_color %(bg)s;
@define-color theme_unfocused_base_color %(base)s;
@define-color theme_unfocused_selected_bg_color %(selected)s;
@define-color theme_unfocused_selected_fg_color %(text)s;
@define-color unfocused_insensitive_color %(insensitive_fg)s;
@define-color borders %(border_dark)s;
@define-color unfocused_borders %(border_dark)s;
@define-color warning_color %(warning_fg)s;
@define-color error_color %(error_fg)s;
@define-color success_color %(success_fg)s;
@define-color content_view_bg %(base)s;
@define-color text_view_bg %(base_deep)s;

/* accent do libadwaita 1.5+: o rosa da distro, com tinta para o texto. */
@define-color accent_color %(rose_soft)s;
@define-color accent_bg_color %(rose)s;
@define-color accent_fg_color %(control_fg)s;
@define-color roseus_rose %(rose)s;
@define-color roseus_rose_soft %(rose_soft)s;
@define-color roseus_rose_strong %(rose_strong)s;
@define-color roseus_blue %(blue)s;
@define-color roseus_blue_soft %(blue_soft)s;
@define-color window_bg_color %(bg)s;
@define-color window_fg_color %(text)s;
@define-color view_bg_color %(base)s;
@define-color view_fg_color %(text)s;
@define-color headerbar_bg_color %(bg_chrome)s;
@define-color headerbar_fg_color %(text)s;
@define-color headerbar_border_color %(border_dark)s;
@define-color headerbar_backdrop_color %(bg_chrome)s;
@define-color headerbar_shade_color %(border_dark)s;
@define-color card_bg_color %(bg_card)s;
@define-color card_fg_color %(text)s;
@define-color card_shade_color %(border_dark)s;
@define-color dialog_bg_color %(bg_elevated)s;
@define-color dialog_fg_color %(text)s;
@define-color popover_bg_color %(bg_elevated)s;
@define-color popover_fg_color %(text)s;
@define-color sidebar_bg_color %(bg_sidebar)s;
@define-color sidebar_fg_color %(text)s;
@define-color sidebar_backdrop_color %(bg_sidebar)s;
@define-color sidebar_shade_color %(border_dark)s;
@define-color destructive_color %(error_fg)s;
@define-color destructive_bg_color %(error_bg)s;
@define-color destructive_fg_color %(text)s;
@define-color success_bg_color %(success_bg)s;
@define-color success_fg_color %(text)s;
@define-color warning_bg_color %(warning_bg)s;
@define-color warning_fg_color %(text)s;
@define-color error_bg_color %(error_bg)s;
@define-color error_fg_color %(text)s;
@define-color shade_color alpha(#000000, 0.36);
@define-color scrollbar_outline_color alpha(#000000, 0.5);

/* ---------- janela ---------- */
window,
.background {
  color: %(text)s;
  background-color: %(bg)s;
}

window:backdrop,
.background:backdrop {
  color: %(insensitive_fg)s;
  background-color: %(bg)s;
}

/* ---------- headerbar ---------- */
headerbar,
.titlebar {
  color: %(text)s;
  background-color: %(bg_chrome)s;
  background-image: linear-gradient(to bottom, %(bg_chrome_hi)s, %(bg_chrome)s);
  border-bottom: 1px solid %(border_dark)s;
  box-shadow: inset 0 1px alpha(%(text)s, 0.05);
  border-radius: 6px 6px 0 0;
}

headerbar:backdrop,
.titlebar:backdrop {
  color: %(text_2)s;
  background-image: none;
  background-color: %(bg_chrome)s;
}

window.maximized headerbar,
window.fullscreen headerbar,
window.tiled headerbar {
  border-radius: 0;
}

headerbar .title,
headerbar .subtitle {
  color: inherit;
}

headerbar windowcontrols button {
  border-radius: 6px;
}

/* ---------- botoes ---------- */
button {
  color: %(text)s;
  background-color: %(bg_card)s;
  background-image: linear-gradient(to bottom, %(bg_card_hi)s, %(bg_card)s);
  border: 1px solid %(border)s;
  border-radius: 6px;
  box-shadow: inset 0 1px alpha(%(text)s, 0.06),
              0 1px 2px alpha(#000000, 0.25);
  text-shadow: none;
}

button:hover {
  color: %(text)s;
  background-image: linear-gradient(to bottom, %(bg_hover)s, %(bg_hover_lo)s);
  border-color: %(border_strong)s;
}

button:active,
button:checked {
  color: %(text)s;
  background-image: none;
  background-color: %(selected_active)s;
  border-color: %(border_strong)s;
  box-shadow: inset 0 1px 2px alpha(%(ink)s, 0.55);
}

button:active:hover,
button:checked:hover {
  background-color: %(selected)s;
}

button:disabled {
  color: %(insensitive_fg)s;
  background-image: none;
  background-color: %(insensitive_bg)s;
  border-color: %(border_dark)s;
  box-shadow: none;
  text-shadow: none;
}

button:focus-visible {
  outline: 2px solid %(rose)s;
  outline-offset: -2px;
}

button.flat,
button.image-button.flat {
  background-image: none;
  background-color: transparent;
  border-color: transparent;
  box-shadow: none;
  text-shadow: none;
}

button.flat:hover {
  background-color: alpha(%(rose)s, 0.14);
  border-color: alpha(%(rose)s, 0.30);
}

button.flat:active,
button.flat:checked {
  background-color: alpha(%(selected)s, 0.55);
  border-color: alpha(%(rose)s, 0.45);
}

button.suggested-action {
  color: %(cta_fg)s;
  background-image: linear-gradient(to bottom, %(cta)s, %(cta_hover)s);
  border-color: %(cta_active)s;
  text-shadow: none;
}

button.suggested-action:hover {
  background-image: linear-gradient(to bottom, %(cta_hover)s, %(cta_hover)s);
  color: %(cta_fg)s;
}

button.suggested-action:active {
  background-image: none;
  background-color: %(cta_active)s;
  color: %(cta_fg)s;
}

button.destructive-action {
  color: %(text)s;
  background-image: linear-gradient(to bottom, %(error_hi)s, %(error_bg)s);
  border-color: %(error_lo)s;
}

button.destructive-action:hover {
  background-image: none;
  background-color: %(error_hi)s;
}

button.circular {
  border-radius: 9999px;
}

/* ---------- entradas ---------- */
entry,
spinbutton,
textview > text,
textview {
  color: %(text)s;
  background-color: %(bg_field)s;
  border: 1px solid %(border)s;
  border-radius: 6px;
  caret-color: %(rose)s;
}

textview > text,
textview {
  background-color: %(base)s;
}

entry:hover,
spinbutton:hover {
  border-color: %(border_strong)s;
}

entry:focus,
entry:focus-within,
spinbutton:focus,
spinbutton:focus-within,
textview:focus-within {
  border-color: %(rose)s;
  box-shadow: inset 0 0 0 1px alpha(%(rose)s, 0.55);
  outline: none;
}

entry:disabled,
spinbutton:disabled,
textview:disabled > text {
  color: %(insensitive_fg)s;
  background-color: %(insensitive_base)s;
  border-color: %(border_dark)s;
}

entry.error,
spinbutton.error {
  color: %(error_fg)s;
  border-color: %(error_bg)s;
}

entry.warning,
spinbutton.warning {
  color: %(warning_fg)s;
  border-color: %(warning_bg)s;
}

entry > text > selection,
textview > text > selection,
label > selection,
selection {
  color: %(text)s;
  background-color: %(selected)s;
}

entry > text > selection:focus-within,
textview > text > selection:focus-within {
  color: %(text)s;
  background-color: %(selected)s;
}

/* placeholder */
entry > text > placeholder,
entry placeholder,
textview > text > placeholder {
  color: %(text_2)s;
  opacity: 1;
}

/* ---------- check / radio ---------- */
check,
radio {
  min-width: 14px;
  min-height: 14px;
  color: %(text)s;
  background-color: %(bg_field)s;
  background-image: none;
  border: 1px solid %(border_strong)s;
  border-radius: 6px;
  box-shadow: inset 0 1px alpha(%(text)s, 0.06);
  -gtk-icon-source: none;
}

radio {
  border-radius: 9999px;
}

check:hover,
radio:hover {
  border-color: %(rose)s;
  background-color: alpha(%(rose)s, 0.12);
}

check:checked,
check:indeterminate,
radio:checked,
radio:indeterminate {
  color: %(control_fg)s;
  background-image: linear-gradient(to bottom, %(control_hover)s, %(control)s);
  border-color: %(control_active)s;
  box-shadow: none;
}

check:checked:hover,
check:indeterminate:hover,
radio:checked:hover,
radio:indeterminate:hover {
  background-image: linear-gradient(to bottom, %(control_hover)s, %(control)s);
  color: %(control_fg)s;
}

check:checked:active,
radio:checked:active {
  background-image: none;
  background-color: %(control)s;
  color: %(control_fg)s;
  box-shadow: inset 0 1px 2px alpha(%(ink)s, 0.35);
}

check:disabled,
radio:disabled {
  background-image: none;
  background-color: %(insensitive_bg)s;
  border-color: %(border_dark)s;
  color: %(insensitive_fg)s;
}

check:checked:disabled,
radio:checked:disabled {
  background-image: none;
  background-color: %(insensitive_bg)s;
  border-color: %(border_dark)s;
  color: %(insensitive_fg)s;
}

check:focus-visible,
radio:focus-visible {
  outline: 2px solid %(rose)s;
  outline-offset: 1px;
}

/* glifos de check/radio: SVGs proprios em assets/. -gtk-icon-source: none
   anula o PNG do Adwaita embutido (que nao existe em disco e pintaria um
   marcador de imagem quebrada); o glifo vem de background-image. */
check:checked {
  -gtk-icon-source: none;
  background-image: url("assets/check-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 14px 14px;
}

check:indeterminate {
  -gtk-icon-source: none;
  background-image: url("assets/dash-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 12px 12px;
}

radio:checked {
  -gtk-icon-source: none;
  background-image: url("assets/bullet-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 12px 12px;
}

radio:indeterminate {
  -gtk-icon-source: none;
  background-image: url("assets/dash-symbolic.svg");
  background-repeat: no-repeat;
  background-position: center;
  background-size: 12px 12px;
}

check:checked:disabled,
check:indeterminate:disabled {
  background-image: url("assets/check-symbolic-disabled.svg");
}

check:indeterminate:disabled,
radio:indeterminate:disabled {
  background-image: url("assets/dash-symbolic-disabled.svg");
}

radio:checked:disabled {
  background-image: url("assets/bullet-symbolic-disabled.svg");
}

/* ---------- switch ---------- */
switch {
  color: %(text_2)s;
  background-color: %(switch_track)s;
  border: 1px solid %(border)s;
  border-radius: 9999px;
  box-shadow: none;
}

switch:hover {
  border-color: %(border_strong)s;
}

switch:checked {
  color: %(control_fg)s;
  background-image: linear-gradient(to bottom, %(control_hover)s, %(control)s);
  border-color: %(control_active)s;
}

switch:checked:hover {
  background-image: none;
  background-color: %(control_hover)s;
}

switch:disabled {
  background-image: none;
  background-color: %(insensitive_bg)s;
  border-color: %(border_dark)s;
  color: %(insensitive_fg)s;
}

switch > slider {
  min-width: 18px;
  min-height: 18px;
  margin: 2px;
  background-color: %(text)s;
  background-image: none;
  border: 1px solid alpha(%(bg_chrome)s, 0.55);
  border-radius: 9999px;
  box-shadow: 0 1px 2px alpha(#000000, 0.45);
}

switch:checked > slider {
  background-color: %(ink)s;
  border-color: %(ink)s;
}

switch:disabled > slider {
  background-color: %(insensitive_fg)s;
}

/* ---------- scale / slider ---------- */
scale {
  color: %(text)s;
}

scale > trough {
  min-height: 6px;
  min-width: 6px;
  border: 1px solid %(border_dark)s;
  border-radius: 6px;
  background-color: %(switch_track)s;
}

scale > trough > highlight {
  border-radius: 6px;
  background-image: linear-gradient(to right, %(control)s, %(control_hover)s);
}

scale > trough > slider {
  min-width: 16px;
  min-height: 16px;
  margin: -6px;
  background-image: linear-gradient(to bottom, %(control_hover)s, %(control)s);
  background-color: %(control)s;
  border: 2px solid %(text)s;
  border-radius: 9999px;
  box-shadow: 0 1px 3px alpha(#000000, 0.5);
}

scale > trough > slider:hover {
  background-image: linear-gradient(to bottom, %(control_hover)s, %(control)s);
  border-color: %(control_hover)s;
}

scale > trough > slider:active {
  background-image: none;
  background-color: %(control_active)s;
}

scale > trough > slider:disabled {
  background-image: none;
  background-color: %(insensitive_bg)s;
  border-color: %(insensitive_fg)s;
  box-shadow: none;
}

scale > trough:disabled > highlight {
  background-image: none;
  background-color: %(insensitive_bg)s;
}

scale > marks,
scale > value {
  color: %(text_2)s;
}

scale:disabled {
  color: %(insensitive_fg)s;
}

/* ---------- scrollbar ---------- */
scrollbar {
  background-color: %(bg)s;
  border: none;
}

scrollbar > range > trough {
  background-color: transparent;
}

scrollbar > range > trough > slider {
  min-width: 8px;
  min-height: 8px;
  margin: 2px;
  background-color: %(border_strong)s;
  border: none;
  border-radius: 9999px;
  box-shadow: none;
}

scrollbar > range > trough > slider:hover {
  background-color: %(rose_soft)s;
}

scrollbar > range > trough > slider:active {
  background-color: %(rose)s;
}

scrollbar > range > trough > slider:disabled {
  background-color: alpha(%(text_2)s, 0.35);
}

/* ---------- listas / linhas ---------- */
listview,
listview.view,
list,
listbox,
columnview,
gridview,
treeview.view {
  color: %(text)s;
  background-color: %(base)s;
}

listview > row,
list > row,
listbox > row,
columnview > row,
row {
  color: %(text)s;
  border-radius: 6px;
}

listview > row:hover,
list > row:hover,
listbox > row:hover,
columnview > row:hover,
row:hover {
  background-color: alpha(%(rose)s, 0.09);
}

listview > row:selected,
list > row:selected,
listbox > row:selected,
columnview > row:selected,
row:selected {
  color: %(text)s;
  background-color: %(selected)s;
  border-radius: 6px;
}

listview > row:selected:hover,
list > row:selected:hover,
row:selected:hover {
  background-color: %(selected_hover)s;
}

listview > row:disabled,
row:disabled {
  color: %(insensitive_fg)s;
}

listview > row:focus-visible,
row:focus-visible,
gridview > child:focus-visible {
  outline: 2px solid %(rose)s;
  outline-offset: -2px;
}

gridview > child:selected,
flowbox > flowboxchild:selected {
  background-color: %(selected)s;
  color: %(text)s;
  border-radius: 6px;
}

/* ---------- barras laterais ---------- */
.sidebar,
.sidebar-pane,
navigation-sidebar {
  color: %(text)s;
  background-color: %(bg_sidebar)s;
  border-color: %(border_dark)s;
}

.sidebar row:selected,
navigation-sidebar row:selected {
  background-color: %(selected)s;
  color: %(text)s;
}

/* ---------- cartoes, frames, separadores ---------- */
card,
.card {
  color: %(text)s;
  background-color: %(bg_card)s;
  border: 1px solid %(border)s;
  border-radius: 6px;
}

frame > border,
.frame {
  border: 1px solid %(border)s;
  border-radius: 6px;
}

separator {
  background-color: %(border_dark)s;
  min-width: 1px;
  min-height: 1px;
}

/* ---------- popovers, menus, tooltips ---------- */
popover > contents,
popover.background > contents,
popover.menu > contents {
  color: %(text)s;
  background-color: %(bg_elevated)s;
  border: 1px solid %(border)s;
  border-radius: 6px;
  box-shadow: 0 4px 14px alpha(#000000, 0.5);
}

popover > arrow {
  background-color: %(bg_elevated)s;
  border-color: %(border)s;
}

popover.menu modelbutton:hover,
popover modelbutton:hover,
modelbutton:hover {
  color: %(text)s;
  background-color: %(selected)s;
  border-radius: 6px;
}

modelbutton:disabled {
  color: %(insensitive_fg)s;
}

menubar {
  color: %(text)s;
  background-color: %(bg)s;
  box-shadow: inset 0 -1px alpha(#000000, 0.35);
}

menubar > item {
  color: %(text)s;
  border-radius: 6px;
}

menubar > item:hover {
  color: %(rose_soft)s;
  background-color: alpha(%(rose)s, 0.14);
}

menubar > item:selected {
  color: %(rose_soft)s;
  box-shadow: inset 0 -3px %(rose)s;
}

menu,
.menu {
  color: %(text)s;
  background-color: %(bg_elevated)s;
  border: 1px solid %(border)s;
  border-radius: 6px;
}

menu > item:hover,
.menu > menuitem:hover {
  color: %(text)s;
  background-color: %(selected)s;
}

/* Tooltip invertido, como no pack: fundo claro e texto em tinta. */
tooltip,
tooltip.background {
  color: %(tooltip_fg)s;
  background-color: %(tooltip_bg)s;
  border: 1px solid %(border)s;
  border-radius: 6px;
  box-shadow: 0 2px 8px alpha(#000000, 0.55);
}

tooltip label {
  color: %(tooltip_fg)s;
}

/* ---------- abas ---------- */
notebook > header {
  background-color: %(bg_chrome)s;
  border-color: %(border_dark)s;
}

notebook > header > tabs > tab {
  color: %(text_2)s;
  border-radius: 6px 6px 0 0;
}

notebook > header > tabs > tab:hover {
  color: %(rose_soft)s;
  background-color: alpha(%(rose)s, 0.10);
}

notebook > header > tabs > tab:checked {
  color: %(text)s;
  background-color: %(bg)s;
  border-color: %(border)s;
  border-bottom-color: %(bg)s;
}

notebook > stack {
  background-color: %(bg)s;
}

/* ---------- progresso / levelbar ---------- */
progressbar > trough {
  min-height: 6px;
  border: 1px solid %(border_dark)s;
  border-radius: 6px;
  background-color: %(switch_track)s;
}

progressbar > trough > progress {
  min-height: 6px;
  border-radius: 6px;
  background-image: linear-gradient(to right, %(control)s, %(control_hover)s);
}

levelbar > trough > block.filled,
levelbar > trough > block.high,
levelbar > trough > block.full {
  background-color: %(control)s;
  border-color: %(control_active)s;
  border-radius: 6px;
}

levelbar > trough > block.low {
  background-color: %(warning_fg)s;
  border-color: %(warning_bg)s;
}

levelbar > trough > block.empty {
  background-color: %(insensitive_bg)s;
  border-color: %(border_dark)s;
  border-radius: 6px;
}

/* ---------- misc ---------- */
.dim-label {
  color: %(text_2)s;
  opacity: 1;
}

link,
*:link {
  color: %(link)s;
}

*:link:hover {
  color: %(blue_soft)s;
}

infobar.info > revealer > box {
  background-color: %(info_bg)s;
  color: %(info_fg)s;
}

infobar.warning > revealer > box {
  background-color: %(warning_bg)s;
  color: %(text)s;
}

infobar.error > revealer > box {
  background-color: %(error_bg)s;
  color: %(text)s;
}

.osd {
  color: %(text)s;
  background-color: alpha(%(bg_chrome)s, 0.9);
  border: 1px solid %(border)s;
  border-radius: 6px;
}

*:drop(active) {
  border-color: %(rose)s;
  box-shadow: inset 0 0 0 1px %(rose)s;
}

*:focus-visible {
  outline: 2px solid %(rose)s;
  outline-offset: -2px;
}

/* Cantos: o GTK4 desenha a janela inteira; 6px no topo casa com a headerbar. */
window.csd {
  border-radius: 6px;
}

window.csd > .titlebar,
window.csd > headerbar {
  border-radius: 6px 6px 0 0;
}

window.csd.maximized,
window.csd.fullscreen,
window.csd.tiled {
  border-radius: 0;
}

window.csd.maximized > headerbar,
window.csd.fullscreen > headerbar,
window.csd.tiled > headerbar {
  border-radius: 0;
}
"""


def build_gtk4():
    return GTK4_CSS % dict(
        ink=INK,
        text=TEXT,
        text_2=TEXT_2,
        bg=BG,
        bg_chrome=BG_CHROME,
        bg_chrome_hi=shade(BG_CHROME, 1.22),
        bg_sidebar=BG_SIDEBAR,
        bg_card=BG_CARD,
        bg_card_hi=shade(BG_CARD, 1.08),
        bg_field=BG_FIELD,
        bg_elevated=BG_ELEVATED,
        bg_hover=BG_HOVER,
        bg_hover_lo=mix(BG_HOVER, BG_WINDOW, 0.50),
        base=BASE,
        base_deep=BASE_DEEP,
        border=BORDER,
        border_strong=BORDER_STRONG,
        border_dark=BORDER_DARK,
        insensitive_bg=INSENSITIVE_BG,
        insensitive_fg=INSENSITIVE_FG,
        insensitive_base=INSENSITIVE_BASE,
        selected=SELECTED,
        selected_hover=SELECTED_HOVER,
        selected_active=SELECTED_ACTIVE,
        rose=ROSE,
        rose_soft=ROSE_SOFT,
        rose_strong=ROSE_STRONG,
        blue=BLUE,
        blue_soft=BLUE_SOFT,
        control=CONTROL,
        control_hover=CONTROL_HOVER,
        control_active=CONTROL_ACTIVE,
        control_fg=CONTROL_FG,
        cta=CTA,
        cta_hover=CTA_HOVER,
        cta_active=CTA_ACTIVE,
        cta_fg=CTA_FG,
        link=LINK,
        tooltip_bg=TOOLTIP_BG,
        tooltip_fg=TOOLTIP_FG,
        info_bg=INFO_BG,
        info_fg=INFO_FG,
        error_fg=ERROR_FG,
        error_bg=ERROR_BG,
        error_hi=mix(ERROR_BG, ERROR_FG, 0.35),
        error_lo=shade(ERROR_BG, 0.45),
        warning_fg=WARNING_FG,
        warning_bg=WARNING_BG,
        success_fg=SUCCESS_FG,
        success_bg=SUCCESS_BG,
        switch_track=BG_FIELD,
    )


# ----------------------------------------------------------------- main -----

def _lum(h):
    h = h.lstrip("#")
    r, g, b = (int(h[i : i + 2], 16) / 255.0 for i in (0, 2, 4))

    def f(v):
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)


def contrast(a, b):
    la, lb = _lum(a), _lum(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


# Pares que precisam de contraste AA (>= 4.5:1). O verificador roda depois de
# gerar, entao um ajuste de paleta que quebre legibilidade falha aqui em vez de
# passar silenciosamente.
CONTRAST_GATES = [
    ("corpo (text sobre bg)", TEXT, BG),
    ("corpo (text sobre base)", TEXT, BASE),
    ("insensivel (fg sobre bg)", INSENSITIVE_FG, BG),
    ("selecao (text sobre selected)", TEXT, SELECTED),
    ("link sobre bg", LINK, BG),
    ("erro (error_fg sobre bg)", ERROR_FG, BG),
    ("muted (text_2 sobre bg)", TEXT_2, BG),
    ("alerta (warning_fg sobre bg)", WARNING_FG, BG),
    ("CTA (tinta sobre rosa)", CTA_FG, CTA),
    ("CTA pressionado", CTA_FG, CTA_ACTIVE),
    ("controle (tinta sobre rosa)", CONTROL_FG, CONTROL),
    ("tooltip (tinta sobre fundo claro)", TOOLTIP_FG, TOOLTIP_BG),
    ("aviso (texto sobre warning_bg)", TEXT, WARNING_BG),
    ("sucesso (texto sobre success_bg)", TEXT, SUCCESS_BG),
    ("info (texto sobre info_bg)", TEXT, INFO_BG),
]


def main():
    ap = argparse.ArgumentParser(description="Gera o tema GTK do Roseus")
    ap.add_argument(
        "--out",
        default=os.path.join(
            os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
            "overlay/includes.chroot/usr/share/themes/Roseus",
        ),
        help="diretorio do tema (recebe gtk-3.0/ e gtk-4.0/)",
    )
    args = ap.parse_args()

    # A paleta tem de passar AA antes de gerar qualquer arquivo.
    worst = 99.0
    for label, fg, bg in CONTRAST_GATES:
        v = contrast(fg, bg)
        worst = min(worst, v)
        status = "ok   " if v >= 4.5 else "FALHA"
        print("%s %5.2f:1  %s" % (status, v, label))
    if worst < 4.5:
        sys.exit("paleta nao passa AA (pior par: %.2f:1)" % worst)

    gtk3 = build_gtk3(read_adwaita_gtk3())
    gtk4 = build_gtk4()

    for sub, name, content in [
        ("gtk-3.0", "gtk.css", gtk3),
        ("gtk-3.0", "gtk-dark.css", gtk3),
        ("gtk-4.0", "gtk.css", gtk4),
        ("gtk-4.0", "gtk-dark.css", gtk4),
    ]:
        d = os.path.join(args.out, sub)
        os.makedirs(d, exist_ok=True)
        p = os.path.join(d, name)
        with open(p, "w", encoding="utf-8") as fh:
            fh.write(content)
        print("escrito %s (%d linhas)" % (p, content.count("\n")))

    # glifos: os mesmos SVGs servem GTK3 e GTK4
    for sub in ("gtk-3.0", "gtk-4.0"):
        ad = os.path.join(args.out, sub, "assets")
        os.makedirs(ad, exist_ok=True)
        for name, content in sorted(ASSETS.items()):
            with open(os.path.join(ad, name), "w", encoding="utf-8") as fh:
                fh.write(content)
        print("escrito %s/ (%d glifos)" % (ad, len(ASSETS)))


if __name__ == "__main__":
    main()
