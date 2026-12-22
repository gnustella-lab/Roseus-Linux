#!/usr/bin/env python3
"""Gera o tema Roseus-Claro (GTK3 e GTK4) a partir do Adwaita claro.

Uso: python3 scripts/gen-theme-claro.py [--check]

As folhas em resources/theme/base/*-light.css saem do gresource da libgtk 3.24
e 4.18. Aqui só as cores mudam: o azul do Adwaita vira o rosa da distro, escuro
o bastante para texto branco (5:1), e os cinzas quentes ficam neutros. As
imagens continuam vindo da própria libgtk.

O painel, a ilha e o menu são do Cinnamon e continuam escuros nos dois modos;
no Cinnamon 6.4 a moldura das janelas vem do tema GTK. Quem troca de modo é
Configurações > Temas (usr/share/cinnamon/styles.d/roseus.styles).
"""
import colorsys
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = ROOT / "resources/theme/base"
OUT = ROOT / "overlay/includes.chroot/usr/share/themes/Roseus-Claro"
MATIZ_ROSA = 340 / 360

INDEX = """\
[Desktop Entry]
Type=X-GNOME-Metatheme
Name=Roseus-Claro
Comment=Light variant of the Roseus Linux theme
Comment[pt_BR]=Variante clara do tema da Roseus Linux
Encoding=UTF-8

[X-GNOME-Metatheme]
GtkTheme=Roseus-Claro
IconTheme=Roseus
CursorTheme=Adwaita
ButtonLayout=:minimize,maximize,close
"""


def cor(r, g, b):
    h, l, s = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
    if s > 0.25 and 190 / 360 <= h <= 235 / 360:
        # #3584e4 -> rosa em que o branco lê a 5:1; claros e escuros acompanham.
        h, s = MATIZ_ROSA, s * 0.62
        l = l * 0.88 if l < 0.75 else l
    elif s < 0.25 or max(r, g, b) - min(r, g, b) < 16:
        h, s = 225 / 360, min(s, 0.06)
    return tuple(round(v * 255) for v in colorsys.hls_to_rgb(h, l, s))


def recolore(css, recurso):
    css = re.sub(
        r"#([0-9a-fA-F]{6})\b",
        lambda m: "#%02x%02x%02x" % cor(*bytes.fromhex(m.group(1))), css)
    css = re.sub(
        r"(rgba?\(\s*)(\d+)(\s*,\s*)(\d+)(\s*,\s*)(\d+)",
        lambda m: "%s%d%s%d%s%d" % (
            m.group(1), *[x for par in zip(
                cor(int(m.group(2)), int(m.group(4)), int(m.group(6))),
                (m.group(3), m.group(5), "")) for x in par][:-1]), css)
    return css.replace('url("assets/', f'url("resource://{recurso}/assets/')


def alvos():
    aviso = "/* Gerado por scripts/gen-theme-claro.py; não edite. */\n"
    gtk3 = (BASE / "gtk3-adwaita-light.css").read_text(encoding="utf-8")
    gtk4 = (BASE / "gtk4-default-light.css").read_text(encoding="utf-8")
    return {
        OUT / "index.theme": INDEX,
        OUT / "gtk-3.0/gtk.css": aviso + recolore(gtk3, "/org/gtk/libgtk/theme/Adwaita"),
        OUT / "gtk-4.0/gtk.css": aviso + recolore(gtk4, "/org/gtk/libgtk/theme/Default"),
    }


def main():
    velhos = []
    for caminho, texto in alvos().items():
        if "--check" in sys.argv:
            if not caminho.exists() or caminho.read_text(encoding="utf-8") != texto:
                velhos.append(caminho)
            continue
        caminho.parent.mkdir(parents=True, exist_ok=True)
        caminho.write_text(texto, encoding="utf-8")
    for caminho in velhos:
        print(f"FALHA {caminho.relative_to(ROOT)} difere do gerador; rode 'make theme'")
    if not velhos:
        print("ok    tema Roseus-Claro em sincronia com scripts/gen-theme-claro.py")
    return 1 if velhos else 0


if __name__ == "__main__":
    raise SystemExit(main())
