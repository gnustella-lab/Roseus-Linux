# Patches locais no rust-glass vendorizado

O baseline e a tag `v0.4.0` (commit `92ca11a5902f4804cac4dda4d287b0f44c18914d`).
Qualquer diferenca em relacao ao upstream precisa estar nesta lista, com o
motivo e o arquivo afetado. Os demais arquivos tem de bater com
`upstream.sha256`.

## 1. `Cargo.toml` — metadados literais de vendor

**Arquivo:** `rust-glass/Cargo.toml`
**Motivo:** o upstream usa `version.workspace = true`, `edition.workspace`,
`rust-version.workspace`, `license.workspace` e `repository.workspace`, que
nao resolvem fora do workspace dele. A copia vendorizada precisa compilar
sozinha como dependencia de caminho.

**Mudanca:** os campos viram valores literais:

| Campo | Upstream | Vendor |
|---|---|---|
| `version` | `workspace = true` (0.4.0) | `"0.4.0+roseus.1"` |
| `edition` | `workspace = true` (2024) | `"2024"` |
| `rust-version` | `workspace = true` (1.90) | `"1.90"` |
| `license` | `workspace = true` | `"MIT OR Apache-2.0"` |
| `repository` | `workspace = true` | `"https://github.com/MasterKPG/rust-glass"` |
| `readme` | `"../../README.md"` | removido (o arquivo fica fora do vendor) |

A versao ganha o sufixo de build `+roseus.1` para qualquer `cargo metadata`
ou log deixar claro que nao e o crate cru do crates.io. As linhas de
`[dependencies]` sao identicas as do upstream.

## 2. `src/input.rs` + `src/app.rs` — tecla F1

**Arquivos:** `rust-glass/src/input.rs`, `rust-glass/src/app.rs`
**Motivo:** a calculadora Roseus abre o "Sobre" com F1 (atalho historico do
app, documentado no `README.md` e no `--help`). O enum `rust_glass::input::Key`
do 0.4.0 so cobre Enter, Escape, Tab, Space, Backspace, Delete, setas,
Home/End, PageUp/PageDown e `Char(char)`; teclas de funcao nao sao expostas,
e nao ha caminho publico para o app ler uma tecla nao mapeada.

**Mudanca (minima e aditiva):**

- `src/input.rs`, no enum `Key`: novo variante `F1` com comentario de que foi
  adicionado pela Roseus.
- `src/app.rs`, na funcao `Host::key`: `NamedKey::F1 => Key::F1,`.

Nada mais no framework conhece `F1`; quem decide o que ela faz e o app.
Nenhum comportamento existente muda (winit ja entrega `NamedKey::F1`).

**Teste:** `src/input.rs` ganha um teste unitario `f1_is_its_own_key` que
confirma que `Key::F1` e distinto de `Key::Char('1')` (os tipos derivam
`PartialEq`). O app tem teste proprio de mapa de teclado em
`src/app.rs` da calculadora.

## 3. `src/input.rs` — `key()` nao e "key que nao foi consumida" (verificacao)

Nao e patch: e uma observacao para quem for atualizar. `Input::key(Enter)`
devolve `true` se a tecla foi pressionada, mesmo depois de `take_key`;
`take_key` so remove para os widgets posteriores. A calculadora consome
Enter/Delete/etc. no comeco do `update`, entao botoes com foco de teclado
(`focus_by_key`) nao disparam por Enter nesse frame — apenas por Space e pelo
clique. O comportamento esta documentado no `README.md` do pacote.
