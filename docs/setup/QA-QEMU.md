# QA E2E em QEMU — instalador Roseus

Guia operacional do harness [`scripts/qa-setup-qemu.sh`](../../scripts/qa-setup-qemu.sh)
para os casos Q-01..Q-12 de [QA.md](QA.md). Complementa os testes unitários,
loop device e a matriz visual; aqui o alvo é a ISO live em VM, com firmware
BIOS (SeaBIOS) ou UEFI (OVMF), instalação em disco virtual e reinício no
sistema instalado.

## 1. Limitação deste host e validação

O QEMU **não é executado na máquina de build/desenvolvimento** (3,6 GiB de
RAM, sem folga para uma VM desktop com Cinnamon e sem privilégio para tarefas
de virtualização pesadas). Nesta branch, o harness foi validado apenas com:

```bash
bash -n scripts/qa-setup-qemu.sh
./scripts/qa-setup-qemu.sh --help
./scripts/qa-setup-qemu.sh --dry-run
./scripts/qa-setup-qemu.sh --uefi --ram 1536 --dry-run
./scripts/qa-setup-qemu.sh --boot disk --display gtk --dry-run
```

A execução real acontece em um host/runner com `qemu-system-x86_64`,
`qemu-img`, RAM suficiente (≥ 4 GiB livres no host para a VM de 2048 MiB) e,
de preferência, `/dev/kvm` acessível. O script detecta `/dev/kvm` e usa
`-enable-kvm -cpu host`; se não estiver legível/gravável, cai
automaticamente para TCG (`--accel tcg` força TCG; `--accel kvm` exige KVM).

Nunca use `/tmp`, `/var/tmp` ou `/dev/shm` para o disco virtual: o script
recusa esses caminhos. O padrão é `$HOME/.cache/roseus-setup-qa`.

## 2. Requisitos

- ISO live construída em `dist/roseus-<VERSION>-amd64.iso` (ou caminho
  passado como argumento posicional).
- `qemu-system-x86_64` e `qemu-img` (pacotes `qemu-system-x86` e
  `qemu-utils`).
- Para UEFI: OVMF em `/usr/share/OVMF/OVMF_CODE_4M.fd` (detectado com
  `OVMF_VARS_4M.fd`) ou `/usr/share/OVMF/OVMF_CODE.fd` (pacote `ovmf`).
  O script escolhe o primeiro disponível e copia o template de variáveis para
  `<workdir>/OVMF_VARS.fd`, preservando a NVRAM entre execuções.
- `timeout` do coreutils (padrão 3600 s; `--timeout 0` desliga).
- Pelo menos 16 GiB livres no sistema de arquivos do `--workdir` para criar a
  imagem esparsa de 16 GiB (padrão `--disk-size 16G`, formato `qcow2`).
  O script reserva 256 MiB de folga e falha antes de criar se não houver
  espaço.
- Opcional: `socat` (ou `nc -U`) para enviar comandos ao monitor HMP e
  capturar `screendump`.

## 3. Uso do harness

```bash
scripts/qa-setup-qemu.sh [opções] [ISO]
```

Exemplos:

```bash
# Simular BIOS/SeaBIOS sem executar nada (valida ferramentas e imprime o comando)
scripts/qa-setup-qemu.sh --dry-run

# BIOS com a ISO padrão dist/roseus-<VERSION>-amd64.iso, disco novo, 2048 MiB
scripts/qa-setup-qemu.sh --fresh

# UEFI/OVMF com 1536 MiB e resolução 1024x600 para a matriz visual
scripts/qa-setup-qemu.sh --uefi --ram 1536 --resolution 1024x600 --fresh

# UEFI com Secure Boot (variantes OVMF secboot/MS, caso Q-05)
scripts/qa-setup-qemu.sh --uefi --fresh \
  --ovmf-code /usr/share/OVMF/OVMF_CODE_4M.secboot.fd \
  --ovmf-vars /usr/share/OVMF/OVMF_VARS_4M.ms.fd

# Mostrar a janela gráfica localmente (GTK) em vez de -display none
scripts/qa-setup-qemu.sh --display gtk --fresh

# Reaproveitar o mesmo disco/NVRAM e iniciar pelo disco instalado
scripts/qa-setup-qemu.sh --boot disk --firmware uefi --workdir "$HOME/.cache/roseus-setup-qa"
```

Opções principais:

| Opção | Padrão | Efeito |
|---|---|---|
| `--firmware bios\|uefi` (`--bios`, `--uefi`) | `bios` | SeaBIOS ou OVMF (pflash code+vars copiados) |
| `--ram MIB` | `2048` | RAM da VM; `1536` testa o aviso/bloqueio de RAM insuficiente |
| `--smp N` | `2` | vCPUs |
| `--disk-size SIZE` | `16G` | Tamanho da imagem esparsa (aceita sufixo K/M/G/T) |
| `--disk-format qcow2\|raw` | `qcow2` | Formato da imagem virtual |
| `--disk-image PATH` | `<workdir>/disk.<fmt>` | Caminho alternativo da imagem |
| `--workdir DIR` | `$HOME/.cache/roseus-setup-qa` | Artefatos; proibido em tmpfs |
| `--serial-log PATH` | `<workdir>/serial.log` | Saída serial (`-serial file:...`) |
| `--monitor-socket PATH` | `<workdir>/monitor.sock` | Socket HMP (`-monitor unix:...`) |
| `--display MODE` | `none` | `none`, `gtk`, `sdl` ou `vnc=:1`; com `none` a captura é via `screendump` |
| `--resolution WxH` | — | `virtio-vga` com `xres`/`yres` (ex.: `1024x600`) |
| `--timeout SECS` | `3600` | Mata a VM ao estourar; `0` = sem timeout |
| `--accel auto\|kvm\|tcg` | `auto` | KVM se `/dev/kvm` acessível; senão TCG |
| `--boot iso\|disk` | `iso` | `iso` anexa a ISO e usa `-boot order=d`; `disk` usa `-boot order=c` e não anexa a ISO |
| `--network none\|user` | `none` | `none` mantém offline (Q-10); `user` para testes com rede |
| `--fresh` | desligado | Recria a imagem virtual e o NVRAM OVMF |
| `--ovmf-code PATH` / `--ovmf-vars PATH` | detectado | Sobrescreve OVMF (ex.: Secure Boot) |
| `--dry-run` | desligado | Valida ferramentas e imprime o comando sem executar/criar arquivos |

O script monta sempre:

```text
qemu-system-x86_64 -m <RAM> -smp <N> [-enable-kvm -cpu host | -accel tcg,thread=multi]
  [-drive if=pflash,...,file=OVMF_CODE... -drive if=pflash,...,file=<workdir>/OVMF_VARS.fd]
  -display <MODE> [-device virtio-vga,xres=W,yres=H | -vga virtio]
  -serial file:<serial.log>
  -monitor unix:<monitor.sock>,server,nowait
  [-drive file=<ISO>,media=cdrom,readonly=on -boot order=d,menu=on | -boot order=c,menu=on]
  -drive file=<disk>,format=<fmt>,if=virtio
  [-nic none | -netdev user,id=net0 -device virtio-net-pci,netdev=net0]
```

Observações:

- Em `--dry-run` a ISO ausente gera apenas aviso (útil em host sem ISO
  construída); fora do dry-run a ISO é obrigatória em `--boot iso`.
- O socket do monitor é recriado a cada execução; não rode duas VMs no mesmo
  `--workdir` ao mesmo tempo.
- O log serial usa `-serial file:`, que sobrescreve o arquivo a cada boot.
  Guarde uma cópia (`sessao.log`/screenshots) antes de reiniciar a VM.
- A imagem é esparsa: só ocupa no host o que o sistema convidado gravar.
- O disco é anexado como `virtio-blk` (`/dev/vda` no live). Em BIOS o GRUB
  é instalado em modo legado; em UEFI a NVRAM persistente fica em
  `<workdir>/OVMF_VARS.fd` — **não apague** esse arquivo entre a instalação e
  o `--boot disk`.

## 4. Roteiro de sessão (boot da ISO → instalação → reinício)

### 4.1 Boot live e login

1. Inicie a VM (ex.: `scripts/qa-setup-qemu.sh --fresh` ou com
   `--display gtk` para interação direta).
2. Aguarde o boot da ISO até a tela de login/sessão live do Cinnamon.
   Usuário/senha do live: **`roseus` / `live`**.
3. Alternativamente, confirme o desktop pelo monitor:

   ```bash
   printf 'info status\n' | socat - UNIX-CONNECT:"$HOME/.cache/roseus-setup-qa/monitor.sock"
   ```

4. (Evidência Q-01) Capture a tela inicial pelo monitor (seção 5) e salve em
   `docs/evidencias/setup/qemu-bios/boot-live.png` ou
   `qemu-uefi/boot-live-uefi.png`.

### 4.2 Iniciar o instalador

Na sessão live, abra o terminal e verifique:

```bash
lsblk -o NAME,SIZE,MODEL,FSTYPE,MOUNTPOINTS
/usr/libexec/roseus-setup-engine --probe
systemctl --no-pager status roseus-setup 2>/dev/null || true
```

Confirme que o disco virtual aparece como `/dev/vda` (16 GiB, não removível)
e que a mídia live está em `/dev/sr0`. Abra o instalador pelo menu
(`install-roseus.desktop`) ou pelo terminal:

```bash
roseus-setup
```

Em UEFI, confirme que `--probe` reporta `"firmware":"uefi"`; em BIOS,
`"firmware":"bios"`.

### 4.3 Executar a instalação de teste

Percorra o fluxo real da UI (Q-02/Q-03/Q-04):

1. Boas-vindas → Idioma/Região/Teclado → Disco (EraseDisk, `/dev/vda`)
   → Opções avançadas (ext4/btrfs, LUKS/LVM/swap conforme o caso)
   → Conta (usuário/hostname/senha de teste; anote apenas o usuário)
   → Resumo (marque a confirmação destrutiva) → **Instalar Roseus**.
2. Autorize o `pkexec` com a senha da sessão live.
3. Acompanhe progresso/log; ao final, capture a tela `Fim`.
4. Durante a instalação, confira em outro terminal que nenhuma senha aparece
   em `ps`/ambiente e que `/var/log/roseus-setup.log` tem modo `0600`
   (S-02/S-03).

Capture as telas-chave (boas-vindas, resumo, progresso, fim) via
`screendump` (seção 5). Para o roteiro visual completo use
`scripts/qa-setup-capture.py` **dentro da sessão live** (QA.md §1.4).

### 4.4 Desligar com segurança

Prefira desligar pelo sistema convidado (menu do Cinnamon ou
`sudo poweroff`). Se estiver usando `-display none`, peça o desligamento
ACPI pelo monitor e aguarde o QEMU sair:

```bash
printf 'system_powerdown\n' | socat - UNIX-CONNECT:"$HOME/.cache/roseus-setup-qa/monitor.sock"
# aguarde o processo qemu encerrar; evite 'quit' durante escrita em disco
```

Se a VM travar, `quit` no monitor encerra o QEMU (risco de corrupção do disco
virtual; use só em último caso). O arquivo `serial.log` e a imagem
`disk.qcow2` ficam no `--workdir`.

### 4.5 Reiniciar do disco instalado

Com a mesma imagem, mesmo firmware e (em UEFI) mesmo `OVMF_VARS.fd`:

```bash
# BIOS
scripts/qa-setup-qemu.sh --boot disk --firmware bios --workdir "$HOME/.cache/roseus-setup-qa"

# UEFI (preserva a NVRAM/entrada de boot gravada pelo grub-install)
scripts/qa-setup-qemu.sh --boot disk --firmware uefi --workdir "$HOME/.cache/roseus-setup-qa"
```

Valide o boot do sistema instalado: login com o usuário criado na instalação,
`lsblk`, `findmnt /`, `grub-editenv list`/entrada no menu, presença de
`/var/log/roseus-setup.log` e (UEFI) partição ESP montada em `/boot/efi`.
Capture `boot-instalado.png` como evidência.

Para repetir do zero, use `--fresh` (apaga disco e NVRAM do workdir) ou crie
outro `--workdir`.

## 5. Captura de screenshot via monitor (HMP)

O monitor `unix:<workdir>/monitor.sock,server,nowait` aceita comandos HMP.
Com `-display none`, `screendump` grava a console gráfica atual (a janela do
instalador aparece normalmente no display virtual).

```bash
SOCK="${WORKDIR:-$HOME/.cache/roseus-setup-qa}/monitor.sock"

# Captura em PPM (formato nativo do screendump); use caminho absoluto
printf 'screendump /home/linuxuser/Roseus-Linux/docs/evidencias/setup/qemu-bios/boot-live.ppm\n' \
  | socat - UNIX-CONNECT:"$SOCK"

# Converter para PNG (ImageMagick ou Pillow), mantendo o PNG pequeno no repo
python3 - <<'PY'
from PIL import Image
Image.open("docs/evidencias/setup/qemu-bios/boot-live.ppm").save(
    "docs/evidencias/setup/qemu-bios/boot-live.png")
PY
```

Sem `socat`, use Python puro no socket Unix:

```bash
python3 - <<'PY'
import socket, os
sock = os.path.expanduser("~/.cache/roseus-setup-qa/monitor.sock")
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sock)
s.sendall(b"screendump /home/linuxuser/Roseus-Linux/docs/evidencias/setup/qemu-bios/resumo.ppm\n")
print(s.recv(4096).decode(errors="replace"))
s.close()
PY
```

Outros comandos úteis do monitor:

| Comando | Uso |
|---|---|
| `info status` | `running`/`paused` da VM |
| `screendump <caminho.ppm>` | captura a tela atual (QEMU grava no host) |
| `sendkey <tecla>` | envia teclado (ex.: `sendkey ctrl-alt-f1`, `sendkey ret`) |
| `system_powerdown` | pede desligamento ACPI ao convidado |
| `quit` | encerra o QEMU imediatamente (último recurso) |

Salve as evidências em `docs/evidencias/setup/qemu-bios/` e
`docs/evidencias/setup/qemu-uefi/` com nomes previstos em
`docs/evidencias/setup/README.md`; nunca versione `.qcow2`, ISOs ou logs com
senha. Logs de sessão devem incluir o comando QEMU completo (a linha impressa
pelo `--dry-run` serve como registro reproduzível) e a versão em `VERSION`.

## 6. Matriz de cenários

Execute cada linha em disco virtual novo (`--fresh` e/ou `--workdir`
dedicado), registrando o comando, o firmware detectado pelo `--probe` e as
capturas. Os casos Q-xx referenciam `docs/setup/QA.md`.

### 6.1 Firmware × sistema de arquivos/criptografia

| Caso | Firmware | Opções do instalador | Disco/opções do harness | Esperado |
|---|---|---|---|---|
| Q-01 | BIOS | — (só boot live) | `--firmware bios --fresh` | desktop live sobe; `roseus-setup` disponível |
| Q-02 | BIOS | EraseDisk + ext4, swap None | `--firmware bios --ram 2048 --fresh` | instala em `/dev/vda`; GRUB BIOS; reinicia pelo disco |
| Q-03 | UEFI | — (só boot live/probe) | `--uefi --fresh` | live sobe em UEFI; `--probe` reporta `uefi` |
| Q-04a | UEFI | EraseDisk + ext4 + ESP | `--uefi --fresh` | ESP 512 MiB + raiz ext4; GRUB UEFI; boot pelo disco com `--boot disk --uefi` |
| Q-04b | UEFI | EraseDisk + btrfs (+ subvolumes) | `--uefi --fresh` | `@`/`@home` montados; `fstab` com `subvol=`; boot ok |
| Q-05 | UEFI | Secure Boot (aviso no resumo) | `--uefi --ovmf-code ...secboot.fd --ovmf-vars ...VARS_4M.ms.fd --fresh` | Resumo mostra aviso de Secure Boot sem bloquear indevidamente; registrar se o GRUB do projeto não for shim assinado |
| Q-06 | BIOS | Disco 4 GiB | `--disk-size 4G --fresh` | UI/motor recusam antes de apagar, com mensagem clara |
| Q-07 | BIOS | Dois discos | adicionar segundo disco manualmente (ex.: `-drive file=extra.qcow2,...`) ou usar `--disk-image` + anexo extra | seletor lista ambos; só o escolhido é alterado |
| Q-08 | BIOS | Cancelar antes/depois do commit | `--fresh` | Cancelar só antes do commit; depois fica desabilitado com aviso |
| Q-09 | BIOS | Cancelar senha do `pkexec` | `--fresh` | UI mostra erro, não trava, permite tentar de novo |
| Q-10 | BIOS | Instalação offline | padrão `--network none` | instalação completa sem rede |
| Q-11 | ambos | Log da instalação | `--fresh` | `/var/log/roseus-setup.log` no live e no instalado, 0600, sem senhas |
| Q-12 | BIOS | pt_BR e en_US | `--fresh` | todos os textos traduzidos, sem chaves faltando |

### 6.2 Apagar disco: ext4, btrfs, LUKS e LVM

| Cenário | Opções na UI | Verificação após instalar |
|---|---|---|
| ext4 simples (BIOS e UEFI) | EraseDisk, ext4, sem criptografia/LVM, swap None/Small | `lsblk -f`: raiz ext4, ESP vfat em UEFI; boot do disco instalado |
| btrfs com subvolumes (BIOS e UEFI) | EraseDisk, btrfs, swap None/File | `findmnt /` mostra `subvol=@`; `/etc/fstab` com `@home`; boot ok |
| LUKS2 na raiz (BIOS e UEFI) | EraseDisk, ext4, criptografia ativada (senha = senha do usuário) | `lsblk -f` mostra `crypto_LUKS`; `/etc/crypttab` presente; boot pede senha LUKS e monta a raiz |
| LVM sobre LUKS (BIOS e UEFI) | EraseDisk, LVM + criptografia | `lsblk` mostra PV/VG/LV (`crypt -> LVM`); `/etc/fstab` e initramfs configurados; boot ok |
| LVM sem LUKS | EraseDisk, LVM desligado/ligado conforme matriz do contrato | VG/LV persistentes após reboot |
| Swap | None / Small / Suspend / File | `swapon --show` e `/etc/fstab` coerentes com a escolha |

### 6.3 Partições existentes (disco "sujo")

Para testar sobrescrita, coexistência e formatação seletiva, crie partições
antes de abrir o instalador (na sessão live, com o disco virtual montado em
`/dev/vda`; **somente no disco virtual**):

```bash
lsblk /dev/vda
# Exemplo UEFI: ESP + partição ext4 com dados
sudo parted /dev/vda --script mklabel gpt \
  mkpart ESP fat32 1MiB 513MiB set 1 esp on \
  mkpart dados ext4 513MiB 100%
sudo mkfs.vfat -F32 /dev/vda1
sudo mkfs.ext4 -L dados-antigos /dev/vda2
sudo mkdir -p /mnt/dados && sudo mount /dev/vda2 /mnt/dados
echo "arquivo preservado" | sudo tee /mnt/dados/teste.txt
sudo umount /mnt/dados
```

Em BIOS, substitua a partição ESP por uma tabela `msdos`/GPT com partição
`bios_grub` e uma partição ext4, conforme o cenário. Para testar btrfs,
LUKS ou LVM existentes, formate `/dev/vda2` com `mkfs.btrfs`,
`cryptsetup luksFormat /dev/vda2` ou `pvcreate`/`vgcreate` (interativo) e
repita o probe com `/usr/libexec/roseus-setup-engine --probe`.

| Modo | Como testar | Esperado |
|---|---|---|
| EraseDisk sobre disco particionado | Disco acima + EraseDisk (ext4/btrfs/LUKS/LVM) | todas as partições antigas removidas; nova tabela/partições conforme plano; dados antigos não preservados |
| Alongside | Partição ext4 existente com espaço livre/redimensionável + modo Together/Alongside | partição existente reduzida sem corromper `teste.txt`; novo sistema criado no espaço liberado; `teste.txt` ainda legível pelo live |
| Manual com `format=false` | Manual usando partição existente como `/home` ou `/data` sem formatar | partição não é formatada; `teste.txt` preservado e montado no sistema instalado |
| Manual com `format=true` | Manual marcando formatação de partição existente | confirmação destrutiva exigida; dados apagados após instalar |
| Partição LUKS/LVM existente (Manual) | Criar LUKS/LVM no live e abrir/fechar no instalador; ao menos garantir que o probe lista `crypto_LUKS`/`LVM2_member` | plano recusa ou usa conforme contrato; nenhum dado apagado sem `format=true` e confirmação |

Depois de cada execução, registre `sudo sfdisk -l /dev/vda`, `lsblk -f` e
`blkid` no log de evidência (sem senhas). Falhas de espaço (Q-06) também podem
ser reproduzidas com disco de 4 GiB e partições pré-existentes.

## 7. Solução de problemas

| Sintoma | Causa provável / ação |
|---|---|
| `erro: OVMF nao encontrado` | Instale `ovmf` ou use `--firmware bios`; em distros com outro caminho, passe `--ovmf-code`/`--ovmf-vars` |
| `erro: --accel kvm pedido, mas /dev/kvm nao esta acessivel` | Use `--accel auto` (fallback TCG) ou libere `/dev/kvm` (grupo `kvm`) |
| `erro: --workdir nao pode ficar em /tmp` | Use `$HOME/.cache/roseus-setup-qa` ou outro caminho em `/home` |
| `erro: espaco livre insuficiente` | Aponte `--workdir` para um sistema com ≥ 16 GiB livres (ou reduza `--disk-size`) |
| Monitor recusa conexão | O socket é criado no boot; verifique se o QEMU está rodando e se o caminho do `--workdir` é o mesmo |
| UEFI não acha o boot após instalar | O `OVMF_VARS.fd` precisa ser o mesmo entre instalação e `--boot disk`; não use `--fresh` no reinício |
| Boot direto pelo disco sem instalador | Use `--boot disk`; em UEFI mantenha `--firmware uefi` |
| Tela preta em `-display none` | É esperado sem display local; use `screendump` no monitor ou `--display gtk`/`vnc=:1` |
| Timeout 124 | Aumente `--timeout` (TCG é lento) ou rode em host com KVM |

## 8. Critérios de aceite dos casos QEMU

- BIOS e UEFI: fluxo completo termina em `Fim`, o disco instalado inicia com
  `--boot disk` e o sistema instalado contém o usuário criado.
- Evidências em `docs/evidencias/setup/qemu-bios/` e `qemu-uefi/`:
  comando QEMU completo, `sessao.log` (sem senhas), capturas de boot live,
  resumo, progresso, fim e boot instalado; em UEFI, ESP e aviso de Secure
  Boot quando testado.
- Nenhum artefato grande (`.qcow2`, ISO) é commitado; apenas logs e PNGs
  pequenos.
- Sem senhas em logs, screenshots, argv ou ambiente.
- `--dry-run` continua funcionando sem ISO e sem criar arquivos, e `bash -n
  scripts/qa-setup-qemu.sh` passa.
