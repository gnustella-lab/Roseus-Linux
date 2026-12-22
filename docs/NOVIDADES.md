# Novidades do Roseus Linux

O que muda para quem usa a distro. Para o registro técnico completo, veja o
[CHANGELOG](https://github.com/gnustella-lab/Roseus-Linux/blob/main/CHANGELOG.md).

## 0.8.0 — 22 de dezembro de 2026

**Em uma frase:** a Roseus ficou pronta para o uso diário: se uma atualização der errado, você volta ao sistema de antes.

- **Roseus Voltar:** o sistema é guardado antes de cada atualização. Dá para voltar por um aplicativo ou pelo menu do GRUB, mesmo quando a área de trabalho não abre. Seus arquivos não mudam.
- O instalador pode ficar **ao lado do Windows** ou de outro Linux, sem apagar nada.
- Dá para **hibernar**. Com o disco cifrado, a memória gravada também fica cifrada. Não funciona com o Secure Boot ligado.
- **Roseus Ambiente:** cada projeto de programação pode ter o próprio Node, Python, Rust ou Go, isolado das suas chaves e documentos.
- O **driver da NVIDIA** é instalado com um botão em Boas-vindas > Drivers.
- Computador muito novo, com Wi-Fi ou vídeo que não funcionam? No mesmo lugar há um botão que instala um **suporte mais recente a placas novas**, e outro para voltar atrás.
- A ilha avisa quando falta reiniciar para uma atualização valer.
- O instalador aceita o **Secure Boot** ligado: não precisa mais desativar.
- Atualizações de segurança chegam sozinhas, o firewall vem ligado e o fone Bluetooth volta a ter som.
- A ilha mostra a música que está tocando: clique do meio pausa, a roda troca de faixa.
- A ilha também mostra quanto falta para uma **instalação pela loja** terminar.
- Prefere **tela clara**? Escolha em Configurações > Temas. O painel e o menu continuam escuros.
- Há uma **ISO essencial**, menor, para quem não programa.
- Tema, ilha e ajustes agora são atualizados junto com o sistema.

**Quem já usa a 0.7.1:** a atualização normal traz tudo isso, menos a troca do programa de som, que corrige o fone Bluetooth e é um passo a mais, explicado no README. O firewall não é ligado sozinho em quem já instalou, e voltar a um ponto anterior só funciona em instalações feitas com a opção btrfs.

## 0.7.1 — 16 de dezembro de 2026

**Em uma frase:** o instalador agora prepara o disco com segurança mesmo quando alguma partição ainda está em uso.

- Ao escolher apagar o disco inteiro, o instalador desmonta e desativa o que ainda estiver usando o disco antes de gravar — inclusive uma partição aberta automaticamente na sessão ao vivo.
- Se outro programa ou uma montagem sobreposta impedir a preparação, ele para antes de alterar o disco e mostra o que está bloqueando.
- Depois de apagar, criar ou redimensionar partições, o instalador confere se o sistema passou a enxergar exatamente a nova organização antes de continuar.

## 0.7.0 — 14 de dezembro de 2026

**Em uma frase:** o Roseus ganhou memória comprimida, apps menores e menos serviços de espera atrapalhando o boot.

- O menu de escolha do sistema aparece por 1 segundo, a tela de início não espera mais pela rede e serviços que só atrasavam a partida ficam desligados.
- A memória pode usar uma área comprimida como apoio; o ganho depende da carga e deve ser medido em cada máquina.
- O aplicativo de Boas-vindas não lê mais o hardware escondido ao abrir; essa leitura só acontece quando você entra na tela de Drivers.
- O instalador copia o sistema usando vários núcleos ao mesmo tempo, e o Monitor do Sistema e o Uso de Disco ganharam programas menores.
- Os registros do sistema ficam comprimidos e limitados para não ocupar disco sem parar.
- O projeto ganhou uma ferramenta de medição, `scripts/benchmark.sh`, para comparar o antes e o depois dentro da sessão Roseus.

## 0.6.0 — 14 de dezembro de 2026

**Em uma frase:** a Roseus agora tem um instalador próprio, com a cara do sistema, que funciona sem internet.

- O Roseus ganha um instalador próprio, com a mesma aparência do sistema e
  telas em português e inglês, sem precisar de internet para instalar.
- O instalador novo cuida de escolher o disco, o idioma e a conta, avisa com
  clareza o que será apagado e permite criptografar o disco ou escolher outro
  formato de arquivos.
- O instalador antigo sai de cena. No lugar dele entra um programa da própria
  Roseus, que também remove do sistema instalado os restos da sessão de teste e
  deixa as boas-vindas fora da abertura automática.

## 0.5.1 — 14 de dezembro de 2026

**Em uma frase:** o visual da Roseus agora é o mesmo em todo lugar — no sistema, no instalador e no terminal.

### O que você vai notar
- As janelas seguem o mesmo desenho do começo ao fim: bordas em cinza neutro, azul no que está selecionado e nos links, e erro, aviso e confirmação cada um com a sua cor.
- O laranja que sobrava em alguns cantos virou o rosa da marca, inclusive nas telas do instalador.
- O terminal já abre com o perfil Roseus: as cores da distro e a fonte JetBrains Mono, sem precisar escolher nada.

## 0.5.0 — 13 de dezembro de 2026

**Em uma frase:** o sino no alto da tela vira uma ilha que mostra as notificações.

### O que você vai notar
- O sino no alto da tela cresce quando chega uma notificação e mostra o que aconteceu, com os botões da própria notificação.
- Várias notificações ficam numa fila com setas; as urgentes não somem sozinhas.
- Use **Shift + Super + N** para navegar na ilha pelo teclado. **Super + N** abre o histórico e **Shift + Super + C** limpa tudo.

## 0.4.0 — 12 de dezembro de 2026

**Em uma frase:** o Boas-vindas, a Calculadora e o Monitor do Sistema ganharam novas interfaces e o visual rosa da Roseus.

### O que você vai notar
- Veja as informações do computador e encontre os primeiros passos na tela de boas-vindas.
- Reaproveite cálculos anteriores pelo histórico. A nova calculadora usa precisão de 64 bits e não inclui todos os modos especializados da antiga.
- Acompanhe o uso do processador e da memória ao longo do tempo e procure programas pelo nome.
- Abra as notificações com Super + N ou pelo sino no alto da tela.

## 0.3.4 — 8 de dezembro de 2026

**Em uma frase:** você ganha o Uso de Disco, um programa da Roseus que mostra o que está ocupando espaço na sua máquina, pasta por pasta.

### O que você vai notar
- O Uso de Disco mostra quanto está ocupado em cada disco ligado ao computador, de forma fácil de comparar.
- Escolhendo uma pasta, ele lista as pastas e os arquivos que mais ocupam espaço dentro dela, até quatro níveis abaixo.
- Uma varredura demorada pode ser interrompida a qualquer momento, sem fechar o programa e sem esperar até o fim.
- A janela continua respondendo enquanto ele procura: dá para mexer nela, rolar a lista e cancelar sem travar.
- As contas batem com as do sistema. Um mesmo arquivo não é contado duas vezes, então o total que você vê é o espaço que você realmente vai liberar.
- Ele entra no lugar do analisador de disco antigo: não ficam dois programas abrindo janelas diferentes para a mesma tarefa.
- Pastas que ele não tem permissão de ler são puladas e o restante é somado normalmente. Ele não para no meio por causa disso.

### Para quem gosta de detalhes
- Atalhos para pastas são contados como atalho, não seguidos: um atalho apontando para o disco inteiro não vira uma varredura sem fim.
- É o segundo utilitário próprio da distro, junto com o monitor do sistema. A montagem automática agora compila os três programas da Roseus antes de conferir a imagem, e a conferência passa a cobrar a troca do programa antigo pelo novo em cada caso.

## 0.3.3 — 8 de dezembro de 2026

**Em uma frase:** você ganha um monitor do sistema feito pela Roseus, que mostra numa janela só o que está pesando na sua máquina.

### O que você vai notar
- O Monitor do Sistema abre com o desenho da Roseus e mostra, de uma vez, o uso do processador, da memória, do espaço em disco e a lista dos programas que mais consomem naquele momento.
- Ele se atualiza sozinho a cada dois segundos. Você não precisa clicar em nada para o número mudar.
- O monitor antigo saiu de cena. Não ficam duas janelas diferentes para a mesma tarefa.

### Para quem gosta de detalhes
- É o primeiro utilitário da distro escrito em Rust. Antes dele, só a janela de boas-vindas era programa próprio.
- Os comandos básicos do sistema — copiar, mover e apagar arquivos — continuam os mesmos do Debian. A troca pela versão alternativa foi estudada e descartada: na versão disponível hoje há falhas de segurança conhecidas nesses comandos, inclusive uma que permite apagar o sistema inteiro por um link de pasta preparado antes.

## 0.3.2 — 7 de dezembro de 2026

**Em uma frase:** nada muda no que você vê — esta versão só ensina o processo de montagem da imagem a conferir sozinho se os ícones novos entraram.

### Sem mudanças visíveis
- Os programas e a aparência são exatamente os mesmos da 0.3.1.
- O que muda fica por dentro: a montagem da imagem passa a reprovar sozinha se o tema de ícones não chegar até o arquivo final, em vez de depender de alguém conferir depois.

## 0.3.1 — 7 de dezembro de 2026

**Em uma frase:** pastas, discos, avisos e menus ganham ícones novos, desenhados para combinar com o rosa da Roseus.

### O que você vai notar
- Os ícones que você mais vê — pastas, unidades, avisos, sessão e as categorias do menu — têm desenho novo, mais limpo e nítido.
- O traço dos desenhos usa o rosa da distro e continua legível no painel escuro: os símbolos se ajustam sozinhos à cor do fundo.
- Nada muda nos seus arquivos, nos programas que você já usa nem no lugar onde as coisas ficam.

### Para quem gosta de detalhes
- Os desenhos vêm de um conjunto aberto, com licença que permite usar e modificar. O crédito aos autores está guardado junto com os arquivos originais.
- Nenhuma tela do sistema exibe a origem dos desenhos: o tema aparece como "Roseus" em todos os lugares.

## 0.3.0 — 7 de dezembro de 2026

**Em uma frase:** a Roseus deixa de ser só um conjunto de programas com nome novo e passa a ter cara própria, boas-vindas na primeira inicialização e loja de aplicativos pronta.

### O que você vai notar
- Ao iniciar pelo pendrive aparece a janela "Boas-vindas à Roseus", com cinco áreas: Início, Drivers, Aplicativos, Atalhos e Sobre. Ela diz o que já está instalado, o que falta de driver e onde ficam os atalhos.
- Essa janela não pede a sua senha ao abrir. A senha só é pedida se você mesmo clicar para instalar ou resolver alguma coisa.
- Ela aparece uma vez, no pendrive. No sistema já instalado não abre sozinha: fica no menu, para quando você quiser consultar.
- A distro ganhou visual próprio: janelas, menus, botões e ícones no rosa da Roseus, iguais no sistema inteiro.
- A loja de aplicativos já vem instalada, com o catálogo do Flathub pronto. Dá para instalar programas que não estão nos repositórios oficiais sem configurar nada antes.
- O botão "Aplicativos" das boas-vindas abre a loja que o sistema já tem, em vez de uma lista própria que ficaria desatualizada.
- O instalador passa a mostrar telas de verdade da Roseus enquanto você instala: o desktop, o menu, a janela de boas-vindas, os temas e o gerenciador de arquivos.

### Para quem gosta de detalhes
- O catálogo do Flathub fica configurado para o sistema inteiro, não por usuário. Assim a loja já abre com ele na primeira vez, sem depender de login.
- Sobre inicialização segura: o pendrive inicia com ela ligada, o sistema instalado no disco não. Se o seu computador exige, o recomendado continua sendo desligá-la na configuração do computador antes de instalar; o passo a passo, com a alternativa avançada, está na documentação da distro.
- Esta versão foi conferida arquivo por arquivo e pelo verificador do projeto. O teste de inicialização em máquina virtual ficou para a próxima.

## 0.2.0 — 6 de dezembro de 2026

**Em uma frase:** os programas da Roseus passam a se instalar e se atualizar pelo próprio gerenciador do sistema, com conferência de origem antes de qualquer coisa entrar.

### O que você vai notar
- Os programas da Roseus agora vêm por um canal de atualização próprio, já configurado na imagem e no sistema instalado. Você não precisa cadastrar nada à mão.
- Eles vêm em três conjuntos prontos: área de trabalho completa, ferramentas de desenvolvimento e instalador.
- Antes de instalar, o sistema confere se o pacote veio mesmo da Roseus e se chegou inteiro. Se não estiver tudo certo, ele recusa.

### Para quem gosta de detalhes
- A conferência usa uma assinatura digital: só entra o que foi assinado com a chave da distro.
- A publicação do canal é feita à mão pelo mantenedor, numa máquina que tem essa chave. O processo automático do GitHub não tem a chave e por isso não publica nada sozinho.

## 0.1.2 — 6 de dezembro de 2026

**Em uma frase:** o programa de email da Roseus passa a ser o Flectar Mail, no lugar do Thunderbird.

### O que você vai notar
- O Flectar Mail abre no lugar do Thunderbird: janela própria, sem motor de navegador embutido.
- Clicar num endereço de email em qualquer programa abre o Flectar Mail.
- O atalho de calendário do menu deixou de apontar para um programa que nem estava instalado — agora ele abre o Flectar Mail.
- O Thunderbird não vem mais instalado.

### Para quem gosta de detalhes
- O Flectar Mail não está nos repositórios do Debian: vai junto com a imagem, pelo mesmo caminho da calculadora da Roseus.

## 0.1.1 — 5 de dezembro de 2026

**Em uma frase:** a Roseus passa a vir com calculadora, e as versões passam a ser construídas e publicadas automaticamente.

### O que você vai notar
- A calculadora padrão agora é a Roseus Calculator: ela abre pelo atalho do teclado e aparece nos favoritos do menu.
- A 0.1.0 saía sem calculadora nenhuma. Esta versão corrige isso.
- As versões passam a ser construídas e publicadas sozinhas, sem ninguém montar a imagem na mão.
- O arquivo da imagem é publicado em partes, porque o GitHub não aceita um arquivo desse tamanho de uma vez. Você baixa todas as partes e junta.

### Para quem gosta de detalhes
- A Roseus Calculator se apresenta ao sistema como a calculadora padrão, então programas que procuram a calculadora antiga continuam encontrando uma.

## 0.1.0 — 3 de dezembro de 2026

**Em uma frase:** a primeira versão da Roseus: Debian 13 com a área de trabalho Cinnamon, em português e pronta para usar depois de instalar.

### O que você vai notar
- Base Debian 13, com a área de trabalho Cinnamon e a identidade visual da Roseus.
- Tudo em português do Brasil, com teclado ABNT2 e horário de São Paulo já configurados. Você não precisa ajustar nada disso na mão.
- O navegador é o Helium, já instalado.
- Para o dia a dia vêm o LibreOffice, o VLC, um leitor de vídeo mais leve e o programa de email Thunderbird.
- O instalador permite criptografar o disco, escolher formatos como LVM e btrfs e apagar os programas do modo de teste do sistema instalado.
- Para quem programa vêm Python, Node.js, Go, Java, Docker, Podman, QEMU e máquinas virtuais, além dos compiladores.
- A imagem inicia tanto em computadores antigos quanto nos novos, e o pendrive funciona com a inicialização segura ligada.

### Para quem gosta de detalhes
- Vão junto os arquivos de apoio para aparelhos de rede e vídeo que dependem de componentes fechados, e as correções de processador da Intel e da AMD.
