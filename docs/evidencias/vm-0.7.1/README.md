# Evidências — Roseus 0.7.1 em VM (QEMU + WHPX)

Coletadas em 2026-12-20 numa VM QEMU 11.2.0 com aceleração WHPX, num host
Windows 11 (i3-1005G1, 4 GB de RAM). A VM tem 4 vCPUs, 1792 MiB e disco
virtio qcow2. A instalação veio da ISO oficial `roseus-0.7.1-amd64.iso`
(sha256 `49464207ef4ffe61a7378c209d682e343e99272649a47b627dd2779f49acf5a2`).

**Isto não é hardware real.** Os números servem de referência para a VM. Não
substituem os itens de hardware real do roadmap, que continuam abertos.

## Boot headless automatizado (`scripts/boot-test-qemu.sh`)

| Firmware | Resultado | Tempo até o login | `[FAILED]` no systemd |
|---|---|---:|---:|
| BIOS (SeaBIOS) | PASS | 40 s | 0 |
| UEFI (OVMF/EDK II) | PASS | 39 s | 0 |

O controle negativo com `--timeout 8` saiu com `FAIL: timeout de 8s sem prompt
de login` e código 1, o que mostra que o script não dá PASS sem ter visto o login.

Comando usado no host Windows:

```sh
QEMU=.../qemu-system-x86_64.exe BSDTAR=/c/Windows/System32/tar.exe \
  scripts/boot-test-qemu.sh --firmware bios|uefi --accel whpx --ram 1792 roseus-0.7.1-amd64.iso
```

O script carrega o kernel e o initrd da própria ISO direto pelo QEMU, para
poder passar `console=ttyS0`. Por isso o GRUB da mídia não é exercitado.

Arquivos: `boot-test-bios.txt`, `boot-test-uefi.txt` (trecho do log serial até
o `roseus login:`).

## Benchmark do sistema instalado (`scripts/benchmark.sh`)

Foram três boots do disco instalado (BIOS, ext4 + swap de 2 GiB + zram). Cada
coleta foi feita 30 s depois de `systemctl is-system-running --wait`.

| Execução | Kernel | Userspace | Total | MemAvailable | `--failed` |
|---|---:|---:|---:|---:|---:|
| r1 | 8,699 s | 10,817 s | 19,517 s | 1 237 976 kB | 0 |
| r2 | 6,426 s | 8,340 s | 14,766 s | 1 221 592 kB | 0 |
| r3 | 5,833 s | 8,132 s | 13,966 s | 1 224 452 kB | 0 |
| **mediana** | 6,426 s | 8,340 s | 14,766 s | 1 224 452 kB | |

Leitura:

- A r1 veio logo depois de uma compilação Rust dentro da VM, com o cache de
  disco do host frio. As r2 e r3 são boots repetidos e dão uma referência
  melhor.
- O zram está ativo (zstd, prioridade 100) ao lado da swap em disco
  (prioridade -2). Também estão aplicados `vm.swappiness=180` e
  `page-cluster=0`, com 11 unidades mascaradas e nenhuma unidade com falha.
- O primeiro item do `systemd-analyze blame` é o `docker.service` nas três
  execuções (4,2 s na r1, cerca de 2,8 s na r2 e na r3), puxado pelo
  `roseus-dev`. Se a meta for reduzir o boot, ele é o principal candidato a
  ativação sob demanda (socket).
- Os apps próprios abrem `--version` em cerca de 30 ms. O `roseus-setup` não
  existe no sistema instalado, como esperado, porque é removido do alvo.

Arquivos: `vm-bios-0.7.1-r{1,2,3}.txt`, com a saída integral do
`benchmark.sh`, o `systemd-analyze blame` (top 15), o `systemctl --failed` e o
`is-system-running`.

## Correção do instalador validada na VM

Os testes do `setup-engine` rodaram dentro da VM, com o `cargo` 1.85.1 do
trixie (`cargo test -p setup-engine`): 179 + 15 + 8 testes passaram, nenhum
falhou e não houve warning. Entre eles estão os três testes novos de
`write_default_locale`. O sistema instalado confirma o layout que o motor
recusava: `/etc/default/locale -> ../locale.conf`.
