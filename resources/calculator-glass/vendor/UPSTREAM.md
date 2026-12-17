# rust-glass vendorizado

- **Projeto:** <https://github.com/MasterKPG/rust-glass>
- **Tag:** `v0.4.0`
- **Commit:** `92ca11a5902f4804cac4dda4d287b0f44c18914d`
- **Data do commit:** 2026-11-28
- **Licencas:** MIT OR Apache-2.0 (textos em `rust-glass/LICENSE-MIT` e
  `rust-glass/LICENSE-APACHE`)
- **Crate publicado:** `rust-glass` 0.4.0 no crates.io
- **MSRV:** Rust 1.90, edition 2024 (o `rustc` do Debian trixie e 1.85; a UI
  de vidro usa toolchain 1.90 propria — ver `docs/RUST-MIGRATION.md`)

## O que foi copiado

Apenas o conteudo de `crates/rust-glass/` da tag `v0.4.0`:

- `Cargo.toml`, `GUIDE.md`, `LICENSE-MIT`, `LICENSE-APACHE`
- `src/**` (codigo, shaders WGSL e testes unitarios)
- `tests/interaction.rs`

Ficaram de fora o workspace do upstream, `examples/showcase`, `preview/`,
`.github/` e `scripts/`. O `README.md`, a `ROADMAP.md`, o `TODO.md` e o
`CHANGELOG.md` do upstream nao sao necessarios para compilar e nao foram
copiados (a documentacao de uso esta em `GUIDE.md` e no `README.md` deste
pacote).

## Integridade

`upstream.sha256` guarda o hash SHA-256 de cada arquivo **como veio do
upstream**, antes dos patches locais. Para conferir contra um clone limpo da
tag:

```sh
git clone --depth 1 --branch v0.4.0 https://github.com/MasterKPG/rust-glass /tmp/rust-glass-up
(cd /tmp/rust-glass-up/crates/rust-glass && sha256sum -c \
  /caminho/para/resources/calculator-glass/vendor/upstream.sha256)
```

No vendor, somente os arquivos listados em `PATCHES.md` diferem do upstream:
`Cargo.toml`, `src/input.rs` e `src/app.rs`.

## Atualizar para uma tag nova

1. Clone a tag nova e confira o commit.
2. Copie `crates/rust-glass/` por cima de `vendor/rust-glass/`, removendo antes o
   diretorio (para nao deixar arquivo orfao).
3. Reaplique os patches de `PATCHES.md` (sao dois trechos pequenos; se o
   upstream incorporar um deles, remova a entrada).
4. Regenere `upstream.sha256` a partir do clone limpo.
5. Atualize tag/commit/data aqui, o diagnostico em `../README.md` e rode
   `cargo +1.90.0 test --manifest-path resources/calculator-glass/Cargo.toml
   --workspace --locked` e `scripts/checks/calculator.sh`.
6. A revisao do upstream e fechada a contribuicoes: correcoes locais vivem
   neste vendor, nao em PR para cima.
