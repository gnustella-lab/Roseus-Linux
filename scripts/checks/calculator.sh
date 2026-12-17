#!/usr/bin/env bash
# Fragmento de verificacao: Calculadora Roseus (launcher + UI de vidro +
# fallback GTK). Executado por scripts/verify.sh a partir da raiz do repo.
# Contrato: sai 0 = ok; sai != 0 = falha. Escreve uma linha por checagem,
# comecando com "ok    " ou "FALHA " (mesmo estilo do verify.sh).
#
# Cobre o que quebra a calculadora sem aviso:
#   - workspace resources/calculator (calc-core, launcher, GTK) no piso 1.85,
#     com versao unica VERSION e o perfil release congelado;
#   - pacote resources/calculator-glass no piso 1.90 (rust-glass/wgpu),
#     separado do workspace GTK, com o vendor pinado na tag v0.4.0 e so' os
#     patches declarados (Cargo.toml literal, F1);
#   - integridade dos arquivos pristinos do vendor via upstream.sha256;
#   - protocolo launcher <-> UI de vidro compartilhado em calc-core::protocol;
#   - UI GTK sem motor/estado/CLI proprios (usa calc-core);
#   - conteudo do .deb: tres binarios, symlinks, Depends de Vulkan, licencas
#     do rust-glass e marcador de versao.
set -uo pipefail

fail=0
ok()   { printf 'ok    %s\n' "$*"; }
erro() { printf 'FALHA %s\n' "$*"; fail=1; }

VER="$(tr -d '[:space:]' < VERSION 2>/dev/null || true)"
if [ -n "$VER" ]; then
	ok "VERSION ($VER)"
else
	erro "VERSION (ausente ou vazio)"
fi

CALC="resources/calculator"
GLASS="resources/calculator-glass"
VENDOR="$GLASS/vendor/rust-glass"

# --- fontes presentes -------------------------------------------------------
for f in \
	"$CALC/Cargo.toml" \
	"$CALC/Cargo.lock" \
	"$CALC/crates/calc-core/Cargo.toml" \
	"$CALC/crates/calc-core/src/lib.rs" \
	"$CALC/crates/calc-core/src/engine.rs" \
	"$CALC/crates/calc-core/src/state.rs" \
	"$CALC/crates/calc-core/src/cli.rs" \
	"$CALC/crates/calculator-launcher/Cargo.toml" \
	"$CALC/crates/calculator-launcher/src/lib.rs" \
	"$CALC/crates/calculator-launcher/src/main.rs" \
	"$CALC/crates/calculator-gtk/Cargo.toml" \
	"$CALC/crates/calculator-gtk/src/main.rs" \
	"$CALC/crates/calculator-gtk/src/theme.rs" \
	"$CALC/data/org.roseus.Calculator.desktop" \
	"$CALC/README.md" \
	"$GLASS/Cargo.toml" \
	"$GLASS/Cargo.lock" \
	"$GLASS/README.md" \
	"$GLASS/src/main.rs" \
	"$GLASS/src/app.rs" \
	"$GLASS/src/probe.rs" \
	"$GLASS/src/theme.rs" \
	"$VENDOR/Cargo.toml" \
	"$GLASS/vendor/UPSTREAM.md" \
	"$GLASS/vendor/PATCHES.md" \
	"$GLASS/vendor/upstream.sha256" \
	"$VENDOR/LICENSE-MIT" \
	"$VENDOR/LICENSE-APACHE" \
	"$VENDOR/GUIDE.md" \
	"$VENDOR/src/lib.rs" \
	"$VENDOR/src/input.rs" \
	"$VENDOR/src/app.rs" \
	"$VENDOR/tests/interaction.rs" \
	scripts/build-calculator-deb.sh
do
	if [ -s "$f" ]; then
		ok "$f"
	else
		erro "$f (ausente ou vazio)"
	fi
done

# --- manifests: versao unica, membros, toolchains, perfis -------------------
# Leitura com tomllib (python3 >= 3.11, o do trixie). Uma falha de parse ou de
# contrato vira FALHA explicita com o campo divergente.
if python3 - "$VER" <<'PY'
import sys, tomllib

version = sys.argv[1]
problems = []

def load(path):
    try:
        with open(path, "rb") as handle:
            return tomllib.load(handle)
    except FileNotFoundError:
        problems.append(f"{path}: ausente")
    except Exception as exc:  # tomllib.TOMLDecodeError etc.
        problems.append(f"{path}: TOML invalido: {exc}")
    return {}

calc = load("resources/calculator/Cargo.toml")
ws = calc.get("workspace", {})
members = set(ws.get("members", []))
for want in ("crates/calc-core", "crates/calculator-launcher", "crates/calculator-gtk"):
    if want not in members:
        problems.append(f"resources/calculator/Cargo.toml: workspace.members sem {want}")
wpkg = ws.get("package", {})
if wpkg.get("version") != version:
    problems.append(f"resources/calculator/Cargo.toml: workspace.package.version={wpkg.get('version')!r}, VERSION={version!r}")
if wpkg.get("rust-version") != "1.85":
    problems.append(f"resources/calculator/Cargo.toml: workspace.package.rust-version={wpkg.get('rust-version')!r} (esperado 1.85)")
prof = calc.get("profile", {}).get("release", {})
for key, want in (("lto", True), ("codegen-units", 1), ("strip", True), ("panic", "abort")):
    if prof.get(key) != want:
        problems.append(f"resources/calculator/Cargo.toml: profile.release.{key}={prof.get(key)!r} (esperado {want!r})")

core = load("resources/calculator/crates/calc-core/Cargo.toml").get("package", {})
if core.get("name") != "roseus-calc-core":
    problems.append(f"calc-core: package.name={core.get('name')!r}")
if core.get("version") != {"workspace": True}:
    problems.append("calc-core: version deveria herdar do workspace")
if core.get("rust-version") != {"workspace": True}:
    problems.append("calc-core: rust-version deveria herdar do workspace")
core_deps = load("resources/calculator/crates/calc-core/Cargo.toml").get("dependencies", {})
if core_deps:
    problems.append(f"calc-core: nao pode ter dependencias (tem {sorted(core_deps)})")

launcher = load("resources/calculator/crates/calculator-launcher/Cargo.toml")
ldeps = launcher.get("dependencies", {})
if set(ldeps) != {"calc-core"}:
    problems.append(f"launcher: dependencias deveriam ser so calc-core (tem {sorted(ldeps)})")
if launcher.get("package", {}).get("version") != {"workspace": True}:
    problems.append("launcher: version deveria herdar do workspace")

gtk = load("resources/calculator/crates/calculator-gtk/Cargo.toml")
gdeps = gtk.get("dependencies", {})
if gdeps.get("gtk", {}).get("package") != "gtk4" or gdeps.get("gtk", {}).get("version") != "0.10.3":
    problems.append("calculator-gtk: gtk4 0.10.3 ausente")
if gdeps.get("libadwaita", {}).get("version") != "0.8.1":
    problems.append("calculator-gtk: libadwaita 0.8.1 ausente")
if "calc-core" not in gdeps:
    problems.append("calculator-gtk: nao depende de calc-core")
if gtk.get("package", {}).get("version") != {"workspace": True}:
    problems.append("calculator-gtk: version deveria herdar do workspace")

glass = load("resources/calculator-glass/Cargo.toml")
gpkg = glass.get("package", {})
if gpkg.get("name") != "roseus-calculator-glass":
    problems.append(f"calculator-glass: package.name={gpkg.get('name')!r}")
if gpkg.get("version") != version:
    problems.append(f"calculator-glass: package.version={gpkg.get('version')!r}, VERSION={version!r}")
if gpkg.get("edition") != "2024":
    problems.append(f"calculator-glass: edition={gpkg.get('edition')!r} (esperado 2024)")
if gpkg.get("rust-version") != "1.90":
    problems.append(f"calculator-glass: rust-version={gpkg.get('rust-version')!r} (esperado 1.90)")
gd = glass.get("dependencies", {})
if gd.get("rust-glass", {}).get("path") != "vendor/rust-glass":
    problems.append("calculator-glass: rust-glass deve ser path vendor/rust-glass")
if gd.get("calc-core", {}).get("path") != "../calculator/crates/calc-core":
    problems.append("calculator-glass: calc-core deve ser path ../calculator/crates/calc-core")
if "wgpu" not in gd:
    problems.append("calculator-glass: wgpu (sonda --probe-gpu) ausente")
gprof = glass.get("profile", {}).get("release", {})
if not gprof:
    problems.append("calculator-glass: profile.release ausente")
if gprof.get("panic") is not None:
    problems.append("calculator-glass: profile.release nao pode ter panic=abort (o fallback depende de Err/unwind)")
gmembers = set(glass.get("workspace", {}).get("members", []))
if "vendor/rust-glass" not in gmembers:
    problems.append("calculator-glass: workspace.members sem vendor/rust-glass")

vendor = load("resources/calculator-glass/vendor/rust-glass/Cargo.toml").get("package", {})
if vendor.get("name") != "rust-glass":
    problems.append(f"vendor: package.name={vendor.get('name')!r}")
if vendor.get("version") != "0.4.0+roseus.1":
    problems.append(f"vendor: version={vendor.get('version')!r} (esperado 0.4.0+roseus.1)")
if vendor.get("edition") != "2024" or vendor.get("rust-version") != "1.90":
    problems.append("vendor: edition/rust-version deveriam ser 2024/1.90 literais")
if vendor.get("license") != "MIT OR Apache-2.0":
    problems.append(f"vendor: license={vendor.get('license')!r}")

if problems:
    for p in problems:
        print(f"FAIL {p}")
    sys.exit(1)
print("ok    manifests: versao unica, workspace 1.85, UI de vidro 1.90 e perfis")
print("ok    vendor/rust-glass: 0.4.0+roseus.1, edition 2024, rust-version 1.90")
print("ok    calc-core sem dependencias; launcher so calc-core; GTK com gtk4 0.10.3/libadwaita 0.8.1")
PY
then
	:
else
	erro "contrato dos Cargo.toml da calculadora"
fi

# Sem workspace inheritance no vendor: Cargo.toml precisa resolver sozinho.
if grep -q '\.workspace *= *true' "$VENDOR/Cargo.toml"; then
	erro "$VENDOR/Cargo.toml ainda usa .workspace = true (o vendor tem de ser standalone)"
else
	ok "$VENDOR/Cargo.toml sem .workspace = true"
fi
# O vendor e' membro do workspace de resources/calculator-glass: lock e target
# ficam na raiz do pacote, nunca dentro de vendor/ (senao viram arquivos orfaos
# fora do Cargo.lock versionado).
if [ -e "$VENDOR/Cargo.lock" ] || [ -e "$VENDOR/target" ]; then
	erro "$VENDOR tem Cargo.lock/target proprios (o vendor e' membro do workspace glass)"
else
	ok "$VENDOR sem Cargo.lock/target proprios"
fi

# --- pin do vendor e patches declarados ------------------------------------
if grep -q 'v0\.4\.0' "$GLASS/vendor/UPSTREAM.md" &&
	grep -q '92ca11a5902f4804cac4dda4d287b0f44c18914d' "$GLASS/vendor/UPSTREAM.md"; then
	ok "UPSTREAM.md pinado em v0.4.0 (92ca11a5902f4804cac4dda4d287b0f44c18914d)"
else
	erro "UPSTREAM.md sem tag v0.4.0/commit 92ca11a5902f4804cac4dda4d287b0f44c18914d"
fi
if grep -q 'Cargo.toml' "$GLASS/vendor/PATCHES.md" && grep -q 'F1' "$GLASS/vendor/PATCHES.md"; then
	ok "PATCHES.md declara Cargo.toml literal e o patch F1"
else
	erro "PATCHES.md nao declara os patches esperados"
fi
if grep -q '^    F1,' "$VENDOR/src/input.rs" && grep -q 'NamedKey::F1 => Key::F1' "$VENDOR/src/app.rs"; then
	ok "patch F1 presente no vendor (input.rs + app.rs)"
else
	erro "patch F1 ausente no vendor (Key::F1 ou NamedKey::F1)"
fi

# --- integridade dos arquivos pristinos do vendor ---------------------------
# Os tres arquivos de PATCHES.md (Cargo.toml, src/input.rs, src/app.rs) sao os
# unicos que podem diferir do upstream; todos os demais precisam bater com
# upstream.sha256. O manifesto tambem precisa listar todos os arquivos.
declare -A patched=([Cargo.toml]=1 [src/input.rs]=1 [src/app.rs]=1)
manifest_count=0
mismatch=0
missing_in_vendor=0
while IFS= read -r line; do
	# Checkout Windows (autocrlf) entrega CRLF; o manifesto e' LF no git.
	line="${line%$'\r'}"
	[ -n "$line" ] || continue
	hash="${line%%  *}"
	path="${line#*  }"
	[ -n "$hash" ] && [ -n "$path" ] || continue
	manifest_count=$((manifest_count + 1))
	if [ ! -f "$VENDOR/$path" ]; then
		erro "vendor sem arquivo listado no manifesto: $path"
		missing_in_vendor=1
		continue
	fi
	[ -n "${patched[$path]:-}" ] && continue
	actual="$(sha256sum "$VENDOR/$path" | awk '{print $1}')"
	if [ "$actual" != "$hash" ]; then
		erro "vendor/$path difere do upstream sem patch declarado ($actual != $hash)"
		mismatch=1
	fi
done <"$GLASS/vendor/upstream.sha256"
if [ "$manifest_count" -lt 45 ]; then
	erro "upstream.sha256 lista so' $manifest_count arquivos (esperado >= 45)"
elif [ "$missing_in_vendor" -eq 0 ] && [ "$mismatch" -eq 0 ]; then
	ok "upstream.sha256: $manifest_count arquivos; so' os 3 declarados em PATCHES.md diferem"
fi

# --- protocolo launcher <-> UI de vidro -------------------------------------
proto='pub const EXIT_NO_GPU: i32 = 42;'
if grep -q 'pub mod protocol' "$CALC/crates/calc-core/src/lib.rs" &&
	grep -q 'ROSEUS_CALCULATOR_GLASS_READY' "$CALC/crates/calc-core/src/lib.rs" &&
	grep -q 'ROSEUS_CALCULATOR_LAUNCHER' "$CALC/crates/calc-core/src/lib.rs"; then
	ok "calc-core::protocol define READY_LINE, LAUNCHER_ENV e EXIT_NO_GPU"
else
	erro "calc-core::protocol incompleto (READY_LINE/LAUNCHER_ENV/EXIT_NO_GPU)"
fi
if grep -q 'calc_core::protocol' "$CALC/crates/calculator-launcher/src/lib.rs" &&
	grep -q 'calc_core::protocol' "$GLASS/src/app.rs" &&
	grep -q 'calc_core::protocol' "$GLASS/src/main.rs"; then
	ok "launcher e UI de vidro usam calc_core::protocol (constantes compartilhadas)"
else
	erro "launcher/UI de vidro nao usam calc_core::protocol"
fi
if grep -q 'EXIT_NO_GPU' "$CALC/crates/calculator-launcher/src/lib.rs" &&
	grep -q 'EXIT_NO_GPU' "$GLASS/src/main.rs" &&
	grep -q 'READY_LINE' "$GLASS/src/app.rs"; then
	ok "EXIT_NO_GPU/READY_LINE ligados nas duas pontas"
else
	erro "EXIT_NO_GPU/READY_LINE sem uso em uma das pontas"
fi

# --- UI GTK congelada: estado/motor/CLI ficam em calc-core ------------------
GTK_MAIN="$CALC/crates/calculator-gtk/src/main.rs"
if grep -qE '^[[:space:]]*(pub )?struct Calc\b|^[[:space:]]*fn (evaluate|save_history|load_history)\(' "$GTK_MAIN"; then
	erro "$GTK_MAIN ainda define Calc/avaliacao/historico proprios (devem vir de calc-core)"
else
	ok "UI GTK usa calc-core (sem motor/estado/CLI duplicados)"
fi
if grep -q 'use calc_core::' "$GTK_MAIN" && grep -q 'calc_core::' "$GTK_MAIN"; then
	ok "UI GTK importa calc-core"
else
	erro "UI GTK nao importa calc-core"
fi

# --- flags/contratos da UI de vidro -----------------------------------------
if grep -q -- '--probe-gpu' "$GLASS/src/main.rs" && grep -q -- '--capture' "$GLASS/src/main.rs"; then
	ok "UI de vidro expoe --probe-gpu e --capture (diagnostico/QA)"
else
	erro "UI de vidro sem --probe-gpu/--capture"
fi
if grep -q -- '--ui' "$CALC/crates/calculator-launcher/src/lib.rs" &&
	grep -q 'ROSEUS_CALCULATOR_UI' "$CALC/crates/calculator-launcher/src/lib.rs"; then
	ok "launcher aceita --ui e ROSEUS_CALCULATOR_UI"
else
	erro "launcher sem --ui/ROSEUS_CALCULATOR_UI"
fi
if grep -q 'rust_glass::run' "$GLASS/src/main.rs" &&
	grep -q 'LAUNCHER_ENV' "$GLASS/src/main.rs"; then
	ok "main da UI de vidro usa rust_glass::run e o protocolo do launcher"
else
	erro "main da UI de vidro sem rust_glass::run/protocolo"
fi

# --- documentacao -----------------------------------------------------------
for pair in \
	"$CALC/README.md:fallback" \
	"$CALC/README.md:--ui" \
	"$GLASS/README.md:--probe-gpu" \
	"$GLASS/README.md:--capture" \
	"docs/RUST-MIGRATION.md:rust-glass" \
	"docs/RUST-MIGRATION.md:1.90" \
	"docs/BUILDING.md:ROSEUS_CALCULATOR_GLASS_TOOLCHAIN"; do
	file="${pair%%:*}"
	word="${pair#*:}"
	if grep -q -- "$word" "$file" 2>/dev/null; then
		ok "$file menciona $word"
	else
		erro "$file nao menciona $word"
	fi
done

# --- .deb pronto ------------------------------------------------------------
DEB="overlay/packages.chroot/roseus-calculator_1:${VER}_amd64.deb"
if [ ! -s "$DEB" ]; then
	erro "$DEB (ausente; rode ./scripts/build-calculator-deb.sh)"
else
	ok "$DEB"
	got="$(dpkg-deb -f "$DEB" Package Version Architecture 2>/dev/null | awk '{print $2}' | tr '\n' ' ')"
	if [ "$got" = "roseus-calculator 1:${VER} amd64 " ]; then
		ok "$DEB (control: roseus-calculator 1:$VER amd64)"
	else
		erro "$DEB (control inesperado: $got)"
	fi
	deps="$(dpkg-deb -f "$DEB" Depends 2>/dev/null | tr -d '\n' | sed 's/  */ /g')"
	if printf '%s\n' "$deps" | grep -q 'libvulkan1' && printf '%s\n' "$deps" | grep -q 'mesa-vulkan-drivers'; then
		ok "$DEB (Depends inclui libvulkan1 e mesa-vulkan-drivers)"
	else
		erro "$DEB (Depends sem libvulkan1/mesa-vulkan-drivers: $deps)"
	fi
	for rel in Conflicts Replaces Provides; do
		if dpkg-deb -f "$DEB" "$rel" 2>/dev/null | grep -q 'gnome-calculator'; then
			ok "$DEB ($rel gnome-calculator)"
		else
			erro "$DEB ($rel sem gnome-calculator)"
		fi
	done

	ext="$(mktemp -d)"
	dpkg-deb -x "$DEB" "$ext" 2>/dev/null || true
	for bin in roseus-calculator roseus-calculator-glass roseus-calculator-gtk; do
		if [ -x "$ext/usr/bin/$bin" ]; then
			ok "$DEB contem usr/bin/$bin executavel"
		else
			erro "$DEB sem usr/bin/$bin executavel"
		fi
	done
	for link in gnome-calculator gcalccmd; do
		target="$(readlink "$ext/usr/bin/$link" 2>/dev/null || true)"
		if [ "$target" = "roseus-calculator" ]; then
			ok "$DEB: usr/bin/$link -> roseus-calculator"
		else
			erro "$DEB: usr/bin/$link -> ${target:-<ausente>} (esperado roseus-calculator)"
		fi
	done
	for lic in LICENSE-MIT LICENSE-APACHE; do
		if [ -s "$ext/usr/share/doc/roseus-calculator/third-party/rust-glass/$lic" ]; then
			ok "$DEB embute third-party/rust-glass/$lic"
		else
			erro "$DEB sem third-party/rust-glass/$lic"
		fi
	done
	marker="$ext/usr/share/roseus-calculator/version"
	if [ -s "$marker" ] && [ "$(tr -d '[:space:]' < "$marker")" = "$VER" ]; then
		ok "$DEB: marcador de versao == VERSION ($VER)"
	else
		erro "$DEB: marcador usr/share/roseus-calculator/version ausente/divergente"
	fi
	rm -rf "$ext"
fi

if [ "$fail" -ne 0 ]; then
	exit 1
fi
exit 0
