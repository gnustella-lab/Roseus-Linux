#!/usr/bin/env python3
"""Última camada de ícones da ISO: pack Roseus e glifos Fluent vendorizados."""
from pathlib import Path
from xml.etree import ElementTree as ET
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
PACK = Path(__file__).parent / 'src/pack'
FLUENT = ROOT / 'vendor/fluent-svg-icons'

# Nomes do Icon= e aliases usados pelas janelas (StartupWMClass e app-id).
APPS = {
    'welcome': 'org.roseus.Welcome roseus-welcome',
    'setup': 'roseus-setup install-roseus',
    'calculator': 'org.roseus.Calculator roseus-calculator gnome-calculator accessories-calculator',
    'monitor': 'org.roseus.Monitor roseus-monitor',
    'disk': 'org.roseus.Disk roseus-disk',
    'voltar': 'org.roseus.Voltar roseus-voltar',
    'mail': 'com.flectar.mail flectar-mail',
    'browser': 'helium helium-browser',
    'archive': 'org.gnome.FileRoller file-roller',
    'scanner': 'org.gnome.SimpleScan simple-scan',
    'printer': 'printer system-config-printer',
    'calendar': 'cs-date-time org.gnome.Evolution-alarm-notify',
    'pdf': 'org.gnome.Evince evince document-print-preview',
    'store-system': 'synaptic system-software-install',
    'shield': 'gufw security-medium',
    'audio': 'multimedia-volume-control org.pulseaudio.pavucontrol pavucontrol',
    'bluetooth': 'blueman blueman-manager',
    'network': 'preferences-system-network nm-connection-editor',
    'filer': 'nemo system-file-manager',
    'settings': 'cinnamon-settings preferences-desktop',
    'terminal': 'org.gnome.Terminal gnome-terminal utilities-terminal org.gnome.Terminal.Preferences',
    'photos': 'org.gnome.eog eog',
    'software': 'org.gnome.Software gnome-software',
    'write': 'libreoffice-writer',
    'video': 'vlc',
}

# Cor superior/inferior das peças de 96px. O glifo não depende da fonte do PC.
COLORS = {
    'rose': ('#fb90b6', '#b9326b'), 'blue': ('#60baff', '#1554d7'),
    'teal': ('#4ad6c2', '#047e81'), 'plum': ('#ab88ff', '#5a32bd'),
    'ink': ('#696f81', '#242631'), 'leaf': ('#6bd697', '#127351'),
    'ruby': ('#ff8991', '#c32754'), 'sky': ('#64d5f1', '#1769bc'),
}
# (cor, nome do glifo, nomes pedidos pelo Cinnamon e pelos aplicativos)
TILES = '''
blue usb_stick blueman-device
blue wifi_1 cs-network
plum headphones cs-sound
sky server virt-manager
plum server qemu
teal hard_drive org.gnome.DiskUtility gnome-disks
plum grid gparted
teal history timeshift timeshift-gtk
ink apps_list btop
leaf apps_list_detail htop
blue cloud gnome-online-accounts-gtk
plum code ConsoleIcon groovyConsole
leaf pen gvim vim
teal code nvim
ink code zutty
plum video mpv
plum server libreoffice-base
leaf grid libreoffice-calc
ruby pen libreoffice-draw
ruby desktop libreoffice-impress
ink number_symbol_square libreoffice-math
sky document libreoffice-startcenter libreoffice-main
blue question_circle org.gnome.Yelp yelp
ink lock_closed lightdm-settings
blue settings preferences-system systemsettings
plum settings kdesystemsettings
rose color cs-color
sky desktop cs-display
ink keyboard_mouse cinnamon-virtual-keyboard
plum apps_list cs-actions
blue apps cs-applets
teal image cs-backgrounds
rose camera org.gnome.Screenshot gnome-screenshot applets-screenshooter
sky star cs-default-applications
plum panel_left cs-desklets
ink desktop cs-desktop
rose sparkle cs-desktop-effects
blue puzzle_piece cs-extensions
plum text_font cs-fonts
teal wrench cs-general
rose hand_right cs-gestures
sky panel_right cs-overview
blue info cs-details
blue keyboard_mouse cs-keyboard preferences-desktop-keyboard
teal keyboard_mouse cs-mouse
plum weather_moon cs-nightlight
ruby alert cs-notifications
ink panel_bottom cs-panel
leaf battery_charge cs-power
plum shield cs-privacy
ink sleep cs-screensaver
sky power cs-startup-programs
rose paint_brush cs-themes
teal color preferences-desktop-theme qt5ct
leaf paint_brush qt6ct
teal grid cs-tiling
blue person cs-universal-access preferences-desktop-accessibility
rose person cs-user preferences-desktop-personal
plum people system-users preferences-system-users
blue square_multiple cs-windows
plum square_multiple cs-workspaces
ink pen cs-tablet
ink wrench applications-accessories
blue plug_connected preferences-desktop-peripherals
blue code applications-development
teal book applications-education
plum games applications-games
rose image applications-graphics
sky globe applications-internet map-globe
ruby music_note_2 applications-multimedia
blue briefcase applications-office
plum apps applications-other
ink server preferences-other
rose grid roseus-menu-applications
teal paint_brush roseus-look-and-feel
rose settings roseus-preferences
ink shield roseus-administration
sky settings roseus-system
sky wifi_1 roseus-connections
plum person roseus-personal
teal hand_right roseus-accessibility
rose wrench roseus-control-center
leaf beaker applications-science
ink settings applications-system
'''


def tile(color, name):
    top, bottom = COLORS[color]
    src = ET.parse(FLUENT / 'icons' / f'{name}_20_filled.svg').getroot()
    paths = ''.join(f'<path d="{path.attrib["d"]}"/>' for path in src.findall('{*}path'))
    if not paths:
        raise ValueError(name)
    if name == 'folder' and color == 'rose':
        paths += '<circle cx="15" cy="14" r="2.4" fill="#e978a0"/>'
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="96" height="96">
  <defs><linearGradient id="bg" x2=".22" y2="1">
    <stop stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/>
  </linearGradient></defs>
  <rect width="96" height="96" rx="22" fill="url(#bg)"/>
  <rect x="1" y="1" width="94" height="94" rx="21" stroke="white" stroke-opacity=".23" stroke-width="2" fill="none"/>
  <g transform="translate(15 15) scale(3.3)" fill="white">{paths}</g>
</svg>\n'''


def designs():
    yield 'roseus roseus-logo distributor-logo start-here', (ROOT / 'roseus-mark.svg').read_text()
    for source, names in APPS.items():
        yield names, (PACK / f'{source}.svg').read_text()
    for row in TILES.strip().splitlines():
        color, source, names = row.split(maxsplit=2)
        yield names, tile(color, source)


def system_designs():
    # Também cobrir aliases de outros desktops e tamanhos de fallback do GTK.
    mapping = Path(__file__).with_name('system-icons.txt')
    for row in mapping.read_text().splitlines():
        if not row or row.startswith('#'):
            continue
        color, source, names = row.split(maxsplit=2)
        if color == 'pack':
            svg = (PACK / f'{source}.svg').read_text()
        else:
            svg = tile(color, source)
        yield names, svg


def install(theme):
    target = theme / 'apps/scalable'
    target.mkdir(parents=True, exist_ok=True)
    icons = {}
    for names, svg in designs():
        ET.fromstring(svg)
        for name in names.split():
            if name in icons:
                raise ValueError(f'Ícone duplicado: {name}')
            icons[name] = svg
    launchers = set(icons)
    for names, svg in system_designs():
        ET.fromstring(svg)
        for name in names.split():
            if name in icons:
                raise ValueError(f'Ícone duplicado: {name}')
            icons[name] = svg
    # O GTK prefere uma imagem do tamanho exato ao SVG escalável. Redirecionar
    # também os tamanhos fixos conserva os aliases antigos sem exibir Mint-Y.
    rendered = {}
    for path in theme.glob('*/*/*'):
        if path.suffix not in ('.png', '.svg') or '-symbolic' in path.stem:
            continue
        if path.stem not in icons:
            raise ValueError(f'Ícone sem desenho Roseus: {path}')
        if path.parent == target and path.stem in launchers:
            continue
        path.unlink()
        if path.suffix == '.svg':
            path.write_text(icons[path.stem])
        else:
            size = str(int(path.parent.name.split('@')[0]) * (2 if '@2x' in path.parent.name else 1))
            key = (icons[path.stem], size)
            if key not in rendered:
                rendered[key] = subprocess.check_output(
                    ['rsvg-convert', '--width', size, '--height', size], input=key[0].encode())
            path.write_bytes(rendered[key])
    for name in sorted(launchers):
        svg = icons[name]
        path = target / f'{name}.svg'
        path.unlink(missing_ok=True)  # pode ser um alias do tema base
        path.write_text(svg)
    shutil.copyfile(FLUENT / 'LICENSE', theme / 'LICENSE-Fluent')
    (theme / 'icon-theme.cache').unlink(missing_ok=True)
    print(f'Roseus: {len(icons)} nomes de ícones em {theme}')


if __name__ == '__main__':
    install(Path(sys.argv[1]))
