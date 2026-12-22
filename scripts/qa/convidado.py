#!/usr/bin/python3
"""Parte de dentro da VM do teste de instalação (ver scripts/qa/instalacao.py).

Roda como root, iniciado por uma unidade que o host injeta por credencial
SMBIOS: a imagem e o sistema instalado não levam nada de teste. Fala com o host
por linhas na porta serial.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

SERIAL = open("/dev/ttyS0", "w", buffering=1)
GIB = 1024**3
SESSAO = str(Path(__file__).with_name("sessao.py"))
KERNEL_NOVO = "/usr/lib/roseus/roseus-kernel-novo"


def diz(tipo, texto=""):
    for linha in str(texto).splitlines() or [""]:
        SERIAL.write(f"QA {tipo} {linha}\r\n")


def roda(*args, **kw):
    return subprocess.run(args, capture_output=True, text=True, **kw)


def saida(*args):
    return roda(*args).stdout.strip()


FALHAS = []


def confere(ok, nome, detalhe=""):
    diz("ok" if ok else "FALHA", nome + (f": {detalhe}" if detalhe and not ok else ""))
    if not ok:
        FALHAS.append(nome)


def tela(nome):
    """Pede uma captura ao host e dá tempo para ela."""
    diz("tela", nome)
    time.sleep(6)


def espera(condicao, segundos):
    fim = time.time() + segundos
    while time.time() < fim:
        if condicao():
            return True
        time.sleep(2)
    return False


def ativo(unidade):
    return saida("systemctl", "is-active", unidade) == "active"


# ------------------------------------------------------------ sessão live


def na_sessao(*args, conta="roseus"):
    uid = saida("id", "-u", conta)
    return subprocess.Popen(
        ["runuser", "-u", conta, "--", "env", "DISPLAY=:0",
         f"XAUTHORITY=/home/{conta}/.Xauthority", f"XDG_RUNTIME_DIR=/run/user/{uid}",
         f"DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus", *args],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)


def ilha(codigo="ILHA._applet_label.text"):
    """Texto da ilha, ou o resultado de outro código avaliado no Cinnamon."""
    fora, erro = na_sessao("python3", SESSAO, "js", codigo).communicate(timeout=30)
    return fora.strip() or erro.strip()[-300:]


def ilha_mostra(trecho, nome, foto=None, segundos=15):
    visto = set()

    def mostra():
        texto = ilha()
        visto.add(texto)
        return trecho in texto

    ok = espera(mostra, segundos)
    confere(ok, nome, f"procurava {trecho!r}, viu {sorted(visto)[-8:]}")
    if ok and foto:
        tela(foto)


def ilha_viva():
    """Música, andamento e relógio, lidos do próprio painel."""
    tocador = na_sessao("python3", SESSAO, "tocador")
    ilha_mostra("♪ Faixa de teste 1", "a ilha mostra a música", "live-musica")
    ilha("ILHA.on_applet_middle_clicked()")
    ilha_mostra("⏸ Faixa de teste 1", "o clique do meio pausa")
    ilha("ILHA._mediaCommand('Next')")
    ilha_mostra("Faixa de teste 2", "a ilha troca de faixa")
    roda("pkill", "-f", "sessao.py tocador")
    tocador.wait()
    confere(espera(lambda: "Faixa" not in ilha(), 15), "a música some quando o player fecha")

    na_sessao("python3", SESSAO, "ajuste", "showClock", "true").wait()
    ilha_mostra(time.strftime("%H:"), "a ilha mostra o relógio", "live-relogio")
    na_sessao("python3", SESSAO, "ajuste", "showClock", "false").wait()

    Path("/run/unattended-upgrades.progress").write_text("Progress: 40.0 % (teste)")
    ilha_mostra("⟳ Atualizando", "a ilha mostra as atualizações automáticas")
    ilha("ILHA._stopProgress(); ILHA._applyProgress()")

    # Uma instalação de verdade pelo PackageKit, o serviço que a loja usa.
    roda("apt-get", "update")
    roda("apt-get", "install", "-y", "--no-install-recommends", "packagekit-tools")
    loja = subprocess.Popen(["pkcon", "-y", "--noninteractive", "install", "inkscape"],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    ilha_mostra("%", "a ilha mostra o andamento da loja", "live-andamento", 120)
    texto = loja.communicate(timeout=400)[0]
    confere(loja.returncode == 0, "o PackageKit instala um pacote", texto[-300:])
    confere(espera(lambda: "⟳" not in ilha(), 20), "o andamento some no fim", ilha())


def papeis_de_parede():
    janela = na_sessao("cinnamon-settings", "backgrounds")
    time.sleep(12)
    tela("live-planos-de-fundo")
    janela.terminate()


def modo_claro():
    """Escolhe o modo claro em Configurações > Temas e abre os aplicativos."""
    ajustes = na_sessao("cinnamon-settings", "themes")
    time.sleep(12)
    tela("claro-configuracoes")
    clique = na_sessao("python3", SESSAO, "clica", "Claro")
    erro = clique.communicate(timeout=60)[1]
    time.sleep(3)
    tela("claro-escolhido")
    tema = na_sessao("gsettings", "get", "org.cinnamon.desktop.interface", "gtk-theme").communicate()[0]
    confere("Roseus-Claro" in tema, "Configurações > Temas troca para o modo claro", tema + erro[-300:])
    ajustes.terminate()
    # Se a escolha pela janela falhar, as telas seguintes ainda valem.
    na_sessao("gsettings", "set", "org.cinnamon.desktop.interface", "gtk-theme", "Roseus-Claro").wait()
    na_sessao("gsettings", "set", "org.x.apps.portal", "color-scheme", "prefer-light").wait()
    roda("pkill", "-x", "roseus-welcome")
    for programa in ("nemo", "roseus-welcome", "roseus-monitor", "roseus-calculator", "roseus-disk",
                     "roseus-voltar-gui", "gnome-software"):
        processo = na_sessao(programa)
        time.sleep(10)
        tela(f"claro-{programa}")
        confere(processo.poll() is None or programa in ("nemo", "gnome-software"),
                f"{programa} abre no modo claro")
        roda("pkill", "-f", programa)
        time.sleep(1)
    na_sessao("gsettings", "reset", "org.cinnamon.desktop.interface", "gtk-theme").wait()
    na_sessao("gsettings", "reset", "org.x.apps.portal", "color-scheme").wait()


def area_de_trabalho():
    confere(espera(lambda: roda("pgrep", "-x", "cinnamon").returncode == 0, 180),
            "a sessão live abre o Cinnamon")
    time.sleep(30)
    tela("live-inicio")
    # É por aqui que libadwaita, Flatpaks e o navegador decidem claro ou escuro.
    portal = na_sessao("gdbus", "call", "--session", "--dest", "org.freedesktop.portal.Desktop",
                       "--object-path", "/org/freedesktop/portal/desktop", "--method",
                       "org.freedesktop.portal.Settings.Read",
                       "org.freedesktop.appearance", "color-scheme")
    resposta = portal.communicate(timeout=60)[0].strip()
    confere("uint32 1" in resposta, "o portal informa a preferência pelo escuro", resposta)
    for programa in ("roseus-voltar-gui", "roseus-monitor", "roseus-setup"):
        processo = na_sessao(programa)
        time.sleep(10)
        tela(f"live-{programa}")
        confere(processo.poll() is None, f"{programa} abre e continua aberto",
                processo.stderr.read()[-300:] if processo.poll() is not None else "")
        roda("pkill", "-f", programa)
        time.sleep(1)
    na_sessao("notify-send", "Teste da ilha", "Uma notificação para a captura de tela.").wait()
    time.sleep(2)
    tela("live-ilha")
    Path("/run/reboot-required").touch()
    time.sleep(6)
    tela("live-reinicio")
    aviso = na_sessao("systemctl", "--user", "is-active", "roseus-aviso-reinicio.service")
    confere(aviso.communicate(timeout=30)[0].strip() == "active", "a ilha avisa que falta reiniciar")
    Path("/run/reboot-required").unlink()
    ilha_viva()
    papeis_de_parede()
    modo_claro()
    registro = Path("/home/roseus/.cinnamon/glass.log")
    erros = []
    if registro.is_file():
        erros = [linha for linha in registro.read_text(errors="replace").splitlines()
                 if "roseus-island" in linha and "error" in linha.lower()]
    confere(not erros, "a ilha não registra erros", " | ".join(erros[:3]))


def particao(papel, tamanho, fs, ponto=None, formatar=True, device=None, cifrar=False):
    return {"role": papel, "device": device, "size_mib": tamanho, "filesystem": fs,
            "mount_point": ponto, "encrypted": cifrar, "lvm": False,
            "btrfs_subvolume": "@" if fs == "btrfs" else None, "format": formatar}


def monta_plano(cenario, probe):
    disco = next(d for d in probe["disks"] if d["path"] == "/dev/vda")
    cifrar = cenario.get("cifrar", False)
    swap = cenario.get("swap", "none")
    partes, redimensiona = [], None
    if cenario["modo"] == "alongside":
        esp = next(p for p in disco["partitions"] if p["esp"])
        ntfs = next(p for p in disco["partitions"] if p["fstype"] == "ntfs")
        partes.append(particao("efi", esp["size_bytes"] // 1024**2, "vfat", "/boot/efi",
                               False, esp["path"]))
        redimensiona = {"partition": ntfs["path"], "new_size_bytes": 25 * GIB}
    elif probe["firmware"] == "uefi":
        partes.append(particao("efi", 512, "vfat", "/boot/efi"))
    else:
        partes.append(particao("bios_grub", 8, "ext4", None, False))
    if swap == "suspend":
        ram = probe["total_ram_mib"]
        partes.append(particao("swap", (-(-ram // 1024) + 1) * 1024, "swap", cifrar=cifrar))
    partes.append(particao("root", None, cenario["fs"], "/", cifrar=cifrar))
    return {
        "version": 1, "mode": cenario["modo"],
        "disk": {k: disco[k] for k in ("path", "size_bytes", "model", "serial")},
        "firmware": probe["firmware"], "filesystem": cenario["fs"], "encrypt": cifrar,
        "lvm": False, "swap": swap, "partitions": partes, "alongside_resize": redimensiona,
        "locale": "pt_BR.UTF-8", "timezone": "America/Sao_Paulo", "keyboard_layout": "br",
        "keyboard_variant": "abnt2", "hostname": "roseus-qa", "full_name": "Teste",
        "username": "teste", "root_policy": "locked",
    }


def instalar(cenario):
    if cenario.get("telas"):
        area_de_trabalho()
    motor = "/usr/libexec/roseus-setup-engine"
    novo = Path(__file__).with_name("motor")
    if novo.exists():
        # O artefato do CI perde a permissão de execução, e /run é noexec.
        motor = "/usr/local/bin/roseus-setup-engine"
        roda("install", "-m", "0755", str(novo), motor)
        diz("info", "usando o motor do commit em teste, não o da ISO")
    probe = json.loads(saida(motor, "--probe"))
    confere(probe["secure_boot"] == cenario.get("secure_boot", False), "probe: Secure Boot")
    pedido = {"type": "start", "version": 1, "plan": monta_plano(cenario, probe),
              "password": cenario["senha"], "root_password": None}
    inicio = time.time()
    processo = subprocess.Popen([motor, "--stdio"], stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    processo.stdin.write(json.dumps(pedido) + "\n")
    processo.stdin.flush()
    fim, passo, ultimas = None, None, []
    for linha in processo.stdout:
        try:
            evento = json.loads(linha)
        except ValueError:
            diz("log", linha[:300])
            continue
        if evento["type"] == "step" and evento["step"] != passo:
            passo = evento["step"]
            diz("passo", f"{int(time.time() - inicio)}s {passo}: {evento['title']}")
        elif evento["type"] == "log":
            ultimas = (ultimas + [evento["line"][:300]])[-25:]
        elif evento["type"] in ("finished", "error"):
            fim = evento
            break
    processo.stdin.close()
    processo.wait(timeout=120)
    if not fim or fim["type"] != "finished":
        for linha in ultimas:
            diz("log", linha)
    confere(bool(fim) and fim["type"] == "finished", "instalação", json.dumps(fim, ensure_ascii=False))
    diz("info", f"instalado em {int(time.time() - inicio)} s")


# ------------------------------------------------------- sistema instalado


def subvolume():
    return saida("findmnt", "-no", "FSROOT", "/").lstrip("/")


def tela_de_login():
    ok = espera(lambda: ativo("lightdm.service")
                and roda("pgrep", "-f", "slick-greeter").returncode == 0, 180)
    confere(ok, "a tela de login aparece")
    time.sleep(12)
    tela("login")


def geral(cenario):
    tela_de_login()
    tipo = saida("findmnt", "-no", "FSTYPE", "/")
    confere(tipo == cenario["fs"], "sistema de arquivos da raiz", tipo)
    confere("ID=roseus" in Path("/etc/os-release").read_text().splitlines(), "os-release da Roseus")
    confere(roda("dpkg", "--audit").stdout == "", "dpkg sem pendências")
    confere(roda("apt-get", "check").returncode == 0, "dependências do apt")
    verifica = roda("findmnt", "--verify")
    confere(verifica.returncode == 0, "fstab", verifica.stdout[-400:])
    confere("Status: active" in saida("ufw", "status"), "firewall ligado")
    if cenario.get("essencial"):
        confere(roda("dpkg-query", "-W", "docker.io").returncode != 0, "sem ferramentas de desenvolvimento")
    else:
        confere(ativo("docker.socket") and not ativo("docker.service"), "Docker só sob demanda")
    confere(roda("id", "teste").returncode == 0, "conta criada")
    config = roda("lightdm", "--show-config")
    confere("greeter-hide-users=false" in config.stdout + config.stderr,
            "a tela de login mostra as contas")
    menu = Path("/boot/grub/grub.cfg").read_text()
    confere("menuentry 'Roseus GNU/Linux'" in menu and "set lang=pt_BR" in menu,
            "menu do GRUB com o nome da distro, em português",
            "; ".join(l for l in menu.splitlines() if "menuentry '" in l or "lang=" in l)[:400])
    for pacote in ("roseus-theme", "roseus-island", "roseus-settings", "roseus-voltar",
                   "pipewire-audio", "unattended-upgrades"):
        estado = saida("dpkg-query", "-W", "-f=${db:Status-Status}", pacote)
        confere(estado == "installed", f"pacote {pacote}", estado)
    atualiza = roda("apt-get", "update")
    confere(atualiza.returncode == 0 and "W:" not in atualiza.stderr, "apt update sem avisos",
            atualiza.stderr[-400:])
    confere(not list(Path("/etc/apt/trusted.gpg.d").glob("*roseus*")) and
            not list(Path("/etc/apt/trusted.gpg.d").glob("*helium*")),
            "chaves de terceiros fora do trusted.gpg.d")
    if cenario["firmware"] == "uefi":
        carregador_efi()
    if cenario.get("secure_boot"):
        estado = saida("mokutil", "--sb-state")
        confere("SecureBoot enabled" in estado, "iniciou com Secure Boot ligado", estado)
    if cenario.get("cifrar"):
        swap = saida("lsblk", "-rno", "NAME,TYPE,MOUNTPOINT")
        confere("roseus-swap crypt [SWAP]" in swap, "swap cifrada em uso", swap)
    falhas = saida("systemctl", "--failed", "--no-legend", "--plain")
    confere(falhas == "", "nenhum serviço falhou", falhas)
    diz("info", saida("systemd-analyze", "time").splitlines()[0])


def carregador_efi():
    """Uma atualização do shim ou do GRUB precisa chegar à partição EFI."""
    na_esp = Path("/boot/efi/EFI/debian/grubx64.efi")
    na_esp.write_text("versão antiga\n")
    roda("apt-get", "install", "-y", "--reinstall", "grub-efi-amd64-signed")
    confere(na_esp.read_bytes() == Path("/usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed").read_bytes(),
            "atualização do GRUB chega à partição EFI")


def outro_sistema():
    ntfs = saida("blkid", "-t", "TYPE=ntfs", "-o", "device")
    Path("/mnt/win").mkdir(exist_ok=True)
    montou = roda("mount", "-t", "ntfs3", "-o", "ro", ntfs, "/mnt/win")
    confere(montou.returncode == 0, "NTFS reduzido monta sem 'dirty'", montou.stderr)
    roda("sh", "-c", "cd /mnt/win && md5sum -c SOMAS")
    somas = roda("md5sum", "-c", "SOMAS", cwd="/mnt/win")
    confere(somas.returncode == 0, "arquivos do outro sistema intactos", somas.stdout[-300:])
    tamanho = int(saida("blockdev", "--getsize64", ntfs) or 0)
    confere(abs(tamanho - 25 * GIB) < 2 * 1024**2, "partição NTFS no tamanho pedido", str(tamanho))
    confere(Path("/boot/efi/EFI/Microsoft/Boot/bootmgfw.efi").read_text() == "windows\n",
            "carregador do outro sistema intacto")
    roda("umount", "/mnt/win")


def primeiro(cenario):
    geral(cenario)
    if cenario["modo"] == "alongside":
        outro_sistema()
    if cenario.get("ambiente"):
        ambiente()
    if cenario.get("kernel"):
        troca = roda(KERNEL_NOVO, "instalar")
        confere(troca.returncode == 0, "instalar o kernel do backports", (troca.stdout + troca.stderr)[-400:])
        confere(Path("/run/reboot-required").exists(), "o sistema sabe que falta reiniciar")
    if cenario["fs"] != "btrfs":
        recusa = roda("roseus-voltar", "criar")
        confere(recusa.returncode != 0 and "btrfs" in recusa.stderr, "Voltar explica a falta do btrfs")
        return
    Path("/etc/qa").write_text("antes")
    criado = roda("roseus-voltar", "criar", "teste do CI")
    confere(criado.returncode == 0, "criar ponto", criado.stderr)
    ponto = criado.stdout.split()[1] if criado.returncode == 0 else ""
    Path("/etc/qa").write_text("depois")
    Path("/home/teste/arquivo").write_text("pessoal")
    if cenario.get("telas") and volta_pela_janela(cenario):
        return
    voltou = roda("roseus-voltar", "voltar", ponto)
    confere(voltou.returncode == 0, "voltar para o ponto", voltou.stderr)


def volta_pela_janela(cenario):
    """A volta como a pessoa faz: janela, confirmação e senha."""
    auto = Path("/etc/lightdm/lightdm.conf.d/99-qa.conf")
    auto.write_text("[Seat:*]\nautologin-user=teste\n")
    roda("systemctl", "restart", "lightdm")
    confere(espera(lambda: roda("pgrep", "-u", "teste", "-x", "cinnamon").returncode == 0, 120),
            "a conta criada abre a área de trabalho")
    time.sleep(25)
    tela("instalado-inicio")
    roda("pkill", "-f", "roseus-welcome")
    # Aberto pelo Cinnamon, como pelo menu: fora da sessão não há quem peça a senha.
    na_sessao("python3", SESSAO, "js", "imports.misc.util.spawnCommandLine('roseus-voltar-gui')",
              conta="teste").wait()
    time.sleep(8)
    tela("voltar-pontos")

    def clica(botao):
        clique = na_sessao("python3", SESSAO, "clica", botao, conta="teste")
        erro = clique.communicate(timeout=60)[1]
        confere(clique.returncode == 0, f"botão {botao}", erro[-300:])
        time.sleep(3)

    antes = saida("roseus-voltar", "listar").count("\n")
    clica("Voltar")
    tela("voltar-confirma")
    clica("Voltar")
    tela("voltar-senha")
    diz("senha")
    feito = espera(lambda: saida("roseus-voltar", "listar").count("\n") > antes, 60)
    confere(feito, "voltar para o ponto pela janela")
    time.sleep(3)
    tela("voltar-reiniciar")
    auto.unlink()
    return feito


def kernel(_cenario):
    padrao = saida("dpkg-query", "-W", "-f=${Version}", "linux-image-amd64")
    em_uso = saida("dpkg-query", "-W", "-f=${Version}", f"linux-image-{os.uname().release}")
    diz("info", f"kernel {os.uname().release} ({em_uso})")
    confere("~bpo" in em_uso, "iniciou no kernel novo", em_uso)
    confere("SecureBoot enabled" in saida("mokutil", "--sb-state"), "o kernel novo inicia com Secure Boot")
    falhas = saida("systemctl", "--failed", "--no-legend", "--plain")
    confere(falhas == "", "nenhum serviço falhou no kernel novo", falhas)
    volta = roda(KERNEL_NOVO, "remover")
    confere(volta.returncode == 0, "desfazer a troca do kernel", (volta.stdout + volta.stderr)[-400:])
    agora = saida("dpkg-query", "-W", "-f=${Version}", "linux-image-amd64")
    confere("~bpo" in padrao and "~bpo" not in agora, "linux-image-amd64 volta ao estável", agora)
    confere("~bpo" not in saida("dpkg-query", "-W", "-f=${db:Status-Abbrev}${Version}\n", "linux-image-*", "firmware-*"),
            "nenhum pacote do backports sobra")
    confere(len(list(Path("/boot").glob("vmlinuz-*"))) >= 1, "resta um kernel para iniciar")


def ambiente():
    """Um projeto isolado de verdade, com a conta criada pelo instalador."""
    roda("loginctl", "enable-linger", "teste")
    uid = saida("id", "-u", "teste")
    espera(lambda: Path(f"/run/user/{uid}/bus").exists(), 30)
    projeto = Path("/home/teste/loja")

    def comum(*args):
        return roda("runuser", "-u", "teste", "--", "env", "HOME=/home/teste",
                    f"XDG_RUNTIME_DIR=/run/user/{uid}",
                    f"DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus", *args, cwd=str(projeto))

    roda("runuser", "-u", "teste", "--", "sh", "-c",
         "mkdir -p /home/teste/loja /home/teste/.ssh && echo segredo > /home/teste/.ssh/id")
    criado = comum("roseus-ambiente", "criar", "--node", "22", "--python", "3.12")
    confere(criado.returncode == 0, "criar ambiente", criado.stderr[-400:])
    versoes = comum("roseus-ambiente", "rodar", "sh", "-c",
                    "node --version && python3 --version && python3 -c 'import ssl, sqlite3' && touch feito")
    confere("v22." in versoes.stdout and "Python 3.12" in versoes.stdout,
            "versões pedidas no ambiente", (versoes.stdout + versoes.stderr)[-400:])
    confere((projeto / "feito").exists() and (projeto / "feito").owner() == "teste",
            "arquivos do projeto continuam da pessoa")
    espia = comum("roseus-ambiente", "rodar", "sh", "-c", "cat /home/teste/.ssh/id; ls /home")
    confere("segredo" not in espia.stdout and espia.stdout.split() == ["dev"],
            "o ambiente não alcança a pasta pessoal", espia.stdout)


def segundo(cenario):
    confere(subvolume() == "@", "o próximo boot usa o sistema principal", subvolume())
    confere(Path("/etc/qa").read_text() == "antes", "o sistema voltou ao ponto")
    confere(Path("/home/teste/arquivo").read_text() == "pessoal", "arquivos pessoais mantidos")
    lista = saida("roseus-voltar", "listar")
    diz("info", lista)
    confere("Antes de voltar para" in lista, "o sistema anterior foi guardado")
    falhas = saida("systemctl", "--failed", "--no-legend", "--plain")
    confere(falhas == "", "nenhum serviço falhou depois de voltar", falhas)
    if cenario.get("swap") == "suspend":
        hiberna()
    # O próximo boot entra pelo submenu dos pontos, como quem o escolhe à mão.
    Path("/boot/grub/custom.cfg").write_text('set default="Voltar para um ponto anterior>0"\n')


def hiberna():
    diz("hiberna")
    antes = saida("cat", "/proc/sys/kernel/random/boot_id")
    pedido = roda("systemctl", "hibernate")
    time.sleep(25)
    # Só chega aqui, com a mesma memória, se o sistema tiver retomado.
    fria = saida("journalctl", "-b", "-k", "--grep", "PM: hibernation", "-o", "cat")
    confere(pedido.returncode == 0 and "exit" in fria
            and saida("cat", "/proc/sys/kernel/random/boot_id") == antes,
            "hibernar e retomar", (pedido.stderr + fria)[-300:])


def terceiro(_cenario):
    onde = subvolume()
    confere(onde.startswith("@voltar/") and onde.endswith("/raiz"), "inicia por um ponto no GRUB", onde)
    confere("Status: active" in saida("ufw", "status"), "sistema do ponto funciona")
    confere(roda("roseus-voltar", "auto").returncode == 0, "auto não falha dentro de um ponto")


def main():
    fase = sys.argv[1]
    cenario = json.loads(Path(__file__).with_name("cenario.json").read_text())
    diz("inicio", fase)
    try:
        {"instalar": instalar, "primeiro": primeiro, "segundo": segundo, "terceiro": terceiro,
         "kernel": kernel}[fase](cenario)
    except Exception as erro:  # noqa: BLE001 - qualquer erro reprova a fase
        confere(False, "exceção no teste", repr(erro))
    diz("fim", "FALHA" if FALHAS else "ok")
    os.sync()
    time.sleep(1)
    roda("systemctl", "poweroff")


main()
