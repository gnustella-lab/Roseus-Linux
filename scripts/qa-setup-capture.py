#!/usr/bin/env python3
"""Captura evidencia de QA do instalador roseus-setup.

Uso tipico (dentro da sessao live/QEMU ou de uma sessao de desenvolvimento):

    scripts/qa-setup-capture.py --name 01-boas-vindas --out docs/evidencias/setup

Gera:
  <out>/<name>.png  screenshot da tela atual (gnome-screenshot, grim, scrot ou import)
  <out>/<name>.log  metadados da sessao (data, resolucao, tema, idioma, versao,
                    ferramenta usada, arquivos de log anexados)

Com --no-screenshot captura apenas o log (util em loop device/headless).
Com --log-file PATH anexa o conteudo de um log (ex.: /var/log/roseus-setup.log)
ao arquivo .log, sem nunca gravar senhas.

Nao usa bibliotecas externas; apenas stdlib + ferramentas do sistema.
"""
from __future__ import annotations

import argparse
import datetime as dt
import os
import platform
import re
import shutil
import socket
import subprocess
import sys
from pathlib import Path

SECRET_RE = re.compile(r"(?i)(password|passwd|senha|secret|token)\s*[:=]\s*\S+")


def run(cmd: list[str], timeout: int = 10) -> str:
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return ""
    out = (proc.stdout or "").strip()
    if proc.returncode != 0 and not out:
        out = (proc.stderr or "").strip()
    return out


def redact(text: str) -> str:
    return SECRET_RE.sub(lambda m: m.group(1) + "=<redigido>", text)


def repo_version() -> str:
    for candidate in (Path("VERSION"), Path(__file__).resolve().parent.parent / "VERSION"):
        try:
            value = candidate.read_text(encoding="utf-8").strip()
            if value:
                return value
        except OSError:
            continue
    return ""


def screen_resolution() -> str:
    for cmd in (
        ["xrandr", "--current"],
        ["wlr-randr"],
        ["swaymsg", "-t", "get_outputs"],
    ):
        if not shutil.which(cmd[0]):
            continue
        out = run(cmd)
        if cmd[0] == "xrandr":
            match = re.search(r"current\s+(\d+\s*x\s*\d+)", out)
            if match:
                return match.group(1).replace(" ", "")
        elif cmd[0] == "wlr-randr":
            match = re.search(r"(\d+x\d+)", out)
            if match:
                return match.group(1)
        elif cmd[0] == "swaymsg":
            match = re.search(r'"width":\s*(\d+).*?"height":\s*(\d+)', out, re.S)
            if match:
                return f"{match.group(1)}x{match.group(2)}"
    return os.environ.get("QA_RESOLUTION", "desconhecida")


def gsettings_get(schema: str, key: str) -> str:
    if not shutil.which("gsettings"):
        return ""
    return run(["gsettings", "get", schema, key])


def capture_screenshot(path: Path) -> tuple[bool, str]:
    attempts = [
        ("gnome-screenshot", ["gnome-screenshot", "-f", str(path)]),
        ("grim", ["grim", str(path)]),
        ("scrot", ["scrot", str(path)]),
        ("import", ["import", "-window", "root", str(path)]),
        ("xfce4-screenshooter", ["xfce4-screenshooter", "-s", str(path)]),
    ]
    tried: list[str] = []
    for name, cmd in attempts:
        if not shutil.which(name):
            continue
        tried.append(name)
        try:
            proc = subprocess.run(
                cmd, capture_output=True, text=True, timeout=30, check=False
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            tried[-1] += f"({exc.__class__.__name__})"
            continue
        if proc.returncode == 0 and path.exists() and path.stat().st_size > 0:
            return True, name
        tried[-1] += f"(rc={proc.returncode})"
    if not tried:
        return False, "nenhuma ferramenta de captura no PATH (gnome-screenshot/grim/scrot/import)"
    return False, "falhou: " + ", ".join(tried)


def metadata_lines(name: str, note: str, shot_ok: bool, shot_tool: str) -> list[str]:
    now = dt.datetime.now(dt.timezone.utc).astimezone()
    lines = [
        f"captura={name}",
        f"data={now.isoformat(timespec='seconds')}",
        f"host={socket.gethostname()}",
        f"kernel={platform.release()}",
        f"distro_version={repo_version()}",
        f"locale={os.environ.get('LANG', '')}",
        f"desktop={os.environ.get('XDG_CURRENT_DESKTOP', '')}",
        f"session_type={os.environ.get('XDG_SESSION_TYPE', '')}",
        f"resolution={screen_resolution()}",
        f"gtk_theme={gsettings_get('org.gnome.desktop.interface', 'gtk-theme')}",
        f"color_scheme={gsettings_get('org.gnome.desktop.interface', 'color-scheme')}",
        f"screenshot_ok={'sim' if shot_ok else 'nao'}",
        f"screenshot_tool={shot_tool}",
    ]
    if note:
        lines.append(f"nota={redact(note)}")
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Captura screenshot + log de QA do instalador Roseus."
    )
    parser.add_argument("--name", required=True, help="rotulo do arquivo (ex.: 01-boas-vindas)")
    parser.add_argument(
        "--out",
        default="docs/evidencias/setup",
        help="diretorio de saida (padrao: docs/evidencias/setup)",
    )
    parser.add_argument("--note", default="", help="observacao curta para o log")
    parser.add_argument(
        "--log-file",
        action="append",
        default=[],
        help="anexa o conteudo deste arquivo ao .log (pode repetir)",
    )
    parser.add_argument(
        "--no-screenshot",
        action="store_true",
        help="nao tenta capturar a tela (apenas metadados/logs)",
    )
    args = parser.parse_args(argv)

    safe_name = re.sub(r"[^A-Za-z0-9._-]+", "-", args.name).strip("-")
    if not safe_name:
        print("erro: --name invalido", file=sys.stderr)
        return 2

    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    png_path = out_dir / f"{safe_name}.png"
    log_path = out_dir / f"{safe_name}.log"

    shot_ok = False
    shot_tool = "desligado (--no-screenshot)"
    if not args.no_screenshot:
        shot_ok, shot_tool = capture_screenshot(png_path)

    lines = metadata_lines(safe_name, args.note, shot_ok, shot_tool)
    for log_file in args.log_file:
        src = Path(log_file)
        lines.append("")
        lines.append(f"--- arquivo: {log_file} ---")
        try:
            content = src.read_text(encoding="utf-8", errors="replace")
            lines.append(redact(content))
        except OSError as exc:
            lines.append(f"(nao foi possivel ler: {exc})")

    log_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"ok    log: {log_path}")
    if shot_ok:
        print(f"ok    screenshot: {png_path} ({shot_tool})")
    elif not args.no_screenshot:
        print(f"FALHA screenshot: {shot_tool}", file=sys.stderr)
        return 1
    else:
        print("ok    screenshot desligado (--no-screenshot)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
