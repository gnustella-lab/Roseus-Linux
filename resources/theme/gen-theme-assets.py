#!/usr/bin/env python3
"""Gera os assets do tema Cinnamon Roseus: SVGs e PNGs escritos do zero.

Nada aqui e copiado de outro tema — as formas sao triviais (retangulos
arredondados, circulos, chevrons) e as cores vem so da paleta oficial. Isso
mantem o tema sob a mesma licenca do repositorio (MIT) e garante que todo
hexadecimal seja rastreavel ate scripts/gen-assets.py.

Uso: python3 gen-theme-assets.py <dir-do-tema>
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

# Paleta espelhada de scripts/gen-theme.py — os dois arquivos tem de casar,
# senao o SVG/PNG do tema fica de outra cor que o cinnamon.css. Ao mexer num,
# mexa no outro e rode `make theme`.
PLUM_DARK = "#101114"
PLUM = "#1b1d21"
ROSE_DEEP = "#a83e63"
ROSE = "#e978a0"
ROSE_LIGHT = "#f2a0ba"
CREAM = "#f2f3f5"
MUTED = "#9a9ca3"

# superficies neutras e bordas = SURFACE + branco (9% e 16%), como no pack
SURFACE = "#222429"
SURFACE_ALT = "#292c32"
FIELD = "#2e3137"
BORDER = "#36383c"
BORDER_STRONG = "#45474b"
ACCENT_HOVER = "#b8456e"

SVG_HEAD = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
    'viewBox="0 0 {w} {h}">\n'
)


def svg(name: str, w: float, h: float, body: str) -> tuple[str, str]:
    return name, SVG_HEAD.format(w=w, h=h) + body + "</svg>\n"


def rounded_rect(x, y, w, h, r, fill, stroke=None, sw=1.0) -> str:
    s = (
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" ry="{r}" '
        f'fill="{fill}"'
    )
    if stroke:
        s += f' stroke="{stroke}" stroke-width="{sw}"'
    return s + "/>\n"


def checkmark(cx, cy, scale, color, width=2.0) -> str:
    p = (
        f"M {cx - 4.2 * scale},{cy + 0.2 * scale} "
        f"L {cx - 1.2 * scale},{cy + 3.2 * scale} "
        f"L {cx + 4.6 * scale},{cy - 3.4 * scale}"
    )
    return (
        f'<path d="{p}" fill="none" stroke="{color}" stroke-width="{width}" '
        'stroke-linecap="round" stroke-linejoin="round"/>\n'
    )


def chevron(cx, cy, size, color, direction="left", width=1.8) -> str:
    half = size / 2
    if direction == "left":
        p = f"M {cx + half * 0.55},{cy - half} L {cx - half * 0.55},{cy} L {cx + half * 0.55},{cy + half}"
    else:
        p = f"M {cx - half * 0.55},{cy - half} L {cx + half * 0.55},{cy} L {cx - half * 0.55},{cy + half}"
    return (
        f'<path d="{p}" fill="none" stroke="{color}" stroke-width="{width}" '
        'stroke-linecap="round" stroke-linejoin="round"/>\n'
    )


def build_svgs() -> dict[str, str]:
    out: dict[str, str] = {}

    # --- checkbox 20x20 ---------------------------------------------------
    out["checkbox-off.svg"] = svg(
        "checkbox-off.svg", 20, 20,
        rounded_rect(1.5, 1.5, 17, 17, 4, FIELD, BORDER_STRONG, 1.2),
    )[1]
    out["checkbox-indeterminate.svg"] = svg(
        "checkbox-indeterminate.svg", 20, 20,
        rounded_rect(1.5, 1.5, 17, 17, 4, ROSE_DEEP, ROSE, 1.2)
        + f'<rect x="5" y="9" width="10" height="2" rx="1" fill="{CREAM}"/>\n',
    )[1]
    out["checkbox.svg"] = svg(
        "checkbox.svg", 20, 20,
        rounded_rect(1.5, 1.5, 17, 17, 4, ROSE_DEEP, ROSE, 1.2)
        + checkmark(10, 10, 1.15, CREAM, 2.1),
    )[1]

    # --- radio 20x20 ------------------------------------------------------
    out["radio-off.svg"] = svg(
        "radio-off.svg", 20, 20,
        rounded_rect(1.5, 1.5, 17, 17, 8.5, FIELD, BORDER_STRONG, 1.2),
    )[1]
    out["radio.svg"] = svg(
        "radio.svg", 20, 20,
        rounded_rect(1.5, 1.5, 17, 17, 8.5, ROSE_DEEP, ROSE, 1.2)
        + f'<circle cx="10" cy="10" r="3.6" fill="{CREAM}"/>\n',
    )[1]

    # --- toggle 46x26 -----------------------------------------------------
    out["toggle-off.svg"] = svg(
        "toggle-off.svg", 46, 26,
        rounded_rect(1, 1, 44, 24, 12, FIELD, BORDER_STRONG, 1.2)
        + f'<circle cx="13" cy="13" r="8.4" fill="{MUTED}"/>\n',
    )[1]
    out["toggle-on.svg"] = svg(
        "toggle-on.svg", 46, 26,
        rounded_rect(1, 1, 44, 24, 12, ROSE_DEEP, ROSE, 1.2)
        + f'<circle cx="33" cy="13" r="8.4" fill="{CREAM}"/>\n',
    )[1]

    # --- close 26x26 ------------------------------------------------------
    def close_glyph(fill_bg: str, stroke: str) -> str:
        return (
            f'<circle cx="13" cy="13" r="12" fill="{fill_bg}" stroke="{stroke}" stroke-width="1"/>\n'
            f'<path d="M 9,9 L 17,17 M 17,9 L 9,17" fill="none" stroke="{CREAM}" '
            'stroke-width="1.9" stroke-linecap="round"/>\n'
        )

    out["close.svg"] = svg("close.svg", 26, 26, close_glyph(SURFACE_ALT, BORDER_STRONG))[1]
    out["close-hover.svg"] = svg("close-hover.svg", 26, 26, close_glyph(ROSE_DEEP, ROSE))[1]

    # --- calendar arrows 16x16 -------------------------------------------
    for direction in ("left", "right"):
        for suffix, color in (("", MUTED), ("-hover", ROSE_LIGHT)):
            name = f"calendar-arrow-{direction}{suffix}.svg"
            out[name] = svg(name, 16, 16, chevron(8, 8, 6.4, color, direction))[1]

    # --- add-workspace 35x200 --------------------------------------------
    def workspace_slab(fill: str, stroke: str, plus: str) -> str:
        return (
            rounded_rect(1, 1, 33, 198, 8, fill, stroke, 1.0)
            + f'<path d="M 17.5,88 L 17.5,112 M 5.5,100 L 29.5,100" fill="none" '
            f'stroke="{plus}" stroke-width="2" stroke-linecap="round"/>\n'
        )

    out["add-workspace.svg"] = svg(
        "add-workspace.svg", 35, 200, workspace_slab(SURFACE_ALT, BORDER, MUTED))[1]
    out["add-workspace-hover.svg"] = svg(
        "add-workspace-hover.svg", 35, 200, workspace_slab(PLUM, ROSE, ROSE_LIGHT))[1]

    # --- trash-icon 400x120 (alvo do "arraste para fechar") ---------------
    out["trash-icon.svg"] = svg(
        "trash-icon.svg", 400, 120,
        rounded_rect(150, 30, 100, 70, 12, SURFACE_ALT, BORDER_STRONG, 1.4)
        + f'<path d="M 175,30 L 175,22 L 225,22 L 225,30" fill="none" stroke="{BORDER_STRONG}" stroke-width="2.4"/>\n'
        + f'<path d="M 172,46 L 228,46" stroke="{BORDER_STRONG}" stroke-width="2"/>\n'
        + f'<path d="M 186,56 L 190,90 M 200,56 L 200,90 M 214,56 L 210,90" '
          f'fill="none" stroke="{MUTED}" stroke-width="2.2" stroke-linecap="round"/>\n',
    )[1]

    # --- metacity button glyphs (16x16, branco; metacity coloriza) --------
    # button-bg: fundo circular que o xml pinta com a cor do estado
    out["button-bg.svg"] = svg(
        "button-bg.svg", 18, 18,
        '<circle cx="9" cy="9" r="8" fill="#ffffff"/>\n',
    )[1]

    out["close-icon.svg"] = svg(
        "close-icon.svg", 16, 16,
        '<path d="M 5,5 L 11,11 M 11,5 L 5,11" fill="none" stroke="#ffffff" '
        'stroke-width="1.7" stroke-linecap="round"/>\n',
    )[1]
    out["min-icon.svg"] = svg(
        "min-icon.svg", 16, 16,
        '<path d="M 4.5,10.5 L 11.5,10.5" fill="none" stroke="#ffffff" '
        'stroke-width="1.7" stroke-linecap="round"/>\n',
    )[1]
    out["max-icon.svg"] = svg(
        "max-icon.svg", 16, 16,
        '<rect x="4.5" y="4.5" width="7" height="7" rx="1.4" fill="none" '
        'stroke="#ffffff" stroke-width="1.6"/>\n',
    )[1]
    out["restore-icon.svg"] = svg(
        "restore-icon.svg", 16, 16,
        '<rect x="3.6" y="5.6" width="6" height="6" rx="1.2" fill="none" '
        'stroke="#ffffff" stroke-width="1.5"/>\n'
        '<path d="M 6.4,5.6 L 6.4,4.2 L 12,4.2 L 12,9.8 L 10.6,9.8" fill="none" '
        'stroke="#ffffff" stroke-width="1.5" stroke-linejoin="round"/>\n',
    )[1]
    out["menu-icon.svg"] = svg(
        "menu-icon.svg", 16, 16,
        '<path d="M 3.4,5 L 12.6,5 M 3.4,8 L 12.6,8 M 3.4,11 L 12.6,11" '
        'fill="none" stroke="#ffffff" stroke-width="1.7" stroke-linecap="round"/>\n',
    )[1]
    out["shade-icon.svg"] = svg(
        "shade-icon.svg", 16, 16,
        '<path d="M 4.6,6.4 L 8,9.8 L 11.4,6.4" fill="none" stroke="#ffffff" '
        'stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>\n',
    )[1]
    out["unshade-icon.svg"] = svg(
        "unshade-icon.svg", 16, 16,
        '<path d="M 4.6,9.6 L 8,6.2 L 11.4,9.6" fill="none" stroke="#ffffff" '
        'stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>\n',
    )[1]
    out["stick-icon.svg"] = svg(
        "stick-icon.svg", 16, 16,
        '<circle cx="8" cy="8" r="2.6" fill="none" stroke="#ffffff" stroke-width="1.6"/>\n'
        '<path d="M 8,2 L 8,4.4 M 8,11.6 L 8,14 M 2,8 L 4.4,8 M 11.6,8 L 14,8" '
        'stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>\n',
    )[1]
    out["unstick-icon.svg"] = svg(
        "unstick-icon.svg", 16, 16,
        '<circle cx="8" cy="8" r="1.5" fill="#ffffff"/>\n',
    )[1]

    return out


def lerp(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def hex2rgb(s: str) -> tuple[int, int, int]:
    return (int(s[1:3], 16), int(s[3:5], 16), int(s[5:7], 16))


def make_corner_ripple(path: Path, size: int = 104) -> None:
    """Gradiente radial ROSE, opaco no canto superior esquerdo e transparente
    no resto — a mesma forma que o Cinnamon espera em corner-ripple.png."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    px = img.load()
    rose = hex2rgb(ROSE)
    for y in range(size):
        for x in range(size):
            d = math.hypot(x, y) / (size * 0.85)
            if d >= 1.0:
                continue
            alpha = int(200 * (1.0 - d) ** 2.1)
            if alpha <= 0:
                continue
            px[x, y] = (rose[0], rose[1], rose[2], min(alpha, 210))
    img.save(path)


def make_thumbnail(path: Path, width: int = 512, height: int = 288) -> None:
    """Miniatura do tema para o cinnamon-settings: painel inferior, menu aberto
    e uma janela com barra de titulo, tudo com a paleta Roseus."""
    img = Image.new("RGB", (width, height), hex2rgb(PLUM))
    d = ImageDraw.Draw(img)

    # fundo tipo papel de parede: brilho radial rose no canto direito
    for y in range(height):
        for x in range(0, width, 2):
            t = y / height
            base = lerp(hex2rgb(PLUM_DARK), hex2rgb(PLUM), t)
            d.point((x, y), fill=base)
    glow = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    cx, cy, r = int(width * 0.74), int(height * 0.46), int(height * 0.46)
    for i in range(r, 0, -2):
        a = int(52 * (1 - i / r) ** 1.6)
        gd.ellipse([cx - i, cy - i, cx + i, cy + i],
                   fill=hex2rgb(ROSE_DEEP) + (max(a, 0),))
    img = Image.alpha_composite(img.convert("RGBA"), glow).convert("RGB")
    d = ImageDraw.Draw(img)

    # janela com barra de titulo
    wx, wy, ww, wh = 56, 42, 300, 178
    d.rounded_rectangle([wx, wy, wx + ww, wy + wh], radius=8, fill=hex2rgb(SURFACE),
                        outline=hex2rgb(BORDER), width=1)
    d.rounded_rectangle([wx + 1, wy + 1, wx + ww - 1, wy + 30], radius=8,
                        fill=hex2rgb(SURFACE_ALT))
    d.rectangle([wx + 1, wy + 22, wx + ww - 1, wy + 30], fill=hex2rgb(SURFACE_ALT))
    d.rounded_rectangle([wx + 8, wy + 7, wx + 150, wy + 13], radius=3, fill=hex2rgb(MUTED))
    for i, color in enumerate((CREAM, CREAM, ROSE_DEEP)):
        cxx = wx + ww - 20 - i * 18
        d.ellipse([cxx - 6, wy + 7, cxx + 6, wy + 19], fill=hex2rgb(color))
    # linhas de texto na janela
    for i in range(4):
        wl = ww - 40 - (i % 2) * 60
        d.rounded_rectangle([wx + 16, wy + 48 + i * 20, wx + 16 + wl, wy + 56 + i * 20],
                            radius=4, fill=hex2rgb(MUTED if i % 2 else PLUM))
    d.rounded_rectangle([wx + 16, wy + 140, wx + 96, wy + 162], radius=6,
                        fill=hex2rgb(ROSE_DEEP))

    # menu aberto, sobreposto a janela
    mx, my, mw, mh = 300, 90, 172, 148
    d.rounded_rectangle([mx, my, mx + mw, my + mh], radius=10, fill=hex2rgb(SURFACE),
                        outline=hex2rgb(BORDER), width=1)
    d.rounded_rectangle([mx + 10, my + 10, mx + mw - 10, my + 32], radius=8,
                        fill=hex2rgb(FIELD), outline=hex2rgb(BORDER), width=1)
    d.ellipse([mx + 17, my + 17, mx + 25, my + 25], outline=hex2rgb(MUTED), width=1)
    for i in range(5):
        item_y = my + 40 + i * 20
        if i == 1:  # item em destaque
            d.rounded_rectangle([mx + 6, item_y, mx + mw - 6, item_y + 18], radius=6,
                                fill=hex2rgb(ROSE_DEEP))
            label_color = CREAM
        else:
            label_color = MUTED
        d.rounded_rectangle([mx + 16, item_y + 5, mx + 24, item_y + 13], radius=2,
                            fill=hex2rgb(label_color))
        d.rounded_rectangle([mx + 30, item_y + 7, mx + 30 + 70 + (i % 3) * 14,
                             item_y + 12], radius=3, fill=hex2rgb(label_color))

    # painel inferior com applets
    ph = 30
    d.rectangle([0, height - ph, width, height], fill=hex2rgb(PLUM_DARK))
    d.rectangle([0, height - ph, width, height - ph + 1], fill=hex2rgb(BORDER))
    # botao de menu (destaque)
    d.rounded_rectangle([8, height - ph + 5, 34, height - 5], radius=6,
                        fill=hex2rgb(ROSE_DEEP))
    d.rounded_rectangle([14, height - ph + 12, 28, height - ph + 14], radius=1, fill=hex2rgb(CREAM))
    d.rounded_rectangle([14, height - ph + 17, 28, height - ph + 19], radius=1, fill=hex2rgb(CREAM))
    # lista de janelas
    for i in range(2):
        d.rounded_rectangle([44 + i * 62, height - ph + 6, 100 + i * 62, height - 6],
                            radius=6, fill=hex2rgb(PLUM if i == 0 else PLUM_DARK))
    # relogio e trays a direita
    d.rounded_rectangle([width - 74, height - ph + 11, width - 14, height - 11],
                        radius=5, fill=hex2rgb(PLUM))
    for i in range(3):
        cx2 = width - 96 - i * 20
        d.ellipse([cx2 - 6, height - ph + 9, cx2 + 6, height - ph + 21],
                  fill=hex2rgb(MUTED))

    img.save(path)


def main() -> int:
    theme = Path(sys.argv[1])
    cinnamon = theme / "cinnamon"
    metacity = theme / "metacity-1"
    cinnamon.mkdir(parents=True, exist_ok=True)
    metacity.mkdir(parents=True, exist_ok=True)

    svgs = build_svgs()
    for name, text in svgs.items():
        target = metacity if name in {
            "button-bg.svg", "close-icon.svg", "min-icon.svg", "max-icon.svg",
            "restore-icon.svg", "menu-icon.svg", "shade-icon.svg",
            "unshade-icon.svg", "stick-icon.svg", "unstick-icon.svg",
        } else cinnamon
        (target / name).write_text(text, encoding="utf-8")

    make_corner_ripple(cinnamon / "corner-ripple.png")
    make_thumbnail(theme / "thumbnail.png")

    owned = len(svgs)
    print(f"{owned} svg + corner-ripple.png + thumbnail.png gerados em {theme}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
