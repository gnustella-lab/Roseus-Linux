#!/usr/bin/env python3
"""Gera a identidade visual da Roseus Linux."""

from __future__ import annotations

import math
import random
import subprocess
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BACKGROUNDS = ROOT / "overlay/includes.chroot/usr/share/backgrounds/roseus"
PIXMAPS = ROOT / "overlay/includes.chroot/usr/share/pixmaps"
ICONS = ROOT / "overlay/includes.chroot/usr/share/icons/hicolor/256x256/apps"
# Splash de boot: o live-build copia config/bootloaders/* para a ISO e, se o
# destino nao traz splash.png, o estagio binary_bootloader_splash desenha o do
# Debian por cima.
GRUB_PC = ROOT / "overlay/bootloaders/grub-pc"
SYSLINUX_COMMON = ROOT / "overlay/bootloaders/syslinux_common"
GRUB_INSTALLED = ROOT / "overlay/includes.chroot/boot/grub"
PLYMOUTH = ROOT / "overlay/includes.chroot/usr/share/plymouth/themes/roseus"

PLUM_DARK = (26, 15, 22)
PLUM = (58, 29, 45)
ROSE_DEEP = (142, 47, 90)
ROSE = (233, 120, 160)
ROSE_LIGHT = (255, 196, 214)
CREAM = (247, 240, 242)
MUTED = (196, 160, 178)

FONT_BOLD = "/usr/share/fonts/opentype/inter/Inter-Bold.otf"
FONT_REGULAR = "/usr/share/fonts/opentype/inter/Inter-Regular.otf"


def font(path: str, size: int) -> ImageFont.FreeTypeFont:
    try:
        return ImageFont.truetype(path, size)
    except OSError:
        return ImageFont.load_default(size=size)


def mix(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))  # type: ignore[return-value]


def gradient(size: tuple[int, int], top: tuple[int, int, int], bottom: tuple[int, int, int]) -> Image.Image:
    width, height = size
    img = Image.new("RGB", size)
    draw = ImageDraw.Draw(img)
    for y in range(height):
        t = (y / max(height - 1, 1)) ** 0.9
        draw.line([(0, y), (width, y)], fill=mix(top, bottom, t))
    return img


def glow(img: Image.Image, center: tuple[int, int], radius: int, color: tuple[int, int, int], strength: int) -> None:
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).ellipse(
        [center[0] - radius, center[1] - radius, center[0] + radius, center[1] + radius],
        fill=strength,
    )
    mask = mask.filter(ImageFilter.GaussianBlur(radius / 2.2))
    img.paste(Image.new("RGB", img.size, color), (0, 0), mask)


def draw_rose(draw: ImageDraw.ImageDraw, cx: float, cy: float, radius: float, petals: int = 5, rings: int = 9) -> None:
    steps = 720
    for i in range(rings):
        scale = 1.0 - i * 0.09
        phase = i * 0.22
        color = mix(ROSE_DEEP, ROSE_LIGHT, i / max(rings - 1, 1))
        width = max(1, round(5 * (1 - i / (rings + 2))))
        points = []
        for s in range(steps + 1):
            theta = 2 * math.pi * s / steps
            r = radius * scale * math.cos(petals * theta + phase)
            points.append((cx + r * math.cos(theta), cy + r * math.sin(theta)))
        draw.line(points, fill=color + (255,), width=width, joint="curve")
    dot = max(2, round(radius * 0.06))
    draw.ellipse([cx - dot, cy - dot, cx + dot, cy + dot], fill=ROSE_LIGHT + (255,))


def draw_rose_filled(draw: ImageDraw.ImageDraw, cx: float, cy: float, radius: float, petals: int = 5, layers: int = 4) -> None:
    steps = 720
    for i in range(layers):
        scale = 1.0 - i * 0.22
        color = mix(ROSE_DEEP, ROSE_LIGHT, i / max(layers - 1, 1))
        points = []
        for s in range(steps + 1):
            theta = 2 * math.pi * s / steps
            r = radius * scale * abs(math.cos(petals * theta / 2))
            points.append((cx + r * math.cos(theta), cy + r * math.sin(theta)))
        draw.polygon(points, fill=color + (255,))
    dot = max(2, round(radius * 0.07))
    draw.ellipse([cx - dot, cy - dot, cx + dot, cy + dot], fill=ROSE_LIGHT + (255,))


def spaced_text(
    draw: ImageDraw.ImageDraw,
    xy: tuple[float, float],
    text: str,
    fnt: ImageFont.FreeTypeFont,
    fill: tuple[int, int, int, int],
    spacing: float = 0,
) -> None:
    x, y = xy
    for char in text:
        draw.text((x, y), char, font=fnt, fill=fill)
        x += draw.textlength(char, font=fnt) + spacing


# Wallpaper --roseus: o fundo do desktop de specs/shell.md §2.
# Cada constante abaixo e uma camada de assets/css/shell.css, na ordem do CSS;
# posicoes e tamanhos ficam em fracao do tamanho, como os % do CSS.
WALL_LINEAR = (  # linear-gradient(130deg, ...)
    (0.00, (0xFF, 0x3A, 0x3A)),
    (0.28, (0xE4, 0x14, 0x58)),
    (0.66, (0x4A, 0x0B, 0x9C)),
    (1.00, (0xFF, 0x2F, 0x45)),
)
WALL_RADIALS = (  # radial-gradient(rx ry at cx cy, cor, transparente no stop)
    ((0.00, 0.44), (0.52, 0.92), (0xFF, 0x30, 0x40), 0.62),
    ((1.00, 0.02), (0.50, 0.86), (0x0A, 0x86, 0xFF), 0.60),
    ((0.31, 1.03), (0.54, 0.62), (0x72, 0x08, 0xC9), 0.66),
    ((1.02, 0.98), (0.48, 0.78), (0xFF, 0x3B, 0x2F), 0.60),
)
# .wall::before: radial-gradient(115% 95% at 50% 42%, transparent 48%, rgba(0,0,0,.26))
WALL_VIGNETTE = ((0.50, 0.42), (1.15, 0.95), 0.48, 0.26)
# .wall::after: ruido fractal de 180px repetido, opacity .11, mix-blend-mode overlay
WALL_NOISE_TILE = 180
WALL_NOISE_SIGMA = 14
WALL_NOISE_OPACITY = 0.11


def _wall_lut(steps: int = 1024) -> list[tuple[float, float, float]]:
    """Rampa do gradiente linear amostrada uma vez por geracao."""
    lut = []
    for i in range(steps + 1):
        t = i / steps
        if t <= WALL_LINEAR[0][0]:
            lut.append(tuple(float(c) for c in WALL_LINEAR[0][1]))
            continue
        for (p0, c0), (p1, c1) in zip(WALL_LINEAR, WALL_LINEAR[1:]):
            if t <= p1:
                k = (t - p0) / (p1 - p0)
                lut.append(tuple(c0[j] + (c1[j] - c0[j]) * k for j in range(3)))
                break
        else:
            lut.append(tuple(float(c) for c in WALL_LINEAR[-1][1]))
    return lut


def _wall_field(size: tuple[int, int], step: int = 4) -> Image.Image:
    """Linear + radiais calculados em 1/step e ampliados com bicubic.

    Sao gradientes suaves, entao 1/4 da resolucao elimina 15/16 do custo por
    pixel sem diferenca visivel em 8 bits.
    """
    width, height = size
    sw, sh = max(32, width // step), max(18, height // step)
    lut = _wall_lut()
    last = len(lut) - 1
    angle = math.radians(130)
    dx, dy = math.sin(angle), -math.cos(angle)
    length = abs(width * dx) + abs(height * dy)
    layers = [
        (cx * width, cy * height, rx * width, ry * height, color, stop)
        for (cx, cy), (rx, ry), color, stop in WALL_RADIALS
    ]
    rows = bytearray()
    for y in range(sh):
        py = (y + 0.5) / sh * height
        for x in range(sw):
            px = (x + 0.5) / sw * width
            t = 0.5 + ((px - width / 2) * dx + (py - height / 2) * dy) / length
            r, g, b = lut[min(last, max(0, round(t * last)))]
            # de baixo para cima: a primeira radial do CSS e a que fica por cima
            for cx, cy, rx, ry, color, stop in reversed(layers):
                d = math.sqrt(((px - cx) / rx) ** 2 + ((py - cy) / ry) ** 2)
                if d < stop:
                    a = 1.0 - d / stop
                    r += (color[0] - r) * a
                    g += (color[1] - g) * a
                    b += (color[2] - b) * a
            rows += bytes((round(r), round(g), round(b)))
    return Image.frombytes("RGB", (sw, sh), bytes(rows))


def _wall_vignette(size: tuple[int, int], step: int = 4) -> Image.Image:
    width, height = size
    sw, sh = max(32, width // step), max(18, height // step)
    (cu, cv), (ru, rv), inner, strength = WALL_VIGNETTE
    cx, cy, rx, ry = cu * width, cv * height, ru * width, rv * height
    span = max(1e-6, 1.0 - inner)
    rows = bytearray()
    for y in range(sh):
        py = (y + 0.5) / sh * height
        for x in range(sw):
            px = (x + 0.5) / sw * width
            d = math.sqrt(((px - cx) / rx) ** 2 + ((py - cy) / ry) ** 2)
            a = 0.0 if d <= inner else min(strength, (d - inner) / span * strength)
            rows.append(round(a * 255))
    return Image.frombytes("L", (sw, sh), bytes(rows))


def _wall_noise(size: tuple[int, int], seed: int = 0x5EED) -> Image.Image:
    """Grao deterministico no tile de 180px que o CSS repete."""
    tile = WALL_NOISE_TILE
    rng = random.Random(seed)
    values = bytes(
        min(255, max(0, round(128 + rng.gauss(0, WALL_NOISE_SIGMA)))) for _ in range(tile * tile)
    )
    grain = Image.frombytes("L", (tile, tile), values)
    noise = Image.new("L", size)
    for y in range(0, size[1], tile):
        for x in range(0, size[0], tile):
            noise.paste(grain, (x, y))
    return noise


def make_wallpaper(size: tuple[int, int] = (1920, 1080)) -> Image.Image:
    img = _wall_field(size).resize(size, Image.BICUBIC)

    mask = _wall_vignette(size).resize(size, Image.BICUBIC)
    img.paste(Image.new("RGB", size, (0, 0, 0)), (0, 0), mask)

    grain = _wall_noise(size).convert("RGB")
    return Image.blend(img, ImageChops.overlay(img, grain), WALL_NOISE_OPACITY)


def make_welcome(size: tuple[int, int] = (800, 450)) -> Image.Image:
    width, height = size
    img = gradient(size, (14, 14, 16), (32, 32, 38))
    draw = ImageDraw.Draw(img)
    mark = make_mark(round(height * 0.44))
    img.paste(mark, (round(width * 0.72), (height - mark.height) // 2), mark)
    margin = round(width * 0.07)
    y = round(height * 0.31)
    title = font(FONT_BOLD, round(height * 0.16))
    draw.text((margin, y), 'r', font=title, fill='#e978a0')
    offset = draw.textlength('roseus', font=title) - draw.textlength('oseus', font=title)
    draw.text((margin + offset, y), 'oseus', font=title, fill='#fbf8f2')
    draw.text((margin, height * 0.54), 'Seu computador, tranquilo de novo.',
              font=font(FONT_REGULAR, round(height * 0.045)), fill='#f7f3ed')
    draw.text((margin, height * 0.64), 'Debian trixie · Cinnamon',
              font=font(FONT_REGULAR, round(height * 0.032)), fill='#f4a9c6')
    return img


def make_mark(size: int) -> Image.Image:
    png = subprocess.check_output([
        'rsvg-convert', '--width', str(size), str(ROOT / 'roseus-mark.svg'),
    ])
    return Image.open(BytesIO(png)).convert('RGBA')


def make_plymouth(mark: Image.Image) -> None:
    """Marca, trilho e barra da tela de abertura (ver roseus.script)."""
    PLYMOUTH.mkdir(parents=True, exist_ok=True)
    mark.resize((144, 144), Image.LANCZOS).save(PLYMOUTH / "logo.png", optimize=True)
    for name, color in (("track", (48, 50, 56, 255)), ("bar", ROSE + (255,))):
        big = Image.new("RGBA", (220 * 4, 4 * 4), (0, 0, 0, 0))
        ImageDraw.Draw(big).rounded_rectangle([0, 0, 220 * 4 - 1, 15], 8, fill=color)
        big.resize((220, 4), Image.LANCZOS).save(PLYMOUTH / f"{name}.png", optimize=True)


def main() -> None:
    for directory in (BACKGROUNDS, PIXMAPS, ICONS, GRUB_PC, SYSLINUX_COMMON, GRUB_INSTALLED):
        directory.mkdir(parents=True, exist_ok=True)

    wallpaper = make_wallpaper()
    wallpaper.save(BACKGROUNDS / "roseus-wallpaper.png", optimize=True)

    # Arte de boot nas resolucoes que o GRUB e o syslinux esperam,
    # e uma copia em /boot/grub para o GRUB do sistema instalado.
    make_wallpaper((800, 600)).save(GRUB_PC / "splash.png", optimize=True)
    make_wallpaper((640, 480)).save(SYSLINUX_COMMON / "splash.png", optimize=True)
    wallpaper.save(GRUB_INSTALLED / "roseus-wallpaper.png", optimize=True)

    logo = make_mark(256)
    logo.save(PIXMAPS / "roseus-logo.png", optimize=True)
    logo.save(ICONS / "roseus.png", optimize=True)
    make_plymouth(logo)

    print(f"assets gerados em {ROOT / 'overlay/includes.chroot/usr/share'}")


if __name__ == "__main__":
    main()
