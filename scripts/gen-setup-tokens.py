#!/usr/bin/env python3
"""Gera/valida o bloco de tokens do tema GTK do instalador Roseus.

Fontes locais (sem rede):
  resources/setup/design/tokens.json   snapshot do Roseus Design Pack
  resources/setup/design/tokens.css    espelho CSS do mesmo snapshot
  resources/setup/crates/setup-ui-kit/src/theme.rs

Uso:
  python3 scripts/gen-setup-tokens.py          # regenera o bloco em theme.rs
  python3 scripts/gen-setup-tokens.py --check  # valida snapshot e theme.rs

O bloco gerado fica entre os marcadores:
  // >>> gen-setup-tokens:begin >>>
  // <<< gen-setup-tokens:end <<<
Nada de hex/rgb() solto fora desse bloco em theme.rs.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOKENS_JSON = ROOT / "resources/setup/design/tokens.json"
TOKENS_CSS = ROOT / "resources/setup/design/tokens.css"
THEME_RS = ROOT / "resources/setup/crates/setup-ui-kit/src/theme.rs"
LICENSE_DIR = ROOT / "resources/setup/design/licenses"

BEGIN_MARK = "// >>> gen-setup-tokens:begin >>>"
END_MARK = "// <<< gen-setup-tokens:end <<<"

REQUIRED_DEFINES = [
    "ROSE", "ROSE_STRONG", "ROSE_SOFT", "INK", "PAPER", "CREAM",
    "BG_WINDOW", "BG_CHROME", "BG_CONTENT", "BG_SIDEBAR", "BG_CARD",
    "BG_FIELD", "BG_ELEVATED", "BG_HOVER", "BG_SELECTED",
    "TEXT", "TEXT_2", "TEXT_3", "TEXT_4",
    "GREEN", "AMBER", "CORAL", "RED",
]

REQUIRED_CLASSES = [
    "setup-title", "setup-subtitle", "setup-section", "setup-card",
    "setup-muted", "setup-danger-text", "setup-success-text",
    "setup-warning-text", "setup-mono", "setup-step-rail",
    "setup-step-active", "setup-step-done", "setup-progress", "setup-log",
    "setup-hero", "setup-primary", "setup-secondary", "setup-destructive",
    "setup-field-error",
]

# Nomes das @define-color -> caminho no tokens.json.
BRAND_MAP = {
    "ROSE": ("color", "brand", "roseus-rose"),
    "ROSE_STRONG": ("color", "brand", "roseus-rose-strong"),
    "ROSE_SOFT": ("color", "brand", "roseus-rose-soft"),
    "INK": ("color", "brand", "roseus-ink"),
    "PAPER": ("color", "brand", "roseus-paper"),
    "CREAM": ("color", "brand", "roseus-cream"),
}

ACCENT_MAP = {
    "BLUE": ("color", "accent", "blue"),
    "BLUE_SOFT": ("color", "accent", "blue-soft"),
    "VIOLET": ("color", "accent", "violet"),
    "VIOLET_SOFT": ("color", "accent", "violet-soft"),
    "TEAL": ("color", "accent", "teal"),
    "GREEN": ("color", "accent", "green"),
    "AMBER": ("color", "accent", "amber"),
    "CORAL": ("color", "accent", "coral"),
    "PINK": ("color", "accent", "pink"),
    "RED": ("color", "accent", "red"),
    "MINT": ("color", "accent", "mint"),
    "ERROR_FG": ("color", "accent", "error-fg"),
    "WARNING_FG": ("color", "accent", "warning-fg"),
    "SUCCESS_FG": ("color", "accent", "success-fg"),
}

SEMANTIC_MAP = [
    ("BG_WINDOW", "bg-window"),
    ("BG_CHROME", "bg-chrome"),
    ("BG_CONTENT", "bg-content"),
    ("BG_SIDEBAR", "bg-sidebar"),
    ("BG_CARD", "bg-card"),
    ("BG_FIELD", "bg-field"),
    ("BG_ELEVATED", "bg-elevated"),
    ("BG_HOVER", "bg-hover"),
    ("BG_SELECTED", "bg-selected"),
    ("BG_INVERSE", "bg-inverse"),
    ("TEXT", "text"),
    ("TEXT_2", "text-2"),
    ("TEXT_3", "text-3"),
    ("TEXT_4", "text-4"),
    ("TEXT_INVERSE", "text-inverse"),
    ("SEPARATOR", "separator"),
    ("BORDER", "border"),
    ("BORDER_STRONG", "border-strong"),
    ("HIGHLIGHT", "highlight"),
    ("OVERLAY", "overlay"),
    ("GLASS", "glass"),
    ("GLASS_STRONG", "glass-strong"),
    ("FLOAT_BG", "float-bg"),
    ("TOOLTIP_BG", "tooltip-bg"),
    ("TOOLTIP_TEXT", "tooltip-text"),
    ("ICON_MUTED", "icon-muted"),
]

HEX_RE = re.compile(r"^#[0-9a-fA-F]{6}$")
RGBA_RE = re.compile(r"^rgba\(\s*\d+\s*,\s*\d+\s*,\s*\d+\s*,\s*(?:0|1|0?\.\d+)\s*\)$")
HEX_LOOSE_RE = re.compile(r"(?<![0-9A-Za-z_])#[0-9a-fA-F]{3,8}(?![0-9A-Za-z_])")
RAW_RGB_RE = re.compile(r"\brgba?\s*\(")


class CheckError(Exception):
    pass


def fail(msg: str) -> None:
    raise CheckError(msg)


def load_json() -> dict:
    try:
        data = json.loads(TOKENS_JSON.read_text(encoding="utf-8"))
    except FileNotFoundError:
        fail(f"snapshot ausente: {TOKENS_JSON.relative_to(ROOT)}")
    except json.JSONDecodeError as exc:
        fail(f"tokens.json inválido: {exc}")
    if not isinstance(data, dict):
        fail("tokens.json: raiz deve ser um objeto")
    return data


def get_path(data: dict, path: tuple[str, ...]) -> str:
    cur = data
    for key in path:
        if not isinstance(cur, dict) or key not in cur:
            fail(f"tokens.json: token ausente {'.'.join(path)}")
        cur = cur[key]
    if isinstance(cur, dict) and "$value" in cur:
        return str(cur["$value"])
    if not isinstance(cur, str):
        fail(f"tokens.json: token {'.'.join(path)} sem $value textual")
    return cur


def validate_color(value: str, label: str) -> None:
    if not (HEX_RE.match(value) or RGBA_RE.match(value)):
        fail(f"tokens.json: cor inválida em {label}: {value!r}")


def parse_css_block(text: str, selector: str) -> dict[str, str]:
    m = re.search(re.escape(selector) + r"\s*\{(?P<body>[^}]*)\}", text, re.S)
    if not m:
        fail(f"tokens.css: bloco {selector} ausente")
    body = re.sub(r"/\*.*?\*/", "", m.group("body"), flags=re.S)
    out: dict[str, str] = {}
    for decl in body.split(";"):
        decl = decl.strip()
        if not decl or ":" not in decl:
            continue
        name, value = decl.split(":", 1)
        name = name.strip()
        if name.startswith("--"):
            out[name[2:]] = " ".join(value.strip().split())
    return out


def validate_snapshot(data: dict) -> None:
    for key in ("$description", "color", "typography", "space", "radius", "motion"):
        if key not in data:
            fail(f"tokens.json: seção obrigatória ausente: {key}")
    if "Roseus Design Pack" not in str(data.get("$description", "")):
        fail("tokens.json: descrição não corresponde ao Roseus Design Pack")

    for label, path in list(BRAND_MAP.items()) + list(ACCENT_MAP.items()):
        validate_color(get_path(data, path), label)
    for theme in ("light", "dark"):
        for gtk_name, key in SEMANTIC_MAP:
            value = get_path(data, ("color", theme, key))
            validate_color(value, f"{theme}.{key}")

    # Confere que tokens.css é espelho fiel do snapshot JSON.
    try:
        css = TOKENS_CSS.read_text(encoding="utf-8")
    except FileNotFoundError:
        fail("snapshot ausente: resources/setup/design/tokens.css")
    root = parse_css_block(css, ":root")
    for gtk_name, path in list(BRAND_MAP.items()) + list(ACCENT_MAP.items()):
        css_name = path[-1]
        if css_name not in root:
            fail(f"tokens.css: --{css_name} ausente em :root")
        if root[css_name] != get_path(data, path):
            fail(f"tokens.css: --{css_name}={root[css_name]!r} diverge do tokens.json")
    for theme in ("light", "dark"):
        block = parse_css_block(css, f".theme-{theme}")
        for gtk_name, key in SEMANTIC_MAP:
            if key not in block:
                fail(f"tokens.css: --{key} ausente em .theme-{theme}")
            expected = get_path(data, ("color", theme, key))
            if block[key] != expected:
                fail(f"tokens.css: --{key} em .theme-{theme} diverge do tokens.json")

    for lic in ("LICENSE-Inter.txt", "LICENSE-JetBrainsMono.txt", "LICENSE-Lucide.txt"):
        p = LICENSE_DIR / lic
        if not p.is_file() or p.stat().st_size < 40:
            fail(f"licença ausente ou vazia: {p.relative_to(ROOT)}")


def theme_colors(data: dict, theme: str) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for name, path in BRAND_MAP.items():
        out.append((name, get_path(data, path)))
    for name, path in ACCENT_MAP.items():
        out.append((name, get_path(data, path)))
    for name, key in SEMANTIC_MAP:
        out.append((name, get_path(data, ("color", theme, key))))
    return out


def render_css_tokens(data: dict, theme: str) -> str:
    lines = [
        f"/* tokens do Roseus Design Pack — tema {theme} */",
    ]
    for name, value in theme_colors(data, theme):
        lines.append(f"@define-color {name} {value};")
    accent_color = "@ROSE_SOFT" if theme == "dark" else "@ROSE_STRONG"
    lines.extend([
        "",
        "/* Acessibilidade: aliases de contraste AA derivados dos tokens do pack. */",
    ])
    if theme == "light":
        lines.extend([
            "@define-color ERROR_FG #a12833;",
            "@define-color WARNING_FG #7a4a00;",
            "@define-color SUCCESS_FG #1b6a35;",
            "@define-color FOCUS_RING #a83e63;",
            "@define-color ROSE_TEXT #a83e63;",
            "@define-color PROGRESS_FILL #a83e63;",
        ])
    else:
        lines.extend([
            "@define-color FOCUS_RING #f2a0ba;",
            "@define-color ROSE_TEXT #f2a0ba;",
            "@define-color PROGRESS_FILL #e978a0;",
        ])
    lines.extend([
        "",
        "@define-color ACCENT @ROSE;",
        "@define-color ACCENT_SOFT @ROSE_SOFT;",
    ])
    lines.extend([
        "",
        "/* mapeamento dos named colors do libadwaita */",
        "@define-color window_bg_color @BG_WINDOW;",
        "@define-color window_fg_color @TEXT;",
        "@define-color view_bg_color @BG_CONTENT;",
        "@define-color view_fg_color @TEXT;",
        "@define-color headerbar_bg_color @BG_CHROME;",
        "@define-color headerbar_fg_color @TEXT;",
        "@define-color headerbar_border_color @BORDER;",
        "@define-color headerbar_backdrop_color @BG_WINDOW;",
        "@define-color headerbar_shade_color @OVERLAY;",
        "@define-color sidebar_bg_color @BG_SIDEBAR;",
        "@define-color sidebar_fg_color @TEXT;",
        "@define-color sidebar_backdrop_color @BG_WINDOW;",
        "@define-color sidebar_shade_color @OVERLAY;",
        "@define-color secondary_sidebar_bg_color @BG_WINDOW;",
        "@define-color secondary_sidebar_fg_color @TEXT;",
        "@define-color card_bg_color @BG_CARD;",
        "@define-color card_fg_color @TEXT;",
        "@define-color card_shade_color @OVERLAY;",
        "@define-color dialog_bg_color @BG_CONTENT;",
        "@define-color dialog_fg_color @TEXT;",
        "@define-color popover_bg_color @BG_ELEVATED;",
        "@define-color popover_fg_color @TEXT;",
        "@define-color accent_bg_color @ROSE;",
        "@define-color accent_fg_color @INK;",
        f"@define-color accent_color {accent_color};",
        "@define-color destructive_bg_color @RED;",
        "@define-color destructive_fg_color @INK;",
        "@define-color destructive_color @CORAL;",
        "@define-color success_bg_color @GREEN;",
        "@define-color success_fg_color @INK;",
        "@define-color success_color @GREEN;",
        "@define-color warning_bg_color @AMBER;",
        "@define-color warning_fg_color @INK;",
        "@define-color warning_color @AMBER;",
        "@define-color error_bg_color @RED;",
        "@define-color error_fg_color @INK;",
        "@define-color error_color @CORAL;",
        "@define-color borders @BORDER;",
        "@define-color shade_color @OVERLAY;",
        "@define-color scrollbar_outline_color @OVERLAY;",
        "",
    ])
    return "\n".join(lines)


def rust_str(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def dimension_px(data: dict, group: str, key: str) -> int:
    raw = get_path(data, (group, key))
    if not raw.endswith("px"):
        fail(f"tokens.json: dimensão inválida em {group}.{key}: {raw!r}")
    return int(raw[:-2])


def font_family(data: dict, key: str) -> str:
    node = data.get("typography", {}).get("font-family", {}).get(key)
    if not isinstance(node, dict) or not isinstance(node.get("$value"), list) or not node["$value"]:
        fail(f"tokens.json: família de fonte inválida em typography.font-family.{key}")
    return str(node["$value"][0])


def render_tokens_module(data: dict) -> list[str]:
    lines = [
        "/// Tokens do Roseus Design Pack espelhados em Rust.",
        "///",
        "/// Cores em hex/rgba prontas para uso em widgets não-CSS; o CSS usa",
        "/// as @define-color geradas logo abaixo.",
        "pub mod tokens {",
        f"    pub const FONT_UI: &str = {rust_str(font_family(data, 'ui'))};",
        f"    pub const FONT_MONO: &str = {rust_str(font_family(data, 'mono'))};",
        "",
    ]

    def emit_colors(title: str, entries: list[tuple[str, str]], prefix: str = "") -> None:
        lines.append(f"    // {title}")
        for name, value in entries:
            lines.append(f"    pub const {prefix}{name}: &str = {rust_str(value)};")
        lines.append("")

    brand = [(n, get_path(data, p)) for n, p in BRAND_MAP.items()]
    accent = [(n, get_path(data, p)) for n, p in ACCENT_MAP.items()]
    emit_colors("marca", brand)
    emit_colors("acentos", accent)
    dark = [(n, get_path(data, ("color", "dark", k))) for n, k in SEMANTIC_MAP]
    light = [(n, get_path(data, ("color", "light", k))) for n, k in SEMANTIC_MAP]
    emit_colors("semânticos escuros", dark, "DARK_")
    emit_colors("semânticos claros", light, "LIGHT_")

    lines.append("    // raios (px)")
    for key in ("xs", "sm", "md", "lg", "xl", "2xl", "window", "dock", "pill"):
        px = dimension_px(data, "radius", key)
        const = "RADIUS_" + key.upper()
        lines.append(f"    pub const {const}: u32 = {px};")
    lines.append("")
    lines.append("    // espaçamento (px)")
    for key in ("2", "4", "6", "8", "10", "12", "14", "16", "20", "24", "28", "32", "40", "48"):
        px = dimension_px(data, "space", key)
        lines.append(f"    pub const SPACE_{key}: u32 = {px};")
    lines.append("")
    lines.append("    // movimento")
    for key, const in (("duration-fast", "MOTION_FAST_MS"), ("duration-base", "MOTION_BASE_MS"), ("duration-slow", "MOTION_SLOW_MS")):
        raw = get_path(data, ("motion", key))
        if not raw.endswith("ms"):
            fail(f"tokens.json: duração inválida em motion.{key}: {raw!r}")
        lines.append(f"    pub const {const}: u32 = {int(raw[:-2])};")
    lines.append("}")
    return lines


def render_block(data: dict) -> str:
    lines: list[str] = []
    lines.append("// Gerado por scripts/gen-setup-tokens.py a partir de")
    lines.append("// resources/setup/design/tokens.json — não edite à mão.")
    lines.append("")
    lines.extend(render_tokens_module(data))
    lines.append("")
    lines.append("/// @define-color e named colors do libadwaita para o tema escuro.")
    lines.append('pub const DARK_TOKENS_CSS: &str = r#"')
    lines.append(render_css_tokens(data, "dark").rstrip("\n"))
    lines.append('"#;')
    lines.append("")
    lines.append("/// @define-color e named colors do libadwaita para o tema claro.")
    lines.append('pub const LIGHT_TOKENS_CSS: &str = r#"')
    lines.append(render_css_tokens(data, "light").rstrip("\n"))
    lines.append('"#;')
    lines.append("")
    block = "\n".join(lines)

    for name in REQUIRED_DEFINES:
        for label in ("DARK_TOKENS_CSS", "LIGHT_TOKENS_CSS"):
            needle = f"@define-color {name} "
            if needle not in block:
                fail(f"bloco de tokens sem @define-color {name} em {label}")
    return block


def extract_block(theme_text: str) -> tuple[str, int, int]:
    begin = theme_text.find(BEGIN_MARK)
    end = theme_text.find(END_MARK)
    if begin == -1 or end == -1:
        fail("theme.rs: marcadores gen-setup-tokens ausentes")
    if theme_text.count(BEGIN_MARK) != 1 or theme_text.count(END_MARK) != 1:
        fail("theme.rs: marcadores gen-setup-tokens duplicados")
    if end <= begin:
        fail("theme.rs: ordem dos marcadores gen-setup-tokens inválida")
    content_start = begin + len(BEGIN_MARK)
    content_end = end
    return theme_text[content_start:content_end], content_start, content_end


def check_theme_static(theme_text: str, block: str) -> None:
    content, start, end = extract_block(theme_text)
    if content.strip() != block.strip():
        fail("theme.rs: bloco de tokens desatualizado; rode python3 scripts/gen-setup-tokens.py")

    outside = theme_text[:start] + theme_text[end + len(END_MARK):]
    # Remove comentários de linha para não acusar exemplos em documentação.
    outside_no_comments = re.sub(r"//[^\n]*", "", outside)
    matches = HEX_LOOSE_RE.findall(outside_no_comments)
    if matches:
        fail(f"theme.rs: hex solto fora do bloco de tokens: {matches[:5]}")
    if RAW_RGB_RE.search(outside_no_comments):
        fail("theme.rs: rgb()/rgba() literal fora do bloco de tokens")

    for cls in REQUIRED_CLASSES:
        if not re.search(r"\." + re.escape(cls) + r"(?![A-Za-z0-9_-])", outside_no_comments):
            fail(f"theme.rs: classe CSS obrigatória ausente: .{cls}")

    for expected in ("pub fn install()", "CssProvider", "@define-color"):
        if expected not in theme_text:
            fail(f"theme.rs: conteúdo obrigatório ausente: {expected}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="valida snapshot e theme.rs sem alterar arquivos")
    args = parser.parse_args()

    try:
        data = load_json()
        validate_snapshot(data)
        block = render_block(data)
        try:
            theme_text = THEME_RS.read_text(encoding="utf-8")
        except FileNotFoundError:
            fail(f"theme.rs ausente: {THEME_RS.relative_to(ROOT)}")

        if args.check:
            check_theme_static(theme_text, block)
            print("gen-setup-tokens: snapshot válido, theme.rs sincronizado, sem hex solto fora dos tokens")
            return 0

        _, start, end = extract_block(theme_text)
        updated = theme_text[:start] + "\n" + block + "\n" + theme_text[end:]
        if updated != theme_text:
            THEME_RS.write_text(updated, encoding="utf-8")
            print(f"gen-setup-tokens: bloco atualizado em {THEME_RS.relative_to(ROOT)}")
        else:
            print("gen-setup-tokens: bloco já estava atualizado")
        check_theme_static(updated, block)
        return 0
    except CheckError as exc:
        print(f"gen-setup-tokens: ERRO: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
