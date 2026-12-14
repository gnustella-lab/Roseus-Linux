#!/usr/bin/env python3
"""Gera o tema Cinnamon Roseus em overlay/includes.chroot/usr/share/themes/Roseus/.

O tema nao e editado a mao: este script escreve o cinnamon.css e o
metacity-theme-3.xml a partir da paleta do desktop e
delega os SVGs/PNGs tridimensionais a resources/theme/gen-theme-assets.py.

Deterministico: mesma paleta + mesmo codigo = bytes identicos. Nao usa data,
hostname nem horario.

Uso: python3 scripts/gen-theme.py [--check]
     --check  nao escreve; sai 1 se algum arquivo do overlay estiver diferente
             do que o gerador produz (bom para o CI).
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
THEME = ROOT / "overlay/includes.chroot/usr/share/themes/Roseus"
ASSETS_SCRIPT = ROOT / "resources/theme/gen-theme-assets.py"

# --- tokens escuros: grafite com acento rosa (#e978a0) -----------
# ROSE e o acento de marca; ROSE_DEEP e a versao escura usada como fundo de
# selecao (CREAM sobre ele fica em 5.4:1). Nao ha laranja na paleta.
# CREAM e MUTED seguem o pack (--text / --text-2): CREAM fica em 17.0:1 sobre
# PLUM_DARK e 14.0:1 sobre SURFACE; MUTED em 5.7:1 sobre SURFACE.
PLUM_DARK = "#101114"
PLUM = "#1b1d21"
ROSE_DEEP = "#a83e63"
ROSE = "#e978a0"
ROSE_LIGHT = "#f2a0ba"
CREAM = "#f2f3f5"
MUTED = "#9a9ca3"

# --- superficies, bordas e estados ----------------------------
# As bordas sao misturas de branco sobre SURFACE (#222429), exatamente como os
# rgba(255,255,255,.09/.16) do Roseus Design Pack:
#   BORDER        = SURFACE + 9%  de branco = #36383c
#   BORDER_STRONG = SURFACE + 16% de branco = #45474b (borda em foco)
# Sao neutras de proposito: a borda so separa superficies; quem carrega o
# acento e ROSE/ROSE_DEEP. Uma borda rosada puxava a superficie para o rosa e
# sujava o cinza do pack.
SURFACE = "#222429"
SURFACE_ALT = "#292c32"
FIELD = "#2e3137"
BORDER = "#36383c"
BORDER_STRONG = "#45474b"
ACCENT_HOVER = "#b8456e"
ACCENT_ACTIVE = "#8e3454"

# --- cores de sistema (as mesmas de scripts/gen-theme-gtk.py) --------------
# BLUE e o azul do pack para selecao de texto e hover de link; o ink sobre ele
# e PLUM_DARK (5.2:1). BLUE_SOFT e o tom do link normal, o que le em texto
# (6.3:1 sobre SURFACE; BLUE puro fica em 4.3:1). ERROR_FG/WARNING_FG/SUCCESS_FG sao os
# mixes AA que o GTK ja usa; RED/AMBER/GREEN ficam crus para barras e badges,
# onde o tom puro e o que importa.
BLUE = "#0a84ff"
BLUE_SOFT = "#5aa9ff"
RED = "#ff453a"
AMBER = "#ffb224"
GREEN = "#34c759"
ERROR_FG = "#fa827b"
WARNING_FG = "#fbc663"
SUCCESS_FG = "#6dd488"

INDEX_THEME = """\
[Desktop Entry]
Type=X-GNOME-Metatheme
Name=Roseus
Name[pt_BR]=Roseus
Comment=Tema escuro da Roseus Linux, derivado da paleta oficial
Comment[pt_BR]=Tema escuro da Roseus Linux, derivado da paleta oficial
Encoding=UTF-8

[X-GNOME-Metatheme]
GtkTheme=Roseus
MetacityTheme=Roseus
IconTheme=Roseus
CursorTheme=Adwaita
ButtonLayout=:minimize,maximize,close
"""

# O cinnamon.css eh grande; fica em resources/theme/cinnamon.css.in para o
# script so substituir os tokens de cor.
CINNAMON_TEMPLATE = ROOT / "resources/theme/cinnamon.css.in"

COLOR_TOKENS = {
    "@PLUM_DARK@": PLUM_DARK,
    "@PLUM@": PLUM,
    "@ROSE_DEEP@": ROSE_DEEP,
    "@ROSE@": ROSE,
    "@ROSE_LIGHT@": ROSE_LIGHT,
    "@CREAM@": CREAM,
    "@MUTED@": MUTED,
    "@SURFACE@": SURFACE,
    "@SURFACE_ALT@": SURFACE_ALT,
    "@FIELD@": FIELD,
    "@BORDER_STRONG@": BORDER_STRONG,
    "@BORDER@": BORDER,
    "@ACCENT_HOVER@": ACCENT_HOVER,
    "@ACCENT_ACTIVE@": ACCENT_ACTIVE,
    "@BLUE@": BLUE,
    "@BLUE_SOFT@": BLUE_SOFT,
    "@RED@": RED,
    "@AMBER@": AMBER,
    "@GREEN@": GREEN,
    "@ERROR_FG@": ERROR_FG,
    "@WARNING_FG@": WARNING_FG,
    "@SUCCESS_FG@": SUCCESS_FG,
}

# Mesmas cores em "r, g, b" para os rgba() do CSS.
RGB_TOKENS = {
    "@PLUM_DARK_RGB@": ", ".join(map(str, bytes.fromhex(PLUM_DARK[1:]))),
    "@PLUM_RGB@": ", ".join(map(str, bytes.fromhex(PLUM[1:]))),
    "@ROSE_DEEP_RGB@": ", ".join(map(str, bytes.fromhex(ROSE_DEEP[1:]))),
    "@ROSE_RGB@": ", ".join(map(str, bytes.fromhex(ROSE[1:]))),
    "@ROSE_LIGHT_RGB@": ", ".join(map(str, bytes.fromhex(ROSE_LIGHT[1:]))),
    "@CREAM_RGB@": ", ".join(map(str, bytes.fromhex(CREAM[1:]))),
    "@MUTED_RGB@": ", ".join(map(str, bytes.fromhex(MUTED[1:]))),
    "@SURFACE_RGB@": ", ".join(map(str, bytes.fromhex(SURFACE[1:]))),
    "@SURFACE_ALT_RGB@": ", ".join(map(str, bytes.fromhex(SURFACE_ALT[1:]))),
    "@FIELD_RGB@": ", ".join(map(str, bytes.fromhex(FIELD[1:]))),
    "@BORDER_RGB@": ", ".join(map(str, bytes.fromhex(BORDER[1:]))),
    "@BORDER_STRONG_RGB@": ", ".join(map(str, bytes.fromhex(BORDER_STRONG[1:]))),
    "@ACCENT_HOVER_RGB@": ", ".join(map(str, bytes.fromhex(ACCENT_HOVER[1:]))),
    "@ACCENT_ACTIVE_RGB@": ", ".join(map(str, bytes.fromhex(ACCENT_ACTIVE[1:]))),
    "@BLUE_RGB@": ", ".join(map(str, bytes.fromhex(BLUE[1:]))),
    "@BLUE_SOFT_RGB@": ", ".join(map(str, bytes.fromhex(BLUE_SOFT[1:]))),
    "@ERROR_FG_RGB@": ", ".join(map(str, bytes.fromhex(ERROR_FG[1:]))),
    "@WARNING_FG_RGB@": ", ".join(map(str, bytes.fromhex(WARNING_FG[1:]))),
    "@SUCCESS_FG_RGB@": ", ".join(map(str, bytes.fromhex(SUCCESS_FG[1:]))),
}


def render_cinnamon_css() -> str:
    text = CINNAMON_TEMPLATE.read_text(encoding="utf-8")
    for token, value in {**COLOR_TOKENS, **RGB_TOKENS}.items():
        text = text.replace(token, value)
    return text


METACITY_XML = """\
<?xml version="1.0"?>
<!--
  Roseus - decoracao de janela para o Cinnamon (metacity-theme-3).
  Gerado por scripts/gen-theme.py a partir da paleta oficial.
  Cores fixas (nao gtk:custom): o Cinnamon nao repassa variaveis do GTK ao
  Metacity, e um tema que depende disso cai no cinza padrao.
-->
<metacity_theme>
<info>
  <name>Roseus</name>
  <author>Roseus Linux</author>
  <copyright>MIT</copyright>
  <date>2026</date>
  <description>Tema escuro da Roseus: barra de titulo grafite, borda clara em foco, cantos de 16px e titlebar de 30px (spec de janelas).</description>
</info>

<constant name="C_wm_bg" value="%(PLUM_DARK)s" />
<constant name="C_wm_bg_unfocused" value="%(PLUM_DARK)s" />
<constant name="C_wm_titlebar" value="%(SURFACE)s" />
<constant name="C_wm_titlebar_unfocused" value="%(PLUM_DARK)s" />
<constant name="C_wm_titlebar_edge" value="%(PLUM)s" />
<constant name="C_wm_border" value="%(BORDER_STRONG)s" />
<constant name="C_wm_border_unfocused" value="%(PLUM)s" />
<constant name="C_wm_highlight" value="%(BORDER)s" />

<constant name="C_title_focused" value="%(CREAM)s" />
<constant name="C_title_unfocused" value="%(MUTED)s" />

<constant name="C_button_close_bg_focused" value="%(ROSE_DEEP)s" />
<constant name="C_button_close_bg_hover" value="%(ACCENT_HOVER)s" />
<constant name="C_button_close_bg_active" value="%(ACCENT_ACTIVE)s" />
<constant name="C_icon_close_bg" value="%(CREAM)s" />

<constant name="C_button_bg_hover" value="%(PLUM)s" />
<constant name="C_button_bg_active" value="%(ROSE_DEEP)s" />

<constant name="C_icon_bg_focused" value="%(CREAM)s" />
<constant name="C_icon_bg_unfocused" value="%(MUTED)s" />
<constant name="C_icon_bg_hover" value="%(ROSE_LIGHT)s" />
<constant name="C_icon_bg_active" value="%(CREAM)s" />

<frame_geometry name="normal" title_scale="medium" rounded_top_left="16" rounded_top_right="16" rounded_bottom_left="16" rounded_bottom_right="16">
\t<distance name="left_width" value="1" />
\t<distance name="right_width" value="1" />
\t<distance name="bottom_height" value="1" />
\t<distance name="left_titlebar_edge" value="0" />
\t<distance name="right_titlebar_edge" value="0" />
\t<distance name="title_vertical_pad" value="4" />
\t<border name="title_border" left="12" right="10" top="4" bottom="4" />
\t<border name="button_border" left="0" right="0" top="0" bottom="0" />
\t<distance name="button_width" value="26" />
\t<distance name="button_height" value="26" />
</frame_geometry>

<frame_geometry name="maximized" parent="normal" rounded_top_left="false" rounded_top_right="false" rounded_bottom_left="false" rounded_bottom_right="false">
\t<distance name="left_width" value="0" />
\t<distance name="right_width" value="0" />
\t<distance name="bottom_height" value="1" />
</frame_geometry>

<frame_geometry name="tiled_left" parent="normal" rounded_top_left="false" rounded_top_right="false" rounded_bottom_left="false" rounded_bottom_right="false">
\t<distance name="left_width" value="0" />
\t<distance name="right_width" value="1" />
\t<distance name="bottom_height" value="1" />
</frame_geometry>

<frame_geometry name="tiled_right" parent="normal" rounded_top_left="false" rounded_top_right="false" rounded_bottom_left="false" rounded_bottom_right="false">
\t<distance name="left_width" value="1" />
\t<distance name="right_width" value="0" />
\t<distance name="bottom_height" value="1" />
</frame_geometry>

<frame_geometry name="utility" title_scale="small" rounded_top_left="12" rounded_top_right="12" rounded_bottom_left="12" rounded_bottom_right="12">
\t<distance name="left_width" value="1" />
\t<distance name="right_width" value="1" />
\t<distance name="bottom_height" value="1" />
\t<distance name="left_titlebar_edge" value="3" />
\t<distance name="right_titlebar_edge" value="3" />
\t<distance name="title_vertical_pad" value="2" />
\t<border name="title_border" left="2" right="2" top="4" bottom="3" />
\t<border name="button_border" left="0" right="0" top="2" bottom="2" />
\t<aspect_ratio name="button" value="1" />
</frame_geometry>

<frame_geometry name="border" has_title="false">
\t<distance name="left_width" value="1" />
\t<distance name="right_width" value="1" />
\t<distance name="bottom_height" value="1" />
\t<distance name="button_width" value="0" />
\t<distance name="button_height" value="0" />
\t<distance name="title_vertical_pad" value="4" />
\t<border name="title_border" left="0" right="0" top="0" bottom="0" />
\t<border name="button_border" left="0" right="0" top="0" bottom="0" />
</frame_geometry>

<frame_geometry name="attached" title_scale="medium" hide_buttons="true" rounded_top_left="12" rounded_top_right="12" rounded_bottom_left="12" rounded_bottom_right="12" parent="normal">
</frame_geometry>

<draw_ops name="entire_background_focused">
\t<rectangle color="C_wm_bg" x="0" y="0" width="width" height="height" filled="true" />
</draw_ops>

<draw_ops name="entire_background_unfocused">
\t<rectangle color="C_wm_bg_unfocused" x="0" y="0" width="width" height="height" filled="true" />
</draw_ops>

<draw_ops name="rounded_border_focused">
\t<line color="C_wm_border" x1="16" y1="0" x2="width-17" y2="0" />
\t<line color="C_wm_border" x1="16" y1="height-1" x2="width-17" y2="height-1" />
\t<line color="C_wm_border" x1="0" y1="16" x2="0" y2="height-17" />
\t<line color="C_wm_border" x1="width-1" y1="16" x2="width-1" y2="height-17" />
\t<arc color="C_wm_border" x="0" y="0" width="32" height="32" start_angle="270" extent_angle="90" />
\t<arc color="C_wm_border" x="width-33" y="0" width="32" height="32" start_angle="0" extent_angle="90" />
\t<arc color="C_wm_border" x="0" y="height-33" width="32" height="32" start_angle="180" extent_angle="90" />
\t<arc color="C_wm_border" x="width-33" y="height-33" width="32" height="32" start_angle="90" extent_angle="-90" />
</draw_ops>

<draw_ops name="rounded_border_unfocused">
\t<line color="C_wm_border_unfocused" x1="16" y1="0" x2="width-17" y2="0" />
\t<line color="C_wm_border_unfocused" x1="16" y1="height-1" x2="width-17" y2="height-1" />
\t<line color="C_wm_border_unfocused" x1="0" y1="16" x2="0" y2="height-17" />
\t<line color="C_wm_border_unfocused" x1="width-1" y1="16" x2="width-1" y2="height-17" />
\t<arc color="C_wm_border_unfocused" x="0" y="0" width="32" height="32" start_angle="270" extent_angle="90" />
\t<arc color="C_wm_border_unfocused" x="width-33" y="0" width="32" height="32" start_angle="0" extent_angle="90" />
\t<arc color="C_wm_border_unfocused" x="0" y="height-33" width="32" height="32" start_angle="180" extent_angle="90" />
\t<arc color="C_wm_border_unfocused" x="width-33" y="height-33" width="32" height="32" start_angle="90" extent_angle="-90" />
</draw_ops>

<draw_ops name="border_tiled_left_focused">
\t<line x1="width-1" y1="0" x2="width-1" y2="height" color="C_wm_border" />
</draw_ops>

<draw_ops name="border_tiled_left_unfocused">
\t<line x1="width-1" y1="0" x2="width-1" y2="height" color="C_wm_border_unfocused" />
</draw_ops>

<draw_ops name="border_tiled_right_focused">
\t<line x1="0" y1="0" x2="0" y2="height" color="C_wm_border" />
</draw_ops>

<draw_ops name="border_tiled_right_unfocused">
\t<line x1="0" y1="0" x2="0" y2="height" color="C_wm_border_unfocused" />
</draw_ops>

<!-- Titlebar de 30px em SURFACE (foco) e PLUM_DARK (sem foco), com 1px de
     separacao PLUM na base, como o win-bar da spec de janelas. -->
<draw_ops name="titlebar_fill_focused">
\t<rectangle color="C_wm_titlebar" x="0" y="0" width="width" height="height" filled="true" />
\t<line color="C_wm_titlebar_edge" x1="0" y1="height-1" x2="width-1" y2="height-1" />
</draw_ops>

<draw_ops name="titlebar_fill_unfocused">
\t<rectangle color="C_wm_titlebar_unfocused" x="0" y="0" width="width" height="height" filled="true" />
\t<line color="C_wm_titlebar_edge" x1="0" y1="height-1" x2="width-1" y2="height-1" />
</draw_ops>

<draw_ops name="hilight">
\t<line x1="0" y1="0" x2="width-1" y2="0" color="C_wm_highlight" />
</draw_ops>

<draw_ops name="rounded_hilight">
\t<line x1="16" y1="0" x2="width-17" y2="0" color="C_wm_highlight" />
\t<arc color="C_wm_highlight" x="0" y="0" width="32" height="32" start_angle="270" extent_angle="90" />
\t<arc color="C_wm_highlight" x="width-33" y="0" width="32" height="32" start_angle="0" extent_angle="90" />
</draw_ops>

<draw_ops name="rounded_titlebar_focused">
\t<include name="titlebar_fill_focused" />
\t<include name="rounded_hilight" />
</draw_ops>

<draw_ops name="title_focused">
\t<title version="&lt; 3.1"
\t\tx="(0 `max` ((width - title_width) / 2))"
\t\ty="(0 `max` ((height - title_height) / 2))"
\t\tcolor="C_title_focused" />
\t<title version="&gt;= 3.1"
\t\tx="(0 `max` ((frame_x_center - title_width / 2) `min` (width - title_width)))"
\t\ty="(0 `max` ((height - title_height) / 2))"
\t\tellipsize_width="width"
\t\tcolor="C_title_focused" />
</draw_ops>

<draw_ops name="title_unfocused">
\t<title version="&lt; 3.1"
\t\tx="(0 `max` ((width - title_width) / 2))"
\t\ty="(0 `max` ((height - title_height) / 2))"
\t\tcolor="C_title_unfocused" />
\t<title version="&gt;= 3.1"
\t\tx="(0 `max` ((frame_x_center - title_width / 2) `min` (width - title_width)))"
\t\ty="(0 `max` ((height - title_height) / 2))"
\t\tellipsize_width="width"
\t\tcolor="C_title_unfocused" />
</draw_ops>

%(BUTTONS)s
<draw_ops name="blank">
<!-- nada -->
</draw_ops>

<frame_style name="normal_focused" geometry="normal">
\t<piece position="entire_background" draw_ops="entire_background_focused" />
\t<piece position="titlebar" draw_ops="rounded_titlebar_focused" />
\t<piece position="title" draw_ops="title_focused" />
\t<piece position="overlay" draw_ops="rounded_border_focused" />
%(BUTTON_PIECES)s
</frame_style>

<frame_style name="normal_unfocused" geometry="normal" parent="normal_focused">
\t<piece position="entire_background" draw_ops="entire_background_unfocused" />
\t<piece position="titlebar" draw_ops="titlebar_fill_unfocused" />
\t<piece position="title" draw_ops="title_unfocused" />
\t<piece position="overlay" draw_ops="rounded_border_unfocused" />
\t<button function="close" state="normal" draw_ops="close_unfocused" />
\t<button function="maximize" state="normal" draw_ops="maximize_unfocused" />
\t<button function="minimize" state="normal" draw_ops="minimize_unfocused" />
\t<button function="menu" state="normal" draw_ops="menu_unfocused" />
\t<button function="shade" state="normal" draw_ops="shade_unfocused" />
\t<button function="unshade" state="normal" draw_ops="unshade_unfocused" />
\t<button function="stick" state="normal" draw_ops="stick_unfocused" />
\t<button function="unstick" state="normal" draw_ops="unstick_unfocused" />
</frame_style>

<frame_style name="maximized_focused" geometry="maximized" parent="normal_focused">
\t<piece position="entire_background" draw_ops="entire_background_focused" />
\t<piece position="titlebar" draw_ops="titlebar_fill_focused" />
\t<piece position="title" draw_ops="title_focused" />
\t<piece position="overlay"><draw_ops></draw_ops></piece>
\t<button function="maximize" state="normal" draw_ops="unmaximize_focused" />
\t<button function="maximize" state="prelight" draw_ops="unmaximize_focused_prelight" />
\t<button function="maximize" state="pressed" draw_ops="unmaximize_focused_pressed" />
</frame_style>

<frame_style name="maximized_unfocused" geometry="maximized" parent="normal_unfocused">
\t<piece position="entire_background" draw_ops="entire_background_unfocused" />
\t<piece position="titlebar" draw_ops="titlebar_fill_unfocused" />
\t<piece position="title" draw_ops="title_unfocused" />
\t<piece position="overlay"><draw_ops></draw_ops></piece>
\t<button function="maximize" state="normal" draw_ops="unmaximize_unfocused" />
</frame_style>

<frame_style name="tiled_left_focused" geometry="tiled_left" parent="maximized_focused">
\t<piece position="overlay" draw_ops="border_tiled_left_focused" />
\t<button function="maximize" state="normal" draw_ops="maximize_focused" />
\t<button function="maximize" state="prelight" draw_ops="maximize_focused_prelight" />
\t<button function="maximize" state="pressed" draw_ops="maximize_focused_pressed" />
</frame_style>

<frame_style name="tiled_left_unfocused" geometry="tiled_left" parent="maximized_unfocused">
\t<piece position="overlay" draw_ops="border_tiled_left_unfocused" />
\t<button function="maximize" state="normal" draw_ops="maximize_unfocused" />
</frame_style>

<frame_style name="tiled_right_focused" geometry="tiled_right" parent="maximized_focused">
\t<piece position="overlay" draw_ops="border_tiled_right_focused" />
\t<button function="maximize" state="normal" draw_ops="maximize_focused" />
\t<button function="maximize" state="prelight" draw_ops="maximize_focused_prelight" />
\t<button function="maximize" state="pressed" draw_ops="maximize_focused_pressed" />
</frame_style>

<frame_style name="tiled_right_unfocused" geometry="tiled_right" parent="maximized_unfocused">
\t<piece position="overlay" draw_ops="border_tiled_right_unfocused" />
\t<button function="maximize" state="normal" draw_ops="maximize_unfocused" />
</frame_style>

<frame_style name="utility_focused" geometry="utility" parent="normal_focused">
</frame_style>

<frame_style name="utility_unfocused" geometry="utility" parent="normal_unfocused">
</frame_style>

<frame_style name="border" geometry="border" parent="normal_focused">
\t<piece position="title" draw_ops="blank" />
</frame_style>

<frame_style_set name="normal">
\t<frame focus="yes" state="normal" resize="both" style="normal_focused" />
\t<frame focus="no" state="normal" resize="both" style="normal_unfocused" />
\t<frame focus="yes" state="maximized" style="maximized_focused" />
\t<frame focus="no" state="maximized" style="maximized_unfocused" />
\t<frame focus="yes" state="shaded" style="normal_focused" />
\t<frame focus="no" state="shaded" style="normal_unfocused" />
\t<frame focus="yes" state="maximized_and_shaded" style="maximized_focused" />
\t<frame focus="no" state="maximized_and_shaded" style="maximized_unfocused" />
\t<frame version="&gt;= 3.3" focus="yes" state="tiled_left" style="tiled_left_focused" />
\t<frame version="&gt;= 3.3" focus="no" state="tiled_left" style="tiled_left_unfocused" />
\t<frame version="&gt;= 3.3" focus="yes" state="tiled_right" style="tiled_right_focused" />
\t<frame version="&gt;= 3.3" focus="no" state="tiled_right" style="tiled_right_unfocused" />
\t<frame version="&gt;= 3.3" focus="yes" state="tiled_left_and_shaded" style="tiled_left_focused" />
\t<frame version="&gt;= 3.3" focus="no" state="tiled_left_and_shaded" style="tiled_left_unfocused" />
\t<frame version="&gt;= 3.3" focus="yes" state="tiled_right_and_shaded" style="tiled_right_focused" />
\t<frame version="&gt;= 3.3" focus="no" state="tiled_right_and_shaded" style="tiled_right_unfocused" />
</frame_style_set>

<frame_style_set name="utility">
\t<frame focus="yes" state="normal" resize="both" style="utility_focused" />
\t<frame focus="no" state="normal" resize="both" style="utility_unfocused" />
\t<frame focus="yes" state="maximized" style="blank" />
\t<frame focus="no" state="maximized" style="blank" />
\t<frame focus="yes" state="shaded" style="utility_focused" />
\t<frame focus="no" state="shaded" style="utility_unfocused" />
\t<frame focus="yes" state="maximized_and_shaded" style="blank" />
\t<frame focus="no" state="maximized_and_shaded" style="blank" />
</frame_style_set>

<frame_style_set name="border">
\t<frame focus="yes" state="normal" resize="both" style="border" />
\t<frame focus="no" state="normal" resize="both" style="border" />
\t<frame focus="yes" state="maximized" style="border" />
\t<frame focus="no" state="maximized" style="border" />
\t<frame focus="yes" state="shaded" style="border" />
\t<frame focus="no" state="shaded" style="border" />
\t<frame focus="yes" state="maximized_and_shaded" style="border" />
\t<frame focus="no" state="maximized_and_shaded" style="border" />
</frame_style_set>

<window type="normal" style_set="normal" />
<window type="dialog" style_set="normal" />
<window type="modal_dialog" style_set="normal" />
<window type="menu" style_set="normal" />
<window type="utility" style_set="utility" />
<window type="border" style_set="border" />
<window version="&gt;= 3.2" type="attached" style_set="normal" />

</metacity_theme>
"""

# Botoes do metacity: (nome do glifo, cor do glifo por estado)
BUTTON_GLYPHS = {
    "menu": "menu-icon.svg",
    "close": "close-icon.svg",
    "maximize": "max-icon.svg",
    "minimize": "min-icon.svg",
    "shade": "shade-icon.svg",
    "unshade": "unshade-icon.svg",
    "stick": "stick-icon.svg",
    "unstick": "unstick-icon.svg",
}


def render_draw_ops() -> str:
    """draw_ops de cada botao em normal/prelight/pressed."""
    chunks = []
    for function, glyph in BUTTON_GLYPHS.items():
        chunks.append(
            f'<draw_ops name="{function}_focused">\n'
            f'\t<image filename="{glyph}" colorize="C_icon_bg_focused" '
            'x="(width-object_width)/2" y="(height-object_height)/2" '
            'width="object_width" height="object_height" />\n'
            "</draw_ops>\n"
        )
        for state, bg_icon, bg_button in (
            ("prelight", "C_icon_bg_hover", "C_button_close_bg_hover"
             if function == "close" else "C_button_bg_hover"),
            ("pressed", "C_icon_bg_active", "C_button_close_bg_active"
             if function == "close" else "C_button_bg_active"),
        ):
            chunks.append(
                f'<draw_ops name="{function}_focused_{state}">\n'
                f'\t<image filename="button-bg.svg" colorize="{bg_button}" '
                'x="(width-object_width)/2" y="(height-object_height)/2" '
                'width="object_width" height="object_height" />\n'
                f'\t<image filename="{glyph}" colorize="{bg_icon}" '
                'x="(width-object_width)/2" y="(height-object_height)/2" '
                'width="object_width" height="object_height" />\n'
                "</draw_ops>\n"
            )
        chunks.append(
            f'<draw_ops name="{function}_unfocused">\n'
            f'\t<image filename="{glyph}" colorize="C_icon_bg_unfocused" '
            'x="(width-object_width)/2" y="(height-object_height)/2" '
            'width="object_width" height="object_height" />\n'
            "</draw_ops>\n"
        )
    # botoes de close usam o fundo de destaque no estado normal
    chunks.append(
        '<draw_ops name="close_focused">\n'
        '\t<image filename="button-bg.svg" colorize="C_button_close_bg_focused" '
        'x="(width-object_width)/2" y="(height-object_height)/2" '
        'width="object_width" height="object_height" />\n'
        '\t<image filename="close-icon.svg" colorize="C_icon_close_bg" '
        'x="(width-object_width)/2" y="(height-object_height)/2" '
        'width="object_width" height="object_height" />\n'
        "</draw_ops>\n"
    )
    return "\n".join(chunks)


def render_button_pieces() -> str:
    """pieces de botao do frame_style normal_focused."""
    lines = []
    for function in BUTTON_GLYPHS:
        lines.append(f'\t<button function="{function}" state="normal" draw_ops="{function}_focused" />')
        lines.append(f'\t<button function="{function}" state="prelight" draw_ops="{function}_focused_prelight" />')
        lines.append(f'\t<button function="{function}" state="pressed" draw_ops="{function}_focused_pressed" />')
    for function in ("above", "unabove"):
        lines.append(f'\t<button function="{function}" state="normal"><draw_ops></draw_ops></button>')
        lines.append(f'\t<button function="{function}" state="pressed"><draw_ops></draw_ops></button>')
    return "\n".join(lines)


def render_metacity() -> str:
    # METACITY_XML usa interpolacao %(NOME)s com os nomes puros.
    values = {k.strip("@"): v for k, v in COLOR_TOKENS.items()}
    values["BUTTONS"] = render_draw_ops()
    values["BUTTON_PIECES"] = render_button_pieces()
    return METACITY_XML % values


def targets() -> dict[Path, str]:
    out = {
        THEME / "index.theme": INDEX_THEME,
        THEME / "cinnamon/cinnamon.css": render_cinnamon_css(),
        THEME / "metacity-1/metacity-theme-3.xml": render_metacity(),
    }
    return out


def main() -> int:
    check = "--check" in sys.argv

    if not ASSETS_SCRIPT.exists():
        print(f"FALHA {ASSETS_SCRIPT} nao existe", file=sys.stderr)
        return 1

    written = []
    stale = []
    for path, content in targets().items():
        path.parent.mkdir(parents=True, exist_ok=True)
        if check:
            current = path.read_text(encoding="utf-8") if path.exists() else ""
            if current != content:
                stale.append(path)
            continue
        path.write_text(content, encoding="utf-8")
        written.append(path)

    if check:
        for path in stale:
            print(f"FALHA {path.relative_to(ROOT)} difere do gerador; rode `make theme`",
                  file=sys.stderr)
        if stale:
            return 1
        print("ok    tema Roseus em sincronia com scripts/gen-theme.py")
        return 0

    # SVGs, corner-ripple.png e thumbnail.png vem do gerador de assets.
    sys.path.insert(0, str(ASSETS_SCRIPT.parent))
    import importlib.util

    spec = importlib.util.spec_from_file_location("gen_theme_assets", ASSETS_SCRIPT)
    if spec is None or spec.loader is None:
        print(f"FALHA nao foi possivel carregar {ASSETS_SCRIPT}", file=sys.stderr)
        return 1
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    sys.argv = ["gen-theme-assets.py", str(THEME)]
    rc = module.main()
    if rc != 0:
        return rc

    for path in written:
        print(f"ok    {path.relative_to(ROOT)}")
    print(f"ok    tema Roseus gerado em {THEME.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
