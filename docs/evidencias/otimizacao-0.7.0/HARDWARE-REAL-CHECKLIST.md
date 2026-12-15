# Validação em hardware real — Roseus 0.7.0

**Status: bloqueada.** Esta máquina é um host Debian 13 de desenvolvimento; não
tem Roseus instalado e o instalador apaga disco. Nada nesta lista foi executado
em hardware real. A onda 10 (`subagentes/onda-10.json`) contém os checklists
detalhados por área.

## Pré-requisitos para desbloquear

- Máquina de teste dedicada, ou um disco descartável identificado por modelo e
  número de série; backup do disco que não será apagado.
- Pendrive ≥ 8 GB, ISO 0.7.0 das duas partes da release com `.sha256` conferido.
- Acesso físico/console serial, câmera ou captura de tela, e possibilidade de
  reinstalar/recuperar via live USB.
- Janela de manutenção e autorização explícita para apagar o disco alvo
  (EraseDisk). Sem isso, a validação continua bloqueada.

## Roteiro mínimo

1. **Live + benchmark:** boot BIOS e UEFI, rodar `scripts/benchmark.sh --out
   ...` e salvar `systemd-analyze`, `zram`, `swapon`, `sysctl`, unidades
   mascaradas e `systemctl --failed`.
2. **Instalação BIOS:** ext4 sem LUKS e swap Small; confirmar GRUB, boot sem a
   mídia, login, `lsblk -f`, `/etc/fstab`, `swapon --show` e ausência de
   `live-*`/`roseus-setup` no alvo.
3. **Instalação UEFI:** Secure Boot desligado; conferir ESP vfat, entrada
   `debian` no firmware e ausência de MOK automatizado. Secure Boot ligado no
   instalado continua não suportado (documentado em `docs/SECURE-BOOT.md`).
4. **Matriz de disco:** ext4, btrfs (@/@home/@cache/@log), xfs e f2fs; LUKS1,
   LVM e LUKS+LVM; Swap None/File/Suspend; conferir `crypttab` por UUID,
   `fstab`, `findmnt`, `vgs/lvs`, `swapon` e boot após reboot.
5. **Rede/energia/áudio/vídeo:** Ethernet, Wi-Fi, DNS, suspensão/resume,
   PipeWire, GPU/Mesa e firmware; registrar o que falhar sem mascarar.
6. **Rollback:** testar recuperação por live USB + chroot, GRUB anterior,
   abertura LUKS e restauração de backup.
7. **Evidência:** `docs/evidencias/hardware/HW-<id>/<data>-<sha7>/` com logs
   sanitizados, `sha256sum` da ISO, `lscpu`, `lspci -nnk`, `lsblk`, `mokutil
   --sb-state`, fotos/serial e veredito PASS/FAIL/BLOCKED/NÃO EXECUTADO.

## Critério de aceite

Todos os casos obrigatórios com PASS ou FAIL documentado e evidência; BLOCKED
apenas quando faltar hardware/firmware específico. Nenhum PASS sem log ou
captura. Segredos (senha de usuário/LUKS) não podem aparecer nas evidências.
