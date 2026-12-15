# Resultados de QEMU — Roseus 0.6.0 vs 0.7.0

5 repetições por combinação. QEMU com KVM, `-machine q35`, 1536 MiB de RAM, 2 vCPUs, disco de saída ext4. O benchmark roda por um serviço injetado no initramfs, 25 s após o boot; o `systemd-analyze` é coletado nesse momento.

**Limite metodológico:** o initramfs de teste foi reconstruído e recomprimido em zstd nível 3 para **as duas versões** ao injetar o serviço. Isso isola o userspace/rootfs; não é uma medição exata do initramfs de produção da 0.6.0 (que usa o padrão do trixie). O BIOS foi boot direto de kernel; o UEFI passou por OVMF → GRUB → kernel, e o `systemd-analyze` não inclui firmware/GRUB.

| Modo | Versão | Boot total (média / mediana) | Kernel (mediana) | Userspace (mediana) | Unidades mascaradas | zram | Pacotes | Monitor (bytes) | Disco (bytes) |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|
| BIOS | 0.6 | 21.79s / 22.04s | 4.35s | 17.46s | 9 | ausente | 2601 | 1140104 | 848464 |
| BIOS | 0.7 | 22.67s / 22.35s | 4.83s | 17.52s | 12 | ativo | 2602 | 649736 | 473608 |
| UEFI | 0.6 | 20.77s / 20.74s | 3.87s | 17.00s | 9 | ausente | 2601 | 1140104 | 848464 |
| UEFI | 0.7 | 21.43s / 21.33s | 3.93s | 17.54s | 12 | ativo | 2602 | 649736 | 473608 |

## Diferença observada (0.7.0 vs 0.6.0, medianas)

- **BIOS**: boot total 22.04s → 22.35s (+0.31s); monitor 1140104 → 649736 bytes (-43.0%); disco 848464 → 473608 bytes (-44.2%).
- **UEFI**: boot total 20.74s → 21.33s (+0.59s); monitor 1140104 → 649736 bytes (-43.0%); disco 848464 → 473608 bytes (-44.2%).

## Leitura honesta

- **Comprovado:** zram ativo com zstd/prioridade 100 em 5/5 execuções da 0.7.0 e ausente em 5/5 da 0.6.0; sysctl `vm.swappiness=180` e `page-cluster=0` aplicados; `units_masked` subiu de 9 para 12 (as três máscaras novas); binários do Monitor e do Uso de Disco caíram ~43% e ~44%.
- **Não comprovado:** ganho de tempo de boot. Nesta medição o boot total da 0.7.0 ficou dentro da variação do QEMU e, nas medianas, ligeiramente acima (BIOS +0,31 s; UEFI +0,59 s). O initramfs de teste e o serviço de zram adicionam trabalho; não há evidência para anunciar boot mais rápido.
- **Conclusão para a release:** as mudanças de memória/apps/serviços são verificáveis e ficam; a alegação de boot mais rápido deve ficar fora das notas até uma medição com o initramfs de produção e mais repetições. O harness e os dados brutos estão nesta pasta para refazer a conta.

## Arquivos brutos

`bios-0.6-r*.txt`, `bios-0.7-r*.txt`, `uefi-0.6-r*.txt`, `uefi-0.7-r*.txt` — saída integral do `scripts/benchmark.sh` mais `systemd-analyze blame`, zram, máscaras, initramfs e unidades com falha.
