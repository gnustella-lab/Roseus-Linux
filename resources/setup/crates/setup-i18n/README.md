# setup-i18n

Catálogo compartilhado de textos do instalador Roseus (`roseus-setup`).
Crate Rust puro, sem dependências, `edition = "2021"`, `rust-version = "1.85"`,
versão `0.5.1`.

O catálogo estático traz `pt_BR` (padrão da live) e `en_US` em
`src/catalog.rs`. Não há arquivos de tradução em runtime nem build script.

## API pública

```rust
use setup_i18n::{is_pt, keys, resolve_locale, tr};

let locale = resolve_locale("pt_BR"); // "pt_BR"
assert!(is_pt("pt_BR.UTF-8"));
assert_eq!(tr(locale, "nav.continue"), "Continuar");
assert_eq!(tr("en_US", "nav.continue"), "Continue");
assert!(keys().contains(&"app.title"));
```

- `is_pt(locale)`: `true` para português, aceitando `pt`, `pt_BR`,
  `pt-BR`, `pt_BR.UTF-8`, `pt_BR@latin`, sem diferenciar maiúsculas.
- `resolve_locale(preferred)`: devolve `"pt_BR"` para português ou valor
  vazio (padrão da live) e `"en_US"` para qualquer outro valor.
- `tr(locale, key)`: traduz uma chave compartilhada. Locales em português usam
  a tabela `pt_BR`; os demais usam `en_US`. Chave desconhecida devolve `"?"`.
- `keys()`: chaves compartilhadas em ordem alfabética.

## Chaves compartilhadas

| Namespace | Uso |
|---|---|
| `app.*` | título do aplicativo |
| `nav.*` | navegação (voltar, continuar, instalar, cancelar) |
| `common.*` | estados e ações genéricas (carregando, erro, tentar novamente, copiar log, reiniciar) |
| `welcome.*` | boas-vindas, idioma, região, fuso horário e teclado |
| `disk.*` | seleção de disco, modos, opções avançadas e avisos |
| `account.*` | conta de usuário, hostname, senha e root |
| `summary.*` | resumo e confirmação |
| `progress.*` | instalação em andamento, etapa, log e aviso de cancelamento |
| `finish.*` | conclusão, erro e reinício |

## Uso nas páginas T4

As páginas devem usar `setup_i18n::tr(locale, key)` para as strings
compartilhadas. **Strings específicas de uma página podem ficar em uma tabela
local da própria página**, no formato `(key, pt, en)`, conforme o contrato da
UI — não é necessário ampliar o catálogo compartilhado para textos exclusivos de
uma tela.

Exemplo de tabela local em um módulo de página:

```rust
const PAGE_STRINGS: &[(&str, &str, &str)] = &[
    ("welcome.keyboard_layout", "Layout do teclado", "Keyboard layout"),
    ("welcome.keyboard_variant", "Variante do teclado", "Keyboard variant"),
];

fn page_tr(locale: &str, key: &str) -> &'static str {
    PAGE_STRINGS
        .iter()
        .find(|(candidate, _, _)| *candidate == key)
        .map(|(_, pt, en)| if setup_i18n::is_pt(locale) { *pt } else { *en })
        .unwrap_or("?")
}
```

Regras para tabelas locais: sempre fornecer as duas versões (`pt_BR` e
`en_US`), usar português calmo e direto com inglês equivalente, sem
exclamações, sem emoji e sem hex solto. Se uma string passar a ser usada por
mais de uma página, mova-a para `src/catalog.rs` e para `keys()`.

## Como adicionar uma chave compartilhada

1. Insira a chave em `KEYS` mantendo a ordem alfabética.
2. Adicione a tradução em `PT_BR_STRINGS` e em `EN_US_STRINGS`, na mesma
   posição/ordem.
3. Rode os testes do crate no workspace/CI: `cargo test -p setup-i18n`.

Os testes cobrem variantes de locale, resolução de locale, tradução nas duas
línguas, presença das chaves obrigatórias e prefixos, ordenação/unicidade de
`keys()` e paridade entre as tabelas e `KEYS`.

## Acessibilidade

As diretrizes de foco, labels, contraste, escala de texto, movimento reduzido e
leitor de tela estão em `docs/setup/ACCESSIBILITY.md`. Este crate não contém
cores nem hex: a UI deve usar apenas os tokens/classes do `setup-ui-kit`.
