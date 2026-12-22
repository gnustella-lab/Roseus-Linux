# Pacotes do sistema

`scripts/build-system-debs.sh` monta estes pacotes, quase todos a partir de
`overlay/includes.chroot/`, que continua sendo a única fonte:

| Pacote | Conteúdo |
|---|---|
| `roseus-archive-keyring` | chaves dos repositórios (`roseus.asc` e `helium.asc`, aqui mesmo) |
| `roseus-theme` | tema GTK/Cinnamon, ícones, fundos e tela de abertura |
| `roseus-island` | applet da ilha de notificações |
| `roseus-settings` | dconf, `/etc`, `os-release`, atualizações automáticas |

Sem eles, uma correção de tema ou de configuração só chegaria a quem
reinstalasse: `includes.chroot` é copiado uma vez, na criação da imagem.

O `auto/config` retira de `config/includes.chroot` tudo o que um `.deb` já
traz, então a imagem recebe os arquivos pelo mesmo caminho que uma máquina
instalada: pelo `apt`.

Cada diretório tem `files` (caminhos do overlay, relativos à raiz do sistema),
`control` e, quando preciso, os scripts do mantenedor.
`roseus-settings/legacy.md5` lista versões antigas dos arquivos de `/etc` que a
própria distro gravou; o `preinst` as retira antes da primeira instalação para
o dpkg não perguntar sobre arquivos que a pessoa nunca editou.
