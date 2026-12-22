#!/usr/bin/python3
"""Ajudante do teste em VM que roda dentro da sessão gráfica (ver convidado.py).

    sessao.py tocador              um player MPRIS de mentira, até ser encerrado
    sessao.py js <código>          avalia no Cinnamon e imprime o resultado
    sessao.py ajuste <chave> <v>   muda um ajuste da ilha como a janela dela faz
    sessao.py clica <botão>        aciona um botão pelo nome, como um leitor de tela
"""
import json
from pathlib import Path
import sys
import time

import gi
from gi.repository import Gio, GLib

ILHA = "imports.ui.appletManager.getRunningInstancesForUuid('roseus-island@roseus')[0]"
MPRIS = """<node><interface name="org.mpris.MediaPlayer2.Player">
<method name="PlayPause"/><method name="Next"/><method name="Previous"/>
<property name="PlaybackStatus" type="s" access="read"/>
<property name="Metadata" type="a{sv}" access="read"/></interface></node>"""


def tocador():
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    estado = {"PlaybackStatus": "Playing", "faixa": 1}

    def valor(nome):
        if nome == "PlaybackStatus":
            return GLib.Variant("s", estado[nome])
        return GLib.Variant("a{sv}", {
            "xesam:title": GLib.Variant("s", f"Faixa de teste {estado['faixa']}"),
            "xesam:artist": GLib.Variant("as", ["Banda do CI"])})

    def chamada(_bus, _quem, caminho, interface, metodo, _args, convite):
        if metodo == "PlayPause":
            estado["PlaybackStatus"] = "Paused" if estado["PlaybackStatus"] == "Playing" else "Playing"
        else:
            estado["faixa"] += 1 if metodo == "Next" else -1
        mudou = {nome: valor(nome) for nome in ("PlaybackStatus", "Metadata")}
        bus.emit_signal(None, caminho, "org.freedesktop.DBus.Properties", "PropertiesChanged",
                        GLib.Variant("(sa{sv}as)", (interface, mudou, [])))
        convite.return_value(None)

    bus.register_object("/org/mpris/MediaPlayer2", Gio.DBusNodeInfo.new_for_xml(MPRIS).interfaces[0],
                        chamada, lambda _b, _q, _c, _i, nome: valor(nome), None)
    Gio.bus_own_name_on_connection(bus, "org.mpris.MediaPlayer2.roseusqa", Gio.BusNameOwnerFlags.NONE)
    GLib.MainLoop().run()


def js(codigo):
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    ok, texto = bus.call_sync("org.Cinnamon", "/org/Cinnamon", "org.Cinnamon", "Eval",
                              GLib.Variant("(s)", (codigo.replace("ILHA", ILHA),)), None,
                              Gio.DBusCallFlags.NONE, 10000, None).unpack()
    print(json.loads(texto) if ok and texto else texto)
    return 0 if ok else 1


def ajuste(chave, valor):
    arquivo, = (Path.home() / ".config/cinnamon/spices/roseus-island@roseus").glob("*.json")
    dados = json.loads(arquivo.read_text())
    dados[chave]["value"] = json.loads(valor)
    arquivo.write_text(json.dumps(dados, indent=4))
    return js(f"ILHA.settings.remoteUpdate('{chave}', '{valor}')")


def clica(nome):
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    def procura(no, nivel=0):
        if no is None or nivel > 40:
            return None
        try:
            if no.get_name() == nome and "button" in no.get_role_name() and \
                    no.get_state_set().contains(Atspi.StateType.SHOWING):
                return no
            filhos = [no.get_child_at_index(i) for i in range(no.get_child_count())]
        except GLib.Error:
            return None
        # O diálogo aberto por último vem depois da janela que o abriu.
        for filho in reversed(filhos):
            achado = procura(filho, nivel + 1)
            if achado:
                return achado
        return None

    fim = time.time() + 20
    while time.time() < fim:
        for i in range(Atspi.get_desktop(0).get_child_count()):
            app = Atspi.get_desktop(0).get_child_at_index(i)
            if app is None:
                continue
            botao = procura(app)
            if botao:
                return 0 if botao.get_action_iface().do_action(0) else 1
        time.sleep(1)
    print(f"botão {nome!r} não encontrado", file=sys.stderr)
    return 1


sys.exit({"tocador": tocador, "js": js, "ajuste": ajuste, "clica": clica}[sys.argv[1]](*sys.argv[2:]))
