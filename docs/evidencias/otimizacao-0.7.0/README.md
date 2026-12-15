# Evidências — otimização 0.7.0

Esta pasta guarda a prova de execução da 0.7.0.

## Já registrado

- `verificacao-estatica.txt`: saída dos checks locais (sem ISO e sem toolchain
  Rust nesta máquina). O `verify.sh` completo tem 437 itens ok; as falhas são
  apenas os `.deb` locais antigos (0.5.1) e o `.deb` 0.7.0 do `roseus-setup`
  que o CI compila.
- `benchmark-host-debian-13.txt`: teste de fumaça do `scripts/benchmark.sh`
  no host de desenvolvimento (Debian 13), **não** é baseline da Roseus.
- `qemu/`: 20 execuções reais (BIOS/UEFI × 0.6.0/0.7.0 × 5 repetições), com o
  benchmark rodando dentro da ISO e a saída integral de cada execução.
  `qemu/RESUMO.md` traz medianas, diferenças e leitura honesta.
- `ci-green.txt`: runs verdes do PR #5, da main e da tag, e a ISO final em duas partes.
- `subagentes/`: 10 ondas × 10 sessões (100 no total), com resultados JSON e `RESUMO-100-SESSOES.md`.
- `HARDWARE-REAL-CHECKLIST.md`: roteiro e bloqueio da validação em hardware real.

## Como reproduzir a evidência de QEMU/ISO

O que foi feito nesta fase (para repetir ou estender):

1. Baixar a ISO 0.7.0 do artefato do CI e a 0.6.0 das partes da release.
2. Iniciar a ISO em QEMU (BIOS e UEFI) com `scripts/test-qemu.sh` ou com
   `qemu-system-x86_64 -enable-kvm -m 2048 -smp 2 -cdrom ...`.
3. Dentro da sessão live, abrir o terminal e rodar:

       bash /caminho/scripts/benchmark.sh --out ~/bench-0.7.0.txt

   (copiar `scripts/benchmark.sh` para o guest ou montar via pasta
   compartilhada/9p).
4. Coletar também:

       systemctl status zramswap --no-pager
       swapon --show
       sysctl vm.swappiness vm.page-cluster vm.vfs_cache_pressure
       systemctl is-enabled zramswap
       systemctl status NetworkManager-wait-online.service systemd-udev-settle.service cups-browsed.service --no-pager
       ls -lh /boot/initrd.img-*
       systemd-analyze
       systemd-analyze critical-chain --no-pager

5. Comparar com a ISO 0.6.0 no mesmo QEMU/host e salvar os arquivos aqui como
   `qemu-bios-0.6.0.txt` / `qemu-bios-0.7.0.txt` (e UEFI equivalente).
