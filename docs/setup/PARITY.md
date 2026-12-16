# Matriz de paridade — `roseus-setup` vs. Calamares

Status: especificação da Onda 0 (branch `feat/instalador-roseus`). Nenhum caso
foi executado nesta máquina: workers não rodam `cargo`, `make`, `lb` nem
QEMU. A primeira execução completa acontece no CI/QEMU após as ondas de
implementação, antes do cutover do Calamares (T5-02). As decisões que explicam
estas escolhas estão em [`ADR.md`](ADR.md); o contrato de tipos e protocolo é
[`CONTRACT.md`](CONTRACT.md).

## Critérios e prioridades

- **P0 — bloqueante.** Precisa passar para a ISO ser liberada e para o cutover
  remover o Calamares. Falha P0 não pode ser aceita como "conhecida".
- **P1 — importante com margem documentada.** Deve ser testado; se ficar
  limitado ou não suportado nesta versão, precisa estar registrado na coluna
  de limitação e nas notas de release, sem prometer paridade total com o
  Calamares.
- **Limitação conhecida** aparece explicitamente na linha e na seção final.
  Não é o mesmo que falha escondida: o teste deve provar que o caminho suportado
  funciona e que o caminho limitado avisa ou recusa de forma honesta.

Método de verificação previsto: QEMU com firmware UEFI (OVMF) e BIOS (SeaBIOS),
discos virtuais novos e discos com sistemas existentes (ext4/NTFS), rede
desligada nos casos offline, inspeção do `/target` montado ou do disco
inicializado, `dpkg-query` no alvo e coleta de log
(`/var/log/roseus-setup.log`, permissão `0600`) sem senhas. Onde o teste
depender de hardware real (Secure Boot, Wi-Fi, suspend), o status fica P1 ou
"não testado" até existir evidência registrada.

## Matriz

| ID | Área / cenário | Prioridade | Paridade esperada e verificação | Limitação / observação |
| --- | --- | --- | --- | --- |
| PAR-ERASE-UEFI | Apagar disco UEFI | P0 | Instalação `EraseDisk` em disco GPT com firmware UEFI: partição EFI montada em `/boot/efi`, cadeia GRUB/shim em `\EFI\debian`, entrada em `efibootmgr`, boot pelo OVMF (Secure Boot desligado) até o login. | Boot com Secure Boot ligado no instalado não é suportado; ver PAR-SEC-SB-WARN/INSTALLED. |
| PAR-ERASE-BIOS | Apagar disco BIOS | P0 | `EraseDisk` em firmware BIOS: tabela/partição de boot BIOS (`grub-pc-bin`), `grub-install` no disco, boot pelo SeaBIOS até o login. | Sem suporte a UEFI 32 bits. |
| PAR-FS-EXT4 | Root ext4 | P0 | `mkfs.ext4`, `fstab`, montagem de `/` e `/boot/efi`, boot completo em UEFI e BIOS; checagem de permissões e autoresize/partição. | Caso base de todos os demais filesystems. |
| PAR-FS-BTRFS | Root btrfs | P0 | Subvolumes padrão equivalentes ao Calamares (`@`, `@home`, `@cache`, `@log`, e swap subvol se aplicável), `compress=zstd:1`, `fstab` com `subvol=`, boot e uso normal. | Swap arquivo em btrfs tem restrição de CoW/compressão; ver PAR-SWAP-FILE. |
| PAR-FS-XFS | Root XFS | P0 | `mkfs.xfs`, `fstab`, initramfs com módulo necessário, boot e login em UEFI/BIOS. | Sem snapshot/rollback nativo; fora de escopo. |
| PAR-FS-F2FS | Root F2FS | P0 | `mkfs.f2fs` (`f2fs-tools` presente), `fstab`, initramfs com suporte, boot e login em UEFI/BIOS. | Testar também criação de swap em partição; swap arquivo em F2FS quando aplicável. |
| PAR-SWAP-PART | Swap em partição (`None`/`Small`/`Suspend`) | P0 | `SwapKind::None` não cria swap; `Small`/`Suspend` criam partição swap (`mkswap`/`swapon`), `fstab` com UUID; `Suspend` dimensiona para hibernação e adiciona `resume=` no GRUB quando suportado. | Teste de hibernação real em hardware é P1; paridade de configuração é P0. |
| PAR-SWAP-FILE | Swap em arquivo (`File`) | P0 (ext4/xfs) / P1 (btrfs) | Em ext4/xfs: cria arquivo `/swapfile` (ou nome definido), permissões `0600`, `mkswap`, `swapon`, `fstab`; ativa no boot. Em btrfs: ser honesto sobre a exigência de subvolume sem CoW/compressão; se não garantido, recusar com mensagem ou usar partição. | Swap arquivo em btrfs e `resume` a partir de swap criptografado ficam como P1/limitação conhecida se não houver teste completo. |
| PAR-LUKS1 | Root criptografado LUKS1 | P0 | `cryptsetup luksFormat --type luks1` (senha via stdin, sem argv/log), abertura do mapper, `crypttab`/`fstab`, initramfs com unlock no boot (teclado incluso), boot até login; senha errada falha de forma clara. | Somente LUKS1; LUKS2/TPM não são suportados. Criptografia é de root; `/boot` separado fica fora da criptografia. |
| PAR-LUKS1-LVM | LUKS1 + LVM (layout simplificado) | P1 | Um único PV no mapper LUKS, um VG e LV(s) para root (e home/swap previstos no plano), ativação no initramfs com `cryptsetup`/`lvm2`, `fstab` por `/dev/mapper`, boot completo. | **Limitação conhecida:** layout simplificado de um PV/VG; sem layouts LVM arbitrários, múltiplos PVs, RAID ou volumes aninhados. |
| PAR-LVM | LVM sem criptografia | P0 | `pvcreate`/`vgcreate`/`lvcreate`, `fstab` com `/dev/mapper`, initramfs com `lvm2`, boot completo em UEFI/BIOS. | Um disco; sem RAID/multi-device. |
| PAR-LOCALE-TZ | Locale, fuso e relógio | P0 | Locale pt_BR/en_US gerado (`locale-gen`, `update-locale`), `/etc/default/locale`, `/etc/timezone`, `/etc/localtime` para o fuso escolhido, relógio em UTC; conferir no boot instalado. | Sem `localepurge`; catálogos completos conforme a ISO. |
| PAR-KEYBOARD | Teclado (X11 e console) | P0 | Layout/variante (ex.: `br`/`abnt2`) gravados em `/etc/X11/xorg.conf.d/00-keyboard.conf`, layout de console e configuração usada pelo Cinnamon/LightDM; testar digitação em terminal e na tela de login. | Variantes exóticas dependem dos dados do `xkeyboard-config`/console-setup presentes na ISO. |
| PAR-USER-SUDO | Usuário, sudo e grupos | P0 | Usuário criado com `useradd` (home `0700`, shell `/bin/bash`), grupos padrão do Calamares (`sudo`, `audio`, `video`, `plugdev`, `netdev`, `lpadmin`, `scanner`, `bluetooth`, `sambashare`, `users`, ...), `sudo` funcional; username inválido é rejeitado pela validação; senha nunca aparece em log/argv. | `forbidden_names` inclui `root`; força de senha mínima conforme contrato/UI (8–64, sem senha fraca). |
| PAR-ROOT-POLICY | Root com senha ou bloqueado | P0 | `RootPolicy::SameAsUser`: root usa a mesma senha e login/su (ou equivalente) funciona; `RootPolicy::Locked`: senha de root bloqueada, usuário com sudo continua funcionando. | Testar ambos os caminhos; não gravar senha de root em log. |
| PAR-HOSTNAME | Hostname e `/etc/hosts` | P0 | Hostname validado (RFC-ish, sem `localhost`), gravado em `/etc/hostname`, `127.0.1.1` em `/etc/hosts` e refletido no prompt/boot. | Nome inválido/duplicado com `localhost` deve ser rejeitado na validação. |
| PAR-LIGHTDM | LightDM, greeter e sessão | P0 | `/etc/lightdm/lightdm.conf` configura `lightdm` com greeter disponível (`slick-greeter`/`lightdm-gtk-greeter`), sessão Cinnamon como padrão, sem autologin no instalado; login gráfico funciona após boot. | Autologin é só do live; instalação não deve herdar autologin. |
| PAR-GRUB-THEME | GRUB, tema e menu | P0 | `grub-install` BIOS/UEFI, `grub-mkconfig`/`update-grub`, tema Roseus e wallpaper em `/boot/grub` (com fallback se a cópia falhar), menu com entrada do sistema e timeout; `os-prober` detecta outro SO instalado (teste com disco Windows/Linux virtual). | Tema/GRUB depende dos arquivos do overlay e dos pacotes `grub-*`; Secure Boot instalado segue limitação própria. |
| PAR-INITRAMFS | Regeneração do initramfs | P0 | `update-initramfs -u -k all` no chroot após criptografia/LVM/swap/filesystem; initramfs contém `cryptsetup`, `lvm2` e módulos do filesystem escolhido; boot de todos os casos acima sem emergência. | Testar cada combinação de filesystem/LUKS/LVM na matriz, não só o caso ext4. |
| PAR-SYSTEM-BASE | machine-id, hwclock, rede básica | P1 | `/etc/machine-id` novo/válido, relógio em UTC, configuração de rede básica copiada/limpa sem resíduos do live quando aplicável; conferir no sistema instalado. | Itens de bastidor do Calamares; registrar o que foi efetivamente implementado no T3. |
| PAR-LIVE-PKG-REMOVE | Remoção de pacotes live no alvo | P0 | Após instalar, `calamares`, `calamares-settings-debian`, `live-boot`, `live-boot-initramfs-tools`, `live-config`, `live-config-systemd` e `live-tools` não estão instalados; `roseus-installer` continua instalado; `linux-image-amd64`, GRUB/shim, `parted`, `cryptsetup` e `lvm2` continuam instalados; nenhum `autoremove` destrutivo foi executado. | Verificar com `dpkg-query` no alvo e revisar o log; falha de remoção de pacote crítico não pode virar sucesso silencioso. |
| PAR-CLEANUP | Limpeza e desmontagem | P0 | Remover `/etc/calamares` e `/usr/share/calamares`; remover `/etc/xdg/autostart/roseus-welcome.desktop` mantendo o pacote `roseus-welcome` no menu; limpar temporários/segredos; `sync`, desmontar tudo de `/target`, fechar LUKS/LVM abertos; sistema instalado inicia sem autostart do welcome e sem hooks live. | Não apagar arquivo pertencente a pacote que deve permanecer; conferir que o atalho do instalador não quebra o fluxo de primeiro boot. |
| PAR-ALONGSIDE-EXT4 | Instalar ao lado de ext4 existente (limitação conhecida: não oferecido na UI nesta entrega) | P1 (adiado; UI só oferece apagar disco e partições existentes) | Disco virtual com ext4 + dados: detectar espaço livre/partição, redimensionar com `resize2fs`/`parted` preservando arquivos, criar root/EFI/swap (conforme plano), `fstab`, GRUB com entrada do sistema anterior; dados originais intactos e ambos os sistemas iniciam. | Sem suporte a redimensionar sistemas de arquivos diferentes de ext4 neste modo; falha de resize deve abortar antes de formatar. |
| PAR-ALONGSIDE-NTFS | Instalar ao lado de NTFS/Windows | P1 (limitação conhecida para shrink) | Detectar partição NTFS/Windows e preservá-la; com espaço livre existente, instalar Roseus ao lado e detectar a entrada Windows no GRUB; nunca formatar NTFS sem confirmação explícita. | **Limitação conhecida:** encolher NTFS exige `ntfsresize`/`ntfs-3g`, que não estão nas dependências mínimas atuais; sem essa ferramenta, o instalador deve recusar o resize com mensagem clara em vez de prometer paridade. BitLocker não é suportado. |
| PAR-MANUAL-EXISTING | Particionamento manual com partições existentes | P1 (limitação conhecida de escopo) | Selecionar partições já existentes para `/boot/efi`, `/`, `/home`, swap e data, com opção de formatar (`format: true/false`) e montagem correta; partições não selecionadas permanecem intactas; validação recusa dispositivo ausente/inexistente. | **Limitação conhecida:** o modo manual inicial usa partições existentes (`device: Some`); criação manual livre de novas partições/redimensionamento arbitrário não tem paridade completa com o editor do Calamares. |
| PAR-OFFLINE | Instalação sem rede | P0 | Repetir uma instalação P0 (ex.: UEFI + ext4 + LUKS) com a interface de rede desligada/desconectada: squashfs lido da mídia, `apt-get` só local, nenhum download/consulta remota, conclusão e boot OK. | Origem padrão `/run/live/medium/live/filesystem.squashfs` ou `live_squashfs` detectado; ausência do squashfs deve gerar `Error` claro. |
| PAR-CANCEL-PRE | Cancelamento antes do commit | P0 | Cancelar na coleta de dados, no resumo ou antes da primeira escrita destrutiva: motor encerra, nenhum disco é alterado, UI volta ao estado seguro e permite nova tentativa. | `Cancel` via stdin (`UiMessage::Cancel`); não deixar processos/claims abertos. |
| PAR-CANCEL-POST | Cancelamento durante/após commit | P0 | Após iniciar a gravação de partição, o botão Cancelar fica desabilitado/aviso exibido; `Cancel` recebido só é atendido em pontos seguros (se houver) e nunca no meio de `wipefs`/mkfs; a UI informa que não há cancelamento seguro e mostra o andamento. | **Limitação conhecida:** não há rollback após o commit destrutivo; interromper no meio pode deixar o alvo parcial e exigir reinstalação. |
| PAR-ERROR | Falhas e mensagens de erro | P0 | Simular falhas (plano inválido, squashfs ausente, senha incorreta de LUKS, disco cheio/erro de ferramenta): motor emite `Error` com `step`, mensagem curta e detalhe, sai com código 1, UI mostra detalhe e botão copiar log; nunca emite `Finished` falso; log está em `/var/log/roseus-setup.log` (0600) e não contém senhas. | Não mascarar erro de ferramenta externa; `try_remove` silencioso do Calamares não deve ser copiado. |
| PAR-SEC-PRIVSEP | Privilégio mínimo, sem shell, segredos | P0 | UI sem root; `--probe` roda sem pkexec; instalação só via `pkexec /usr/libexec/roseus-setup-engine --stdio`; nenhuma senha em argv/ambiente/arquivo temporário/log; log root `0600`; chamadas a ferramentas sem `sh -c`/interpolação; plano revalidado no motor. | Revisão de código + inspeção de `/proc/<pid>/cmdline`, ambiente e log durante o teste. |
| PAR-SEC-SB-WARN | Aviso de Secure Boot na UI | P0 | Em UEFI com `secure_boot: true`, o resumo mostra aviso explícito de que o sistema instalado não tem suporte/teste com Secure Boot ligado, apontando para `docs/SECURE-BOOT.md`; o aviso não bloqueia instalação com Secure Boot desligado nem promete sucesso com ele ligado. | O ISO inicia assinado pela cadeia Debian; o instalado é a parte não garantida. |
| PAR-SEC-SB-INSTALLED | Boot instalado com Secure Boot ligado | P1 (limitação conhecida / não suportado) | Documentar e testar (quando houver hardware) que o caminho suportado é Secure Boot desligado; verificar que `shim-signed`/`grub-efi-amd64-signed` estão no alvo e que a documentação orienta o conserto/MOK manual. | **Não suportado na 0.7.1:** nenhum ISO foi inicializado em hardware real; MOK automatizado não é feito e chave privada não entra no ISO; `installEFIFallback` do Calamares copia GRUB, não shim. |
| PAR-SEC-MEMORY | Senhas em memória e descarte | P1 (limitação conhecida) | Minimizar cópias e tempo de vida das senhas no motor; nunca persistir; conferir que logs/erros não vazam segredos. | Rust `String` não garante zeroização; `zeroize` está fora das dependências congeladas. Não usar como justificativa para expor segredo em arquivo/temp. |
| PAR-SEC-WIPE | Apagamento do disco vs. limpeza lógica | P1 (limitação conhecida) | Confirmar que o resumo avisa que o disco será apagado/particionado e que o motor faz `wipefs`/nova tabela antes de formatar; testar que dados antigos não aparecem montados. | Não é apagamento seguro físico (ATA Secure Erase/sobrescrita completa): dados podem ser recuperáveis por forense. A UI não deve prometer "destruição segura". |

## Segurança e limitações conhecidas consolidadas

1. **LUKS + LVM simplificado:** um PV/VG/LV com criptografia de root; não há
   layouts LVM complexos, RAID ou múltiplos discos. LUKS2/TPM/clevis ficam fora
   de escopo; a compatibilidade com GRUB do Debian usa LUKS1.
2. **Particionamento manual:** trabalha com partições existentes
   (`device: Some`); criar/redimensionar livremente como o editor do Calamares
   é P1/fora do escopo inicial.
3. **Instalar ao lado de NTFS:** preserva e detecta a partição, mas encolher
   NTFS depende de `ntfsresize`/`ntfs-3g`, ausentes das dependências mínimas
   atuais. Sem a ferramenta, recusar o resize com aviso claro. BitLocker não é
   suportado.
4. **Secure Boot:** instalado com Secure Boot ligado não é suportado/testado;
   a UI avisa e a saída recomendada é desligar no firmware (ou MOK manual,
   documentado em `docs/SECURE-BOOT.md`). Nenhuma chave privada é embutida na
   ISO.
5. **Sem rollback após commit:** cancelar só é seguro antes de gravar
   partições; falha após `wipefs`/mkfs pode exigir reinstalação. Não há
   cancelamento no meio de operação destrutiva.
6. **Swap em btrfs/arquivo:** restrições de CoW/compressão e `resume`
   criptografado são P1; o caminho ext4/xfs é o caso P0.
7. **Senhas em memória:** não há promessa de zeroização de `String` Rust;
   apenas garantia de não persistir em argv/ambiente/arquivo/log.
8. **Apagamento físico:** `wipefs`/nova tabela/formatar não é sobrescrita
   segura do disco; não prometer destruição irrecoverável de dados.
9. **Escopo de hardware:** somente amd64; BIOS e UEFI x86_64 (sem UEFI 32
   bits). Validação em hardware real permanece necessária antes de declarar
   paridade de Secure Boot, suspensão e Wi-Fi.
