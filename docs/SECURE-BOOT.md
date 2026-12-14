# Secure Boot e MOK

Este documento explica o que o UEFI Secure Boot faz, por que o ISO da Roseus inicia
com ele ligado e o sistema instalado não, e como sair de cada situação — inclusive
da pior: a máquina que parou de dar boot depois que o Secure Boot foi ativado.

Estado atual (VERSION 0.5.1; branch `feat/instalador-roseus`): **Secure Boot no
sistema instalado não é suportado**. A ISO inicia com Secure Boot ligado porque usa
binários assinados pela Debian; o sistema que o instalador Roseus
(`roseus-setup`) instala não tem essa garantia. O caminho recomendado é desativar
o Secure Boot no firmware. O caminho avançado (chave própria inscrita em MOK)
funciona, mas é manual e por sua conta. O instalador não automatiza MOK: quando o
firmware é UEFI e o Secure Boot está ligado, o resumo mostra um aviso explícito
apontando para este documento. A seção final explica por que a distro não
automatiza isso.

Versões de referência (Debian 13 trixie): `shim-signed` 1.51~1+deb13u1+16.1-2~deb13u1,
`grub-efi-amd64-signed` 1+2.12+9+deb13u4, `grub-common`/`grub2-common` 2.12,
`mokutil` 0.7.2-1, `sbsigntool` 0.9.4-3.2+deb13u1.

## O que o Secure Boot verifica

O firmware guarda um banco de chaves na NVRAM. As duas que importam aqui:

- **db** (authorized signatures): quem o firmware aceita executar.
- **dbx** (forbidden signatures): o que ele recusa, mesmo que esteja no db.

Antes de executar qualquer binário PE/COFF do ESP, o firmware calcula o hash e
valida a assinatura embutida contra o db. Se não bater, o binário não roda — o
resultado típico é `Security Violation`, a máquina pular para a próxima entrada da
ordem de boot (o Windows, se existir) ou voltar ao menu do firmware.

O ponto que confunde: **o firmware só valida o primeiro binário**. Quem valida o
segundo (GRUB) e o terceiro (kernel) é o shim, com as chaves que ele carrega
embutidas. É por isso que uma distro não precisa que a Microsoft assine cada
kernel que publica.

## A cadeia de boot: shim → GRUB → kernel

No Debian 13, com Secure Boot ligado, a ordem é:

```
firmware (db da NVRAM)
  └─ shimx64.efi        assinado pela Microsoft; carrega embutida a CA da Debian
       └─ grubx64.efi   assinado pela Debian
            └─ vmlinuz   assinado pela Debian
                 └─ módulos (.ko) assinados pela Debian ou por uma chave sua (MOK)
```

Os arquivos, no sistema instalado:

| arquivo | vem do pacote | função |
| --- | --- | --- |
| `/usr/lib/shim/shimx64.efi.signed` | `shim-signed` | primeiro estágio; é o único que o firmware valida |
| `/usr/lib/shim/mmx64.efi.signed` | `shim-helpers-amd64-signed` | MokManager, a tela azul; vai para o ESP como `mmx64.efi` |
| `/usr/lib/shim/fbx64.efi.signed` | `shim-helpers-amd64-signed` | fallback; recria a entrada de boot se a NVRAM se perder |
| `/usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed` | `grub-efi-amd64-signed` | GRUB assinado, o do disco |
| `/usr/lib/grub/x86_64-efi-signed/gcdx64.efi.signed` | `grub-efi-amd64-signed` | GRUB assinado para mídia removível, o do ISO |

No ESP, a instalação em disco fica em `\EFI\debian\`: `shimx64.efi`,
`grubx64.efi`, `mmx64.efi`, `fbx64.efi`, `BOOTX64.CSV` e um `grub.cfg` curto que
só faz `configfile` para o `grub.cfg` real em `/boot/grub`.

Cada estágio valida o seguinte com as chaves que tem. O shim valida o GRUB contra
a CA da Debian embutida no binário dele. O GRUB, quando iniciado pelo shim, usa o
protocolo `shim_lock` para pedir ao shim que valide o kernel antes de carregá-lo —
é a origem do erro `shim_lock protocol not found` quando alguém troca o shim por um
GRUB "solto".

O `mokutil` não altera o db do firmware. Ele escreve uma requisição numa variável
UEFI (`MokNew`) que só o shim lê; a inscrição de fato acontece no próximo boot, na
tela azul. Essa separação é deliberada: malware rodando como root no Linux não
consegue inscrever uma chave sozinho, porque a confirmação exige alguém no console.

## Por que a ISO dá boot assinado e o sistema instalado não

O ISO e o sistema instalado usam caminhos diferentes, e é essa diferença que
explica tudo.

**A ISO.** `auto/config` pede `--bootloaders "syslinux,grub-efi"` e não mexe em
`--uefi-secure-boot`, então o `live-build` fica no padrão `auto`: ele instala
`shim-signed` e `grub-efi-amd64-signed` no chroot e, achando os dois binários
assinados, monta a imagem EFI com `shimx64.efi.signed` renomeado para
`/EFI/boot/bootx64.efi` e `gcdx64.efi.signed` como `/EFI/boot/grubx64.efi`
(scripts/build/binary_grub-efi do `live-build` 1:20250505+deb13u1). Verificado no
ISO 0.1.1 do projeto: o `sha256` de `EFI/boot/bootx64.efi` é idêntico ao de
`/usr/lib/shim/shimx64.efi.signed` do pacote, e o de `EFI/boot/grubx64.efi` é
idêntico ao de `gcdx64.efi.signed`. É literalmente a cadeia assinada da Debian,
byte por byte. Por isso qualquer máquina com Secure Boot ligado inicia o ISO.

**O sistema instalado.** O motor do `roseus-setup` (módulo `boot`) chama
`grub-install --target=x86_64-efi --efi-directory=/boot/efi
--bootloader-id=debian --recheck` e não confere o que foi gravado. O
`grub-install` do Debian tem um caminho assinado embutido, e ele é condicional:
só grava a cadeia com shim se encontrar
`/usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed` **no sistema de destino** (o
pacote `grub-efi-amd64-signed`). Não encontrando, cai no GRUB não assinado, que o
firmware recusa. E ele decide isso sem olhar o estado do firmware: o padrão da
compilação é `--uefi-secure-boot`, então a escolha depende só de o pacote assinado
estar instalado, não de o Secure Boot estar ligado naquela máquina.

Três consequências práticas:

1. A cadeia assinada só é gravada se `shim-signed` e `grub-efi-amd64-signed`
   estiverem presentes no alvo no momento da instalação. O `roseus-installer`
   declara os dois em `Depends`, então eles normalmente estão — mas o instalador
   não verifica o resultado, e nada no build testa um boot com Secure Boot ligado.
   **Não medimos esse caminho**: o `grub-install` do trixie não roda no host de
   build (o `libdevmapper` é mais antigo que o exigido), então o que está escrito
   aqui vem da leitura do código-fonte do `grub-install` 2.12 e do módulo `boot`
   do `roseus-setup-engine`, não de um boot observado.
2. O motor do `roseus-setup` também grava a cópia de fallback: após o
   `grub-install`, `install_efi_fallback` copia `\EFI\debian\grubx64.efi` para
   `\EFI\BOOT\BOOTX64.EFI`, não o shim. Esse é o caminho que o firmware usa quando
   a entrada da NVRAM se perde (BIOS atualizada, CMOS limpo, disco movido de
   máquina). Com Secure Boot ligado esse `BOOTX64.EFI` é recusado, porque o
   firmware não confia na chave da Debian — só o shim confia. É a origem do
   "funcionava e parou". Esse é o defeito concreto e reprodutível.
3. Nada disso foi testado em hardware real: o ROADMAP registra que nenhum ISO da
   Roseus foi inicializado até hoje. "Não suportado" aqui significa exatamente
   isso — não é uma promessa de que quebra, é a ausência de garantia.

O `--bootloader-id=debian` passado pelo motor do `roseus-setup` ao
`grub-install` não é homenagem: o `grubx64.efi` assinado pela Debian tem
`/EFI/debian` gravado dentro dele como prefixo. Instalar em `\EFI\roseus\` faria
o GRUB procurar o `grub.cfg` no lugar errado e cair num prompt `grub>` em vez do
menu. Quem instala em outro diretório precisa do GRUB próprio, assinado por conta
própria — ou seja, do caminho avançado abaixo. É por isso que a distro mantém o id
`debian` no ESP.

## Caminho recomendado: desativar o Secure Boot no firmware

Para a versão atual é isso. Não há ganho em brigar com MOK para instalar uma
distro cujo suporte a Secure Boot é uma promessa de roadmap; o instalador apenas
avisa quando o firmware está em UEFI com Secure Boot ligado.

1. Reinicie e entre no setup do firmware. A tecla varia por fabricante e não há
   padrão; as abaixo são as usuais (se nenhuma funcionar, procure "boot menu" ou
   "BIOS setup" no manual da placa):

   | fabricante | tecla | caminho típico no menu |
   | --- | --- | --- |
   | Dell | F2 | `Boot Configuration` → `Secure Boot` → `Secure Boot Enable: Disabled` |
   | Lenovo ThinkPad | F1 (ou Enter, depois F1) | `Security` → `Secure Boot` → `Secure Boot: Disabled` |
   | Lenovo IdeaPad | F2 | `Security` → `Secure Boot` → `Disabled` |
   | HP | F10 | `Security` → `Secure Boot Configuration` → desmarcar `Secure Boot` |
   | ASUS | F2 ou Del, depois F7 (Advanced) | `Boot` → `Secure Boot` → `OS Type: Other OS` |
   | Acer | F2 | `Security` → definir supervisor password → `Secure Boot: Disabled` |
   | MSI | Del | `Settings` → `Security` → `Secure Boot: Disabled` |
   | Gigabyte | Del | `Boot` → `Secure Boot` → `Disabled` |
   | Samsung | F2 | `Boot` → `Secure Boot: Off` |

2. Salve e reinicie (F10 na maioria). Se o menu tiver `Restore Factory Keys` ou
   `Install default Secure Boot keys`, não use agora: isso reescreve o db e pode
   piorar o estado antes de você ter o sistema instalado funcionando.

3. Instale normalmente. O sistema instalado inicia sem a cadeia assinada, porque
   o firmware não valida mais nada.

Dois detalhes que mordem:

- **Acer e alguns HP** só liberam o campo de Secure Boot depois que você define uma
  senha de supervisor. Definir a senha e esquecê-la é pior do que o problema
  original — anote.
- Se você **não consegue entrar no setup** (teclado USB não funciona no firmware,
  senha de supervisor desconhecida), o shim oferece uma saída por software:
  `sudo mokutil --disable-validation`, uma senha de 8 a 16 caracteres, reiniciar,
  e confirmar na tela azul em `Change Secure Boot state`. Isso só funciona se o
  shim já estiver iniciando — ou seja, em um sistema que ainda dá boot. Não é
  recuperação de máquina quebrada; é conveniência.

## Caminho avançado: chave própria e MOK

Serve para quem precisa de Secure Boot ligado com kernel ou módulo que a Debian não
assina — kernel compilado em casa, driver DKMS de terceiro. Entenda o limite antes
de começar: **o shim continua sendo o da Debian**, assinado pela Microsoft. Você não
substitui o primeiro estágio; você inscreve uma chave sua na lista que o shim
consulta (a MOK) e assina com ela o que vem depois do GRUB.

### 1. Gerar a chave

O Debian não traz o diretório `/var/lib/shim-signed/mok/` — esse caminho é do
Ubuntu. Ele é usado aqui porque metade dos tutoriais e alguns pacotes de terceiros
(empacotamento do VirtualBox, por exemplo) o procuram por ali; o próprio wiki do
Debian recomenda por compatibilidade. Se preferir o caminho nativo do Debian, o
DKMS já mantém `/var/lib/dkms/mok.key` e `/var/lib/dkms/mok.pub`, criados sozinho no
primeiro build de módulo (ou com `sudo dkms generate_mok`).

Para uma chave própria e explícita:

```sh
sudo install -d -m 700 /var/lib/shim-signed/mok
cd /var/lib/shim-signed/mok

sudo openssl req -new -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout MOK.priv -outform DER -out MOK.der \
  -subj "/CN=Roseus MOK $(hostname)/"

sudo openssl x509 -inform DER -in MOK.der -out MOK.pem
sudo chmod 600 MOK.priv MOK.der MOK.pem
```

Por que 2048 e por que `-nodes`: shim já congelou ao validar chaves RSA de 4096
(relatado no wiki do Debian), e a chave sem passphrase é o que permite ao `sign-file`
e ao DKMS assinarem módulos em tempo de build, sem ninguém digitar nada. O preço é
que `MOK.priv` passa a ser o segredo mais valioso da máquina: quem copiar aquela
chave assina qualquer coisa que a sua máquina aceita. Trate como a chave do
repositório APT — backup fora da máquina, e nunca no git.

### 2. Inscrever a chave (mokutil --import)

```sh
sudo mokutil --import /var/lib/shim-signed/mok/MOK.der
# pede uma senha de uso único, 8 a 16 caracteres, e a confirma
sudo mokutil --list-new     # confira que a requisição está pendente
```

`--import` só grava a requisição. Ela vale para o próximo boot e depois expira.

### 3. A tela azul do shim (MokManager)

Ao reiniciar, o shim vê a requisição pendente e para o boot para perguntar a um
humano. A sequência, na ordem em que aparece:

1. Tela azul, texto tipo `Press any key to perform MOK management`. Pressione uma
   tecla **rapidamente** — há um timeout de poucos segundos e, se ele passar, a
   requisição continua pendente e você repete o processo.
2. Menu `MOK management`: escolha **Enroll MOK**.
3. `Enroll MOK` → **View key 0** se quiser conferir a impressão digital do
   certificado antes de aceitar (compare com
   `openssl x509 -inform DER -in MOK.der -noout -fingerprint -sha256`).
4. **Continue** → **Yes**.
5. Digite a senha de uso único. É aqui que quase todo mundo erra: **cada caractere
   pedido deve ser seguido de Enter**, não digite a senha inteira de uma vez.
6. **Reboot**.

Depois disso, `sudo mokutil --test-key /var/lib/shim-signed/mok/MOK.der` responde
`... is already enrolled`, e `mokutil --list-enrolled` mostra a chave.

Se o kernel recusar a chave ou a tela azul aparecer dizendo que a assinatura não
confere, o primeiro suspeito é o formato: `--import` exige **DER**, não PEM. Use
sempre o `MOK.der`.

### 4. Assinar o kernel

Kernel do Debian **não precisa de nada disso**: ele já vem assinado pela Debian e o
shim confia. Assinar à mão só faz sentido para kernel compilado em casa.

```sh
sudo apt install sbsigntool

VERSION="$(uname -r)"
sudo sbsign --key /var/lib/shim-signed/mok/MOK.priv \
            --cert /var/lib/shim-signed/mok/MOK.pem \
            "/boot/vmlinuz-$VERSION" \
            --output "/boot/vmlinuz-$VERSION.signed"
sudo mv "/boot/vmlinuz-$VERSION.signed" "/boot/vmlinuz-$VERSION"
```

O `--output` explícito serve para deixar o kernel original intacto até você conferir que
o assinado está bom: o padrão do `sbsign` é gravar `<arquivo>.signed` ao lado, então
sem `--output` o resultado é `/boot/vmlinuz-<versão>.signed` — mesmo efeito, nome
diferente. O que importa é não deixar dois kernels com o mesmo nome no `/boot`: o
`grub-mkconfig` gera uma entrada por `vmlinuz-*`, e um `.signed` sobrando vira uma
entrada duplicada apontando para um arquivo sem `initrd` correspondente.

Assinatura de kernel se perde a cada `make install` ou atualização. Se você
compila kernel com frequência, isso vira um hook de `kernel-install`/`postinst` —
não há como o pacote fazer isso por você, porque a chave é sua.

### 5. Assinar módulos

O kernel do Debian é compilado com `CONFIG_MODULE_SIG=y` mas **sem**
`CONFIG_MODULE_SIG_FORCE`, então módulo sem assinatura ainda carrega; o que muda é
que o kernel fica *tainted* e o lockdown registra a violação. Quem exige assinatura
é você, ao ligar `module.sig_enforce=1` — ou o DKMS, que já assina por padrão.

O binário do `sign-file` no Debian fica no `linux-kbuild`, não nos headers:

```sh
SIGN_FILE="$(ls -d /usr/lib/linux-kbuild-*/scripts/sign-file | tail -1)"
echo "$SIGN_FILE"     # /usr/lib/linux-kbuild-6.12.xxx+deb13/scripts/sign-file
```

Assinar um módulo (exemplo: o `vboxdrv` do VirtualBox, que fica em `misc/`):

```sh
MODULES_DIR="/lib/modules/$(uname -r)"

sudo "$SIGN_FILE" sha256 \
  /var/lib/shim-signed/mok/MOK.priv \
  /var/lib/shim-signed/mok/MOK.der \
  "$MODULES_DIR/misc/vboxdrv.ko"
```

E todos os módulos de um diretório (é onde o DKMS instala os dele):

```sh
cd "$MODULES_DIR/updates/dkms"
find . -name '*.ko' | while read -r m; do
  sudo "$SIGN_FILE" sha256 \
    /var/lib/shim-signed/mok/MOK.priv \
    /var/lib/shim-signed/mok/MOK.der "$m" || break
done
```

Se o módulo é necessário para o boot (storage, teclado), regenere o initramfs
depois — assinar o `.ko` em `/lib/modules` não atualiza a cópia que está dentro
dele:

```sh
sudo update-initramfs -u -k all
```

Conferir se o módulo está assinado, e por quem:

```sh
modinfo vboxdrv | grep -E 'signer|sig_key|sig_hashalgo'
```

Para o DKMS assinar sozinho com a sua chave, em vez da dele:

```sh
sudo tee /etc/dkms/framework.conf.d/roseus-mok.conf >/dev/null <<'EOF'
mok_signing_key="/var/lib/shim-signed/mok/MOK.priv"
mok_certificate="/var/lib/shim-signed/mok/MOK.der"
EOF
```

(`framework.conf.d/*.conf` é lido depois de `framework.conf` pelo DKMS 3.2.2 do
trixie; editar o arquivo principal funciona, mas a atualização do pacote pede
merge e você perde a edição.)

## Consertar um sistema que já está instalado

Se o Secure Boot foi ligado depois da instalação e a máquina agora cai em
`Security Violation`, no menu do firmware ou num prompt `grub>`:

1. **Desligue o Secure Boot** (§ caminho recomendado) e entre no sistema. Sem isso
   não há como consertar nada — o sistema não inicia para receber o conserto.
2. Reinstale a cadeia assinada e regrave o ESP:

   ```sh
   sudo apt install --reinstall shim-signed grub-efi-amd64-signed
   sudo grub-install --target=x86_64-efi --efi-directory=/boot/efi \
        --bootloader-id=debian --recheck
   sudo update-grub
   ```

   `--bootloader-id=debian` é obrigatório, pelo motivo da seção anterior: o
   `grubx64.efi` assinado tem `/EFI/debian` no prefixo.

3. Confira o que foi gravado e qual entrada aponta para o shim:

   ```sh
   sudo efibootmgr -v
   sudo ls -l /boot/efi/EFI/debian/
   ```

   A entrada boa é a que termina em `\EFI\debian\shimx64.efi`. Se existir uma
   entrada antiga apontando para `\EFI\debian\grubx64.efi` ou para
   `\EFI\BOOT\BOOTX64.EFI`, ela vai falhar com Secure Boot ligado.

4. Só se não houver nenhuma entrada apontando para o shim, crie uma (ajuste `-d` e
   `-p` para o seu disco e a sua partição EFI — `findmnt -no SOURCE /boot/efi`
   mostra a partição):

   ```sh
   sudo efibootmgr -c -d /dev/nvme0n1 -p 1 -L "Roseus" \
        -l '\EFI\debian\shimx64.efi'
   ```

5. Cinto e suspensório para o caso de a NVRAM ser apagada de novo: o caminho de
   fallback tem de apontar para o **shim**, não para o GRUB — é o bug do
   `installEFIFallback` descrito acima.

   ```sh
   sudo cp /boot/efi/EFI/debian/shimx64.efi /boot/efi/EFI/BOOT/BOOTX64.EFI
   sudo cp /boot/efi/EFI/debian/mmx64.efi  /boot/efi/EFI/BOOT/mmx64.efi
   sudo cp /boot/efi/EFI/debian/grubx64.efi /boot/efi/EFI/BOOT/grubx64.efi
   ```

   Se depois disso o boot parar em `grub>`, o GRUB achou o binário mas não o
   `grub.cfg`. Na emergência, dentro do prompt:

   ```
   grub> configfile $cmdpath/grub.cfg
   ```

   Isso inicia o menu desta vez; o conserto de verdade é refazer o passo 2, que
   regrava o `grub.cfg` curto em `\EFI\debian\`.

## Como verificar

```sh
# o firmware está com Secure Boot ligado? (leitura direta do estado)
sudo mokutil --sb-state
# SecureBoot enabled   |   SecureBoot disabled

# o sistema iniciou pela cadeia assinada? o kernel registra lockdown quando sim
dmesg | grep -i -E 'secure boot|lockdown'
# Kernel is locked down from EFI Secure Boot mode; see man kernel_lockdown.7

cat /sys/kernel/security/lockdown
# [integrity] confidentiality none       <- integrity = Secure Boot ativo

# quais entradas de boot existem e para onde apontam
sudo efibootmgr -v
# Boot0001* Roseus  HD(1,GPT,...)/File(\EFI\debian\shimx64.efi)

# o que está no ESP
sudo ls -l /boot/efi/EFI/debian/

# visão do systemd (funciona com GRUB; lê as mesmas variáveis)
# NÃO vem na imagem: bootctl está em systemd-boot-tools, que a Roseus não instala.
sudo apt install systemd-boot-tools
bootctl status
# System:
#   Firmware: UEFI ...
#   Secure Boot: enabled

# quais chaves o shim conhece
sudo mokutil --list-enrolled
sudo mokutil --test-key /var/lib/shim-signed/mok/MOK.der

# o firmware confia na CA que assinou o shim?
sudo mokutil --db | grep -i -E 'microsoft|debian'
```

`bootctl` é o único destes que não está na imagem: ele faz parte do pacote
`systemd-boot-tools`, não do `systemd`, e a Roseus usa GRUB. `mokutil` e
`efibootmgr` estão em `Depends` do `roseus-installer` e sempre existem.

`mokutil --sb-state` responde o que o *firmware* diz. Ele não prova que a cadeia
está íntegra, e um sistema comprometido pode mentir. Para o diagnóstico de "por que
não boota", o que vale é `efibootmgr -v` mais o conteúdo do ESP.

## Limitações e armadilhas

- **Perder a chave privada não trava o que já está assinado** — os binários
  continuam válidos e a máquina continua iniciando. O que você perde é a
  capacidade de assinar qualquer coisa nova: o próximo kernel compilado em casa,
  o próximo módulo DKMS. Chega um momento em que não dá mais para atualizar, e a
  saída é desligar o Secure Boot ou inscrever uma chave nova (o MokManager ainda
  abre, porque o shim é da Debian e continua confiável).
- **MOK é por máquina, não por disco.** A chave mora na NVRAM do firmware. Mover o
  disco para outro computador, trocar a placa-mãe ou limpar a CMOS apaga a
  inscrição: o sistema deixa de iniciar com Secure Boot ligado, mesmo com todos os
  arquivos no lugar. Nesse caso, `MOK.der` de backup + `mokutil --import` de novo.
- **`mokutil --import` não é idempotente de graça.** Inscrição pendente expira no
  boot seguinte se você não confirmar na tela azul, e reimportar a mesma chave sem
  necessidade cria requisições duplicadas. `mokutil --list-new` antes, sempre.
- **Atualização do shim pode invalidar tudo.** O shim é o único elo assinado por
  terceiro. Quando a Debian passa a assinar com outra CA (a rolagem para
  `Windows UEFI CA 2023` está em andamento) ou quando uma versão antiga entra no
  dbx por vulnerabilidade, o `shimx64.efi` que estava no ESP deixa de ser aceito.
  Sintoma: a máquina parava de bootar do nada, depois de um `apt upgrade`. O
  conserto é reinstalar `shim-signed` e regravar o ESP — com Secure Boot desligado.
  Em firmware que só tem `Windows UEFI CA 2023` no db e não tem
  `Microsoft Corporation UEFI CA 2011`, o shim atual simplesmente não é confiável;
  `sudo mokutil --db | grep -i 'UEFI CA'` mostra o que há.
- **NVIDIA e DKMS.** Driver proprietário é módulo fora da árvore: o DKMS compila na
  sua máquina e assina com a chave dele (`/var/lib/dkms/mok.key`), que **não** é a
  chave da Debian — logo, não está inscrita em MOK até você inscrever. Enquanto
  `CONFIG_MODULE_SIG_FORCE` está desligado, o módulo carrega e o kernel fica
  tainted; no dia em que alguém liga `module.sig_enforce=1`, ele para de carregar.
  O caminho é `sudo mokutil --import /var/lib/dkms/mok.pub` antes do primeiro build
  com Secure Boot ligado, ou apontar o DKMS para a sua chave (§ assinar módulos).
  O `nvidia-driver` do repositório não-livre da Debian não muda isso: o módulo que
  aparece em `/lib/modules` foi compilado na sua máquina.
- **Hibernação.** O kernel do Debian tem `CONFIG_HIBERNATION=y` e
  `CONFIG_LOCK_DOWN_IN_EFI_SECURE_BOOT=y`; com Secure Boot ele entra em lockdown
  modo `integrity`, que fecha `/dev/mem`, `kexec` de imagem não assinada e
  `kprobes`, mas **não** bloqueia hibernar. O problema é outro: a imagem de
  hibernação não é assinada nem verificada no resume, então ela é exatamente o
  buraco que o Secure Boot não cobre — quem consegue escrever no swap consegue
  injetar estado no kernel que volta. Se você ligou o Secure Boot por segurança e
  hiberna, saiba que está confiando em algo fora da cadeia. O caminho sem surpresa
  é Secure Boot desligado, ou não hibernar.
- **O caminho de fallback que o motor do `roseus-setup` grava está errado para
  Secure Boot.** `\EFI\BOOT\BOOTX64.EFI` recebe o GRUB
  (`\EFI\debian\grubx64.efi`), não o shim. Enquanto a entrada da NVRAM existir,
  ninguém nota; no dia em que ela se perde (atualização de BIOS, disco movido,
  CMOS limpo), o firmware recusa o fallback. O conserto está na seção anterior.
- **LUKS2/Argon2 e o GRUB assinado.** O GRUB 2.12 sabe ler LUKS2 com PBKDF2 e
  Argon2 (módulos `luks2` e `argon2`), mas quem manda no boot com Secure Boot é a
  imagem de GRUB que a Debian assinou, com a lista de módulos que ela escolheu —
  não a que você tem em `/usr/lib/grub/x86_64-efi/`. Se o `/boot` criptografado usar
  Argon2 e a imagem assinada não trouxer o módulo, o GRUB não abre a partição e o
  boot para antes do kernel. A distro usa LUKS1 (`cryptsetup luksFormat --type
  luks1` no motor do `roseus-setup`) porque é a combinação que o instalador do
  Debian testa. Para conferir o que existe no seu
  sistema: `ls /usr/lib/grub/x86_64-efi/luks2.mod /usr/lib/grub/x86_64-efi/argon2.mod`.
  Não é um problema de Secure Boot, mas aparece junto quando alguém liga os dois.
- **O Secure Boot não protege o que você acha que protege.** Ele garante que o
  primeiro estágio é o que a Microsoft/Debian assinaram. Não impede rootkit em
  módulo assinado com CVE, não valida o initramfs e não substitui dm-verity. É
  cadeia de boot, não integridade do sistema em execução.

## Por que o instalador documenta e não automatiza

Seria possível fazer o instalador gerar um par de chaves, assinar o kernel e
inscrever a chave via MOK durante a instalação. Isso exigiria que o build carregasse
uma chave privada — a mesma chave em todo ISO publicado. Quem tem o ISO tem a
chave; qualquer pessoa passa a poder assinar um kernel que a sua máquina aceita, e
a distro não tem como revogar sem uma atualização de shim. Um passo manual que o
usuário faz na própria máquina, com a própria chave, é mais seguro do que uma
automação que distribui segredo.

É o mesmo raciocínio de "A publicação é manual, de propósito", em
[ARCHITECTURE.md](ARCHITECTURE.md#a-publicação-é-manual-de-propósito): a chave
privada não vai para o CI, e o que exige sigilo fica na máquina do mantenedor.

Automatizar direito significaria: uma chave por instalação, gerada no primeiro boot,
inscrita com confirmação no console, e um hook que reassina kernel e módulos a cada
atualização. É trabalho de release própria, não de documentação — e enquanto não
houver teste de boot com Secure Boot ligado na matriz de QA, seria automação sem
verificação. Por isso o instalador entrega o guia, o caminho recomendado e a
recuperação; o suporte de verdade continua no roadmap.
