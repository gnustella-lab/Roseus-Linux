# Evidências — instalador Roseus (`roseus-setup`)

Artefatos de QA da Onda 0–3 (contrato em `docs/setup/CONTRACT.md`, matriz de
testes em `docs/setup/QA.md`). Guardar aqui apenas os artefatos finais:
screenshots, logs e resumos de comando. Nada de senhas, `.qcow2`, ISOs ou
imagens grandes.

## Estrutura de pastas

```text
docs/evidencias/setup/
├── README.md
├── checks/
│   └── setup-check.log                # saída de ./scripts/checks/setup.sh
├── unit/
│   ├── cargo-test.log                 # cargo test --release --workspace
│   └── i18n-keys.log                  # paridade pt_BR/en_US (se aplicável)
├── loop/
│   ├── L-01-erase-bios-ext4.log
│   ├── L-06-luks2.log
│   └── L-15-limpeza.log
├── qemu-bios/
│   ├── boot-live.png
│   ├── instalacao.png
│   ├── Fim.png
│   └── sessao.log                     # comandos QEMU + log do motor
├── qemu-uefi/
│   ├── boot-live-uefi.png
│   ├── Resumo-secureboot.png
│   └── sessao.log
├── visual/
│   └── <resolucao>/<tema>/<idioma>/   # ex.: 1024x600/dark/pt_BR/
│       ├── 01-boas-vindas.png
│       ├── 02-idioma.png
│       ├── 03-disco.png
│       ├── 04-opcoes.png
│       ├── 05-conta.png
│       ├── 06-resumo.png
│       ├── 07-instalacao.png
│       ├── 08-fim.png
│       └── 09-erro.png
├── a11y/
│   ├── teclado.txt                    # passos e resultado
│   ├── orca.txt
│   └── contraste.png
├── security/
│   ├── S-01-pkexec.txt
│   ├── S-02-ps-ambiente.txt           # prova de ausência de senha
│   ├── S-03-permissoes-log.txt
│   └── S-04-checks.log
└── failures/
    ├── F-02-squashfs-ausente.png
    ├── F-03-espaco-insuficiente.png
    └── F-05-grub-falha.png
```

A matriz visual cobre 4 resoluções (`1024x600`, `1280x800`, `1366x768`,
`1920x1080`), 2 temas (`light`, `dark`) e 2 idiomas (`pt_BR`, `en_US`):
16 pastas folha, cada uma com as telas do fluxo.

## O que capturar em cada pasta

### `checks/`
- Saída completa e exit code de `./scripts/checks/setup.sh` na branch/commit
  avaliado; `git rev-parse HEAD` no topo do log.
- Saída de `bash -n scripts/checks/setup.sh` e `bash -n scripts/build-setup-deb.sh`.

### `unit/`
- Log de `cargo test --release --workspace` (resumo por crate, sem truncar
  falhas; se tudo passar, incluir a contagem total).
- Qualquer teste ignorado/condicional deve aparecer com o motivo.

### `loop/`
- Um log por caso L-xx com: comandos executados, dispositivo loop usado,
  plano JSON (sem senhas), saída do motor (`--stdio`), trecho final do log
  `/var/log/roseus-setup.log`, resultado de `lsblk` e limpeza (`losetup -a`,
  `cryptsetup status`, `/target` desmontado).
- Indicar a imagem/base usada e que o teste rodou em máquina descartável.

### `qemu-bios/` e `qemu-uefi/`
- Comando QEMU completo (incluindo BIOS/OVMF e discos), `sessao.log` com o
  log do motor e screenshots-chave: boot live, resumo/confirmação, progresso,
  fim, e boot do sistema instalado.
- Em UEFI, evidência do aviso de Secure Boot no resumo (Q-05) e que a ESP foi
  criada.

### `visual/`
- Um PNG por tela por combinação resolução/tema/idioma, nomeado com o prefixo
  numérico (`01-`..`09-`).
- O `.log` gerado ao lado registra data, resolução real, tema, locale, versão
  da distro e ferramenta de captura.
- Capturar a janela inteira (não recorte) para provar que nada corta em
  1024×600.

### `a11y/`
- Roteiro teclado-only (teclas usadas e resultado de cada tela).
- Evidência de foco visível, nomes acessíveis (Orca) e redução de movimento.
- Captura com contraste alto/fonte ampliada, se testado.

### `security/`
- Prova de que `pkexec` é usado e a UI roda sem privilégio.
- `ps`/`/proc/<pid>/cmdline`/`environ` durante a instalação demonstrando que
  nenhuma senha aparece em argv/ambiente.
- Permissões e dono de `/var/log/roseus-setup.log` (`0600`, root).
- Resultado dos checks estáticos (sem hex solto, sem `sh -c`/`bash -c`).

### `failures/`
- Para cada F-xx exercitado: screenshot da mensagem na UI, log do motor com
  `Error { step, message, detail }` e estado final do sistema (disco limpo,
  `/target` desmontado, sem processo órfão).
- Cenários destrutivos só em disco virtual/loop.

## Comandos

Captura padronizada (na sessão live/QEMU ou sessão gráfica de teste):

```bash
# Screenshot + metadados + log do motor
scripts/qa-setup-capture.py \
  --name 01-boas-vindas \
  --out docs/evidencias/setup/visual/1024x600/light/pt_BR \
  --log-file /var/log/roseus-setup.log \
  --note "tela inicial, tema claro, pt_BR"

# Apenas metadados/log (sem display, ex.: loop device)
scripts/qa-setup-capture.py --name L-01-erase-bios-ext4 \
  --out docs/evidencias/setup/loop --no-screenshot \
  --log-file /var/log/roseus-setup.log

# Checks estáticos
./scripts/checks/setup.sh | tee docs/evidencias/setup/checks/setup-check.log
```

O script usa a primeira ferramenta de captura disponível
(`gnome-screenshot`, `grim`, `scrot`, `import`, `xfce4-screenshooter`) e
redige campos com aparência de senha nos logs anexados.

## Regras de privacidade e higiene

- Nunca capturar senha em tela, log, `--note` ou arquivo anexado.
- Planos JSON de evidência podem conter usuário/hostname de teste, nunca
  senhas nem chaves.
- Não versionar ISOs, imagens de disco, `.qcow2`, binários ou arquivos grandes
  (manter apenas PNGs/logs pequenos; comprimir se necessário).
- Cada evidência deve citar a versão (`VERSION`) e o commit em que foi gerada.
- Antes de fechar a onda, atualizar o inventário abaixo com os arquivos reais.

## Inventário

| Data | Commit | Área | Arquivos | Resultado |
|---|---|---|---|---|
| _(preencher)_ | _(preencher)_ | checks / unit / loop / qemu / visual / a11y / security / failures | _(listar)_ | _(ok/falha + resumo)_ |
