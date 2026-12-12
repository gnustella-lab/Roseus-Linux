# Roseus Calculator

Calculadora nativa da **Roseus Linux v0.4.0** (app ID
`org.roseus.Calculator`), escrita em Rust com GTK4 e libadwaita. Substitui o
`gnome-calculator` na imagem e é o aplicativo padrão do atalho de calculadora
do Cinnamon.

A identidade acompanha o restante do sistema: fundo grafite `#24262a`, rosa
`#e978a0` e tinta `#0e0e10`, tipografia Inter na interface e JetBrains Mono nos
números. O wordmark é apenas o `r` rosa, sem ponto.

## Recursos

- Interface compacta, pensada para funcionar em **1024×600**.
- Teclado físico e teclado virtual, com **vírgula decimal** na interface.
- Modo científico: `sin cos tan asin acos atan ln log sqrt abs exp`, potência
  (`^`), fatorial (`!`), porcentagem pós-fixada (`%`), `pi` e `ans`.
- Alternância entre graus e radianos no próprio visor.
- Histórico persistente (até 40 cálculos), com reutilização por clique.
- Memória com `MC`, `MR`, `M+`, `M−` e `MS`, indicada pelo selo `M`.
- Cópia do resultado para a área de transferência.
- Pré-visualização do resultado enquanto a expressão é digitada.
- `--version`, `--solve EXPR` e modo console compatível com `gcalccmd`.

## Compilar

As dependências já estão fixadas no `Cargo.toml` do pacote:

- `gtk4 0.10.3` com a feature `v4_10`;
- `libadwaita 0.8.1` com a feature `v1_4`;
- Rust 1.85 (mesmo piso do restante da distro).

```sh
cargo build --release --manifest-path resources/calculator/Cargo.toml
```

O módulo `engine` é a única dependência interna do binário e é declarado em
`src/main.rs` com `mod engine;`. O contrato usado pela interface é:

```rust
pub fn evaluate(input: &str, ans: f64, degrees: bool) -> Result<f64, String>;
pub fn format_number(value: f64) -> String;
```

`evaluate` recebe a expressão como o usuário digitou — o motor aceita ponto ou
vírgula decimal, sinais Unicode (`×`, `÷`, `−`, `π`) e multiplicação implícita.
`format_number` devolve o texto com **ponto** decimal; a janela troca o ponto
por vírgula apenas na apresentação e no histórico. O modo console imprime o
formato do motor, com ponto, como o `gcalccmd`.

## Estrutura

```
resources/calculator/
├── Cargo.toml          dependências e binário (mantido pelo empacotamento)
├── data/               arquivo .desktop da aplicação
└── src/
    ├── main.rs         janela, teclado, histórico, memória e CLI
    ├── theme.rs        tokens da paleta e CSS da calculadora
    └── engine.rs       parser e avaliador matemático
```

O histórico fica em `$XDG_DATA_HOME/roseus-calculator/history.tsv` (ou
`~/.local/share/roseus-calculator/history.tsv`). A memória é de sessão.

## Linha de comando

```sh
# Versão do aplicativo
roseus-calculator --version

# Cálculo único; sai com 0 em sucesso e 1 em erro
roseus-calculator --solve "2 + 3 * 4"
roseus-calculator --solve "sin(30)" --degrees

# Console compatível com gcalccmd
printf '2 + 3 * 4\nsqrt(2)\nquit\n' | roseus-calculator --gcalccmd

# O pacote também instala o symlink gcalccmd -> roseus-calculator
printf '2^10\n' | gcalccmd
```

O modo console lê uma expressão por linha, mantém `ans` entre as linhas e
aceita os comandos `help`, `version`, `clear`, `ans`, `degrees`, `radians`,
`quit` e `exit`. Conversão de base (`base`) e variáveis (`store`) não fazem
parte desta implementação.

## Atalhos

| Tecla | Ação |
|---|---|
| `0`–`9`, `,` ou `.` | dígitos e vírgula decimal |
| `+` `-` `*` `/` `^` | operadores |
| `%`, `!` | porcentagem e fatorial |
| `(` `)` | parênteses |
| `Enter` ou `=` | calcula |
| `BackSpace` | apaga o último caractere |
| `Esc` ou `Delete` | limpa a expressão |
| `Ctrl+C` | copia o resultado |
| `Ctrl+H` | mostra ou oculta o histórico |
| `Ctrl+Q` | fecha a janela |
| `F1` | abre o Sobre |

## Tema

As cores são definidas por CSS em `src/theme.rs`, com o mesmo bloco de tokens
canônico usado por `welcome`, `monitor` e `disk`, e o esquema escuro forçado no
libadwaita. As regras específicas da calculadora cobrem o visor, as teclas, a
memória e a barra lateral de histórico.

## Verificação

No repositório da distro:

```sh
make verify
```

Esse alvo valida a estrutura, os pacotes e os metadados da imagem. Para o
código Rust, `cargo check --manifest-path resources/calculator/Cargo.toml` é a
checagem leve; o build completo continua sendo feito pelo empacotamento
(`make calculator`).
