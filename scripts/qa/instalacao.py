#!/usr/bin/python3
"""Instala a ISO numa VM, sem interface, e usa o sistema instalado.

    scripts/qa/instalacao.py <cenário> <ISO> <pasta de resultados> [motor]

Com [motor], usa esse roseus-setup-engine no lugar do que está na ISO.

O disco instalado inicia pelo GRUB dele, sem nenhum ajuste: a unidade de teste
entra por credencial SMBIOS do systemd. Precisa de qemu, ovmf, e2fsprogs e, no
cenário ao lado do Windows, de root para montar a imagem do disco.
"""
import base64
import json
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import time

AQUI = Path(__file__).resolve().parent
SENHA = "1357913579"  # só dígitos: iguais em qualquer teclado e inertes no menu do GRUB
CENARIOS = {
    "bios-btrfs": {"firmware": "bios", "fs": "btrfs", "modo": "erase_disk", "telas": True,
                   "telas_boot": True},
    "uefi-ext4": {"firmware": "uefi", "fs": "ext4", "modo": "erase_disk",
                  "secure_boot": True, "ambiente": True, "kernel": True},
    "uefi-luks-hibernar": {"firmware": "uefi", "fs": "btrfs", "modo": "erase_disk",
                           "cifrar": True, "swap": "suspend"},
    "secureboot-btrfs": {"firmware": "uefi", "fs": "btrfs", "modo": "erase_disk",
                         "secure_boot": True, "telas_boot": True},
    "ao-lado-ntfs": {"firmware": "uefi", "fs": "btrfs", "modo": "alongside"},
    "essencial": {"firmware": "uefi", "fs": "btrfs", "modo": "erase_disk", "essencial": True},
}
UNIDADE = """[Unit]
Description=Teste de instalação
After=local-fs.target dbus.service
[Service]
Type=simple
ExecStart=/bin/sh -c 'mkdir -p /run/qa && mount -o ro LABEL=ROSEUSQA /run/qa && exec python3 /run/qa/convidado.py {fase}'
"""


def roda(*args):
    subprocess.run(args, check=True)


def credencial(nome, texto):
    valor = base64.b64encode(texto.encode()).decode()
    return ["-smbios", f"type=11,value=io.systemd.credential.binary:{nome}={valor}"]


def disco_com_windows(imagem, tmp):
    """GPT com ESP e NTFS, no formato que o instalador do Windows deixa."""
    roda("truncate", "-s", "64G", str(imagem))
    subprocess.run(["sfdisk", "-q", str(imagem)], check=True, text=True, input=(
        "label: gpt\n"
        "size=260MiB, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name=\"EFI system partition\"\n"
        "type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name=\"Basic data partition\"\n"))
    loop = subprocess.check_output(["losetup", "-Pf", "--show", str(imagem)], text=True).strip()
    monta = tmp / "monta"
    monta.mkdir()
    try:
        roda("udevadm", "settle")
        roda("mkfs.vfat", "-F32", f"{loop}p1")
        roda("mkntfs", "-Q", "-q", "-L", "Windows", f"{loop}p2")
        roda("mount", f"{loop}p1", str(monta))
        (monta / "EFI/Microsoft/Boot").mkdir(parents=True)
        (monta / "EFI/Microsoft/Boot/bootmgfw.efi").write_text("windows\n")
        roda("umount", str(monta))
        roda("ntfs-3g", f"{loop}p2", str(monta))
        roda("sh", "-c", f"cd '{monta}' && for n in 1 2 3 4; do head -c 200M /dev/urandom > dados$n; done"
             " && md5sum dados* > SOMAS")
        roda("umount", str(monta))
    finally:
        roda("sync")
        roda("losetup", "-d", loop)


class VM:
    def __init__(self, cenario, tmp, saida, iso):
        self.cenario, self.tmp, self.saida, self.iso = cenario, tmp, saida, iso
        self.disco = tmp / "disco.img"
        self.vars = tmp / "vars.fd"
        self.serial = saida / "serial.log"
        self.serial.write_bytes(b"")
        self.lido = 0
        self.processo = None
        if cenario["firmware"] == "uefi":
            origem = "OVMF_VARS_4M.ms.fd" if cenario.get("secure_boot") else "OVMF_VARS_4M.fd"
            shutil.copy(f"/usr/share/OVMF/{origem}", self.vars)

    def liga(self, fase, com_iso=False):
        monitor = self.tmp / "monitor"
        monitor.unlink(missing_ok=True)
        args = ["qemu-system-x86_64", "-accel", "kvm", "-cpu", "host", "-smp", "4", "-m", "4096",
                "-display", "none", "-device", "VGA,xres=1280,yres=800", "-no-reboot",
                "-monitor", f"unix:{monitor},server,nowait",
                "-chardev", f"file,id=s0,path={self.serial},append=on", "-serial", "chardev:s0",
                "-drive", f"file={self.disco},if=virtio,format=raw,discard=unmap,cache=unsafe",
                "-drive", f"file={self.tmp / 'qa.img'},if=virtio,format=raw,readonly=on",
                "-nic", "user,model=virtio-net-pci"]
        if self.cenario["firmware"] == "uefi":
            codigo = "OVMF_CODE_4M.secboot.fd" if self.cenario.get("secure_boot") else "OVMF_CODE_4M.fd"
            args += ["-machine", "q35,smm=on" if self.cenario.get("secure_boot") else "q35",
                     "-drive", f"if=pflash,unit=0,format=raw,readonly=on,file=/usr/share/OVMF/{codigo}",
                     "-drive", f"if=pflash,unit=1,format=raw,file={self.vars}"]
            if self.cenario.get("secure_boot"):
                args += ["-global", "driver=cfi.pflash01,property=secure,value=on"]
        if com_iso:
            args += ["-cdrom", str(self.iso), "-boot", "d"]
        args += credencial("systemd.extra-unit.roseus-qa.service", UNIDADE.format(fase=fase))
        args += credencial("systemd.unit-dropin.multi-user.target", "[Unit]\nWants=roseus-qa.service\n")
        self.processo = subprocess.Popen(args)
        self.ligada_em = time.time()
        for _ in range(50):
            if monitor.exists():
                break
            time.sleep(0.2)
        self.monitor = socket.socket(socket.AF_UNIX)
        self.monitor.connect(str(monitor))

    def comando(self, texto):
        try:
            self.monitor.sendall(texto.encode() + b"\n")
        except OSError:
            pass  # a VM acabou de desligar

    def captura(self, nome):
        self.comando(f"screendump {self.saida / (nome + '.png')} -f png")

    def digita_senha(self):
        for tecla in [*SENHA, "ret"]:
            self.comando(f"sendkey {tecla} 40")
            time.sleep(0.12)

    def linhas(self):
        dados = self.serial.read_bytes()
        fim = dados.rfind(b"\n") + 1
        novas = dados[self.lido:fim].decode(errors="replace").splitlines()
        self.lido = fim
        return [linha[linha.index("QA "):].strip() for linha in novas if "QA " in linha]

    def acompanha(self, fase, limite):
        """Segue a fase até a VM desligar. Devolve True se ela passou."""
        resultado = None
        terminou_em = None
        comecou = False
        proxima_senha = self.ligada_em + 12
        while time.time() - self.ligada_em < limite:
            for linha in self.linhas():
                print(f"[{fase}] {linha[3:]}", flush=True)
                tipo, _, resto = linha[3:].partition(" ")
                comecou = comecou or tipo in ("inicio", "ok", "FALHA")
                if tipo == "tela":
                    self.captura(resto)
                elif tipo == "senha":
                    self.digita_senha()
                elif tipo == "fim":
                    resultado = resto == "ok"
                    terminou_em = time.time()
                elif tipo == "hiberna":
                    self.espera_desligar(180)
                    print(f"[{fase}] VM desligada pela hibernação; religando", flush=True)
                    self.liga(fase)
                    comecou = False
                    proxima_senha = self.ligada_em + 12
            if self.processo.poll() is not None:
                return bool(resultado)
            if self.cenario.get("telas_boot") and fase == "segundo" and not comecou:
                self.captura(f"boot-{int(time.time() - self.ligada_em):02d}s")
            if terminou_em and time.time() > terminou_em + 60:
                # A sessão live espera um Enter para "remover a mídia"; o disco
                # já foi desmontado e sincronizado.
                self.comando("sendkey ret")
                if time.time() > terminou_em + 80:
                    self.comando("quit")
            if fase == "instalar" and not comecou and 8 < time.time() - self.ligada_em < 40:
                # O menu da ISO não tem tempo limite.
                self.comando("sendkey ret")
                time.sleep(4)
            if self.cenario.get("cifrar") and fase != "instalar" and not comecou \
                    and time.time() > proxima_senha:
                self.captura(f"{fase}-senha-{int(time.time() - self.ligada_em)}s")
                time.sleep(1)
                self.digita_senha()
                proxima_senha = time.time() + 25
            time.sleep(1)
        print(f"[{fase}] FALHA: sem resposta em {limite} s", flush=True)
        self.captura(f"{fase}-travada")
        time.sleep(3)
        self.processo.kill()
        self.processo.wait()
        return False

    def espera_desligar(self, limite):
        try:
            self.processo.wait(limite)
        except subprocess.TimeoutExpired:
            self.captura("hibernar-travada")
            time.sleep(3)
            self.processo.kill()
            self.processo.wait()


def main():
    nome, iso, saida = sys.argv[1], Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
    cenario = {**CENARIOS[nome], "senha": SENHA}
    saida.mkdir(parents=True, exist_ok=True)
    tmp = saida / "tmp"
    shutil.rmtree(tmp, ignore_errors=True)
    tmp.mkdir()

    qa = tmp / "qa"
    qa.mkdir()
    for parte in ("convidado.py", "sessao.py"):
        shutil.copy(AQUI / parte, qa)
    if len(sys.argv) > 4:
        shutil.copy(sys.argv[4], qa / "motor")
        print("motor do instalador: fora da ISO")
    (qa / "cenario.json").write_text(json.dumps(cenario))
    roda("mke2fs", "-q", "-t", "ext4", "-L", "ROSEUSQA", "-d", str(qa), str(tmp / "qa.img"), "64M")

    vm = VM(cenario, tmp, saida, iso)
    if cenario["modo"] == "alongside":
        disco_com_windows(vm.disco, tmp)
    else:
        roda("truncate", "-s", "48G", str(vm.disco))

    fases = [("instalar", 3000), ("primeiro", 1200)]
    if cenario["fs"] == "btrfs":
        fases += [("segundo", 600), ("terceiro", 420)]
    if cenario.get("kernel"):
        fases += [("kernel", 900)]
    passou = True
    for fase, limite in fases:
        print(f"== {nome}: {fase}", flush=True)
        vm.liga(fase, com_iso=fase == "instalar")
        if not vm.acompanha(fase, limite):
            passou = False
            if fase == "instalar":
                break
    shutil.rmtree(tmp, ignore_errors=True)
    print(f"{nome}: {'passou' if passou else 'FALHOU'}")
    sys.exit(0 if passou else 1)


main()
