#!/usr/bin/env bash
# Valida o kit de widgets do instalador Roseus (T1-01/T1-02) sem toolchain Rust.
set -euo pipefail

raiz="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
kit="$raiz/resources/setup/crates/setup-ui-kit"
erros=0

falha() {
  echo "setup-kit: $*" >&2
  erros=$((erros + 1))
}

for arquivo in Cargo.toml src/lib.rs src/theme.rs src/widgets.rs src/widgets.css README.md; do
  [[ -s "$kit/$arquivo" ]] || falha "faltando ou vazio: resources/setup/crates/setup-ui-kit/$arquivo"
done

if [[ -f "$kit/Cargo.toml" ]]; then
  grep -q '^name = "setup-ui-kit"' "$kit/Cargo.toml" || falha 'Cargo.toml sem name = "setup-ui-kit"'
  versao_kit="$(tr -d '[:space:]' < "$raiz/VERSION")"
  grep -q "^version = \"${versao_kit}\"$" "$kit/Cargo.toml" || falha "Cargo.toml sem version = \"${versao_kit}\""
  grep -q '^edition = "2021"' "$kit/Cargo.toml" || falha 'Cargo.toml sem edition = "2021"'
  grep -q '^rust-version = "1\.85"' "$kit/Cargo.toml" || falha 'Cargo.toml sem rust-version = "1.85"'
  grep -q 'package = "gtk4", version = "0\.10\.3"' "$kit/Cargo.toml" || falha 'Cargo.toml sem gtk4 0.10.3'
  grep -q 'features = \["v4_10"\]' "$kit/Cargo.toml" || falha 'Cargo.toml sem feature v4_10'
  grep -q 'version = "0\.8\.1"' "$kit/Cargo.toml" || falha 'Cargo.toml sem libadwaita 0.8.1'
  grep -q 'features = \["v1_4"\]' "$kit/Cargo.toml" || falha 'Cargo.toml sem feature v1_4'
fi

if [[ -f "$kit/src/lib.rs" ]]; then
  grep -q 'pub mod theme;' "$kit/src/lib.rs" || falha 'lib.rs sem pub mod theme;'
  grep -q 'pub mod widgets;' "$kit/src/lib.rs" || falha 'lib.rs sem pub mod widgets;'
  grep -q 'pub use theme::install;' "$kit/src/lib.rs" || falha 'lib.rs sem pub use theme::install;'
fi

if [[ -f "$kit/src/widgets.css" ]]; then
  if grep -nEi '#[0-9a-f]{3,8}' "$kit/src/widgets.css"; then
    falha 'widgets.css contém hex solto (use tokens @ROSE/@TEXT/etc.)'
  fi
fi

if (( erros > 0 )); then
  echo "setup-kit: $erros problema(s)" >&2
  exit 1
fi
echo "setup-kit: ok"
