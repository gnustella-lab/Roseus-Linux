#!/usr/bin/env bash
# Fragmento de verificacao: instalador Roseus (roseus-setup).
# Executado por scripts/verify.sh a partir da raiz do repositorio.
# Contrato: sai 0 = ok; sai != 0 = falha. Escreve uma linha por checagem,
# comecando com "ok    " ou "FALHA " (mesmo estilo do verify.sh).
#
# Validacao estatica, sem toolchain: rode na Onda 0 (passa com avisos para o
# que ainda nao existe) e evolui conforme as ondas criam resources/setup/,
# scripts/build-setup-deb.sh e o .deb. Tudo o que for de onda futura e' apenas
# "aviso" enquanto o diretorio/arquivo nao existe; quando existe, e' cobrado.
set -uo pipefail

fail=0
ok()   { printf 'ok    %s\n' "$*"; }
aviso(){ printf 'aviso %s\n' "$*"; }
erro() { printf 'FALHA %s\n' "$*"; fail=1; }

VER="$(tr -d '[:space:]' < VERSION 2>/dev/null || true)"
if [ -n "$VER" ]; then
	ok "VERSION ($VER)"
else
	erro "VERSION (ausente ou vazio)"
fi

# --- arquivos-chave do workspace -------------------------------------------
for f in \
	VERSION \
	CODENAME \
	docs/setup/CONTRACT.md \
	docs/setup/QA.md \
	docs/evidencias/setup/README.md \
	scripts/checks/setup.sh
do
	if [ -s "$f" ]; then
		ok "$f"
	else
		erro "$f (ausente ou vazio)"
	fi
done

if [ -f scripts/qa-setup-capture.py ]; then
	if python3 -c 'import sys; compile(open(sys.argv[1]).read(), sys.argv[1], "exec")' \
		scripts/qa-setup-capture.py 2>/dev/null; then
		ok "scripts/qa-setup-capture.py (sintaxe)"
	else
		erro "scripts/qa-setup-capture.py (sintaxe invalida)"
	fi
else
	aviso "scripts/qa-setup-capture.py ausente (harness de QA)"
fi

# --- workspace Rust: resources/setup --------------------------------------
SETUP="resources/setup"
if [ ! -d "$SETUP" ]; then
	aviso "$SETUP/ ausente ainda (ondas 0-1); checagens do workspace adiadas"
else
	ok "$SETUP/"
	if [ -s "$SETUP/Cargo.toml" ]; then
		ok "$SETUP/Cargo.toml"
		if grep -q '^\[workspace\]' "$SETUP/Cargo.toml"; then
			ok "$SETUP/Cargo.toml declara [workspace]"
		else
			erro "$SETUP/Cargo.toml sem [workspace]"
		fi
		members="$(python3 - "$SETUP/Cargo.toml" <<'PY' 2>/dev/null
import re, sys
try:
    import tomllib
    with open(sys.argv[1], "rb") as fh:
        data = tomllib.load(fh)
    mem = data.get("workspace", {}).get("members", [])
except Exception:
    text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
    m = re.search(r"members\s*=\s*\[(.*?)\]", text, re.S)
    mem = re.findall(r'"([^"]+)"', m.group(1)) if m else []
for item in mem:
    print(item)
PY
)"
		if [ -z "$members" ]; then
			erro "$SETUP/Cargo.toml sem [workspace].members"
		else
			while IFS= read -r member; do
				[ -n "$member" ] || continue
				case "$member" in
					*'*'*|*'?'*)
						aviso "membro com glob nao expandido: $member"
						continue
						;;
				esac
				dir="$SETUP/${member%/}"
				if [ ! -d "$dir" ]; then
					aviso "$dir/ ausente ainda (membro do workspace listado; onda futura)"
				elif [ ! -s "$dir/Cargo.toml" ]; then
					erro "$dir/Cargo.toml (membro do workspace sem Cargo.toml)"
				elif [ -s "$dir/src/lib.rs" ] || [ -s "$dir/src/main.rs" ]; then
					ok "$dir (membro do workspace)"
				else
					erro "$dir/src (membro sem lib.rs/main.rs)"
				fi
			done < <(printf '%s\n' "$members")
		fi
	else
		erro "$SETUP/Cargo.toml (ausente ou vazio)"
	fi

	# Crates esperados pelo layout do contrato: se o diretorio ja existe,
	# o Cargo.toml precisa existir; se ainda nao existe, e' aviso de onda.
	for crate in setup-plan setup-ipc setup-i18n setup-ui-kit setup-engine setup-ui; do
		d="$SETUP/crates/$crate"
		if [ -d "$d" ]; then
			if [ -s "$d/Cargo.toml" ]; then
				ok "$d/Cargo.toml"
			else
				erro "$d/Cargo.toml (crate presente sem Cargo.toml)"
			fi
		else
			aviso "$d/ ausente ainda (onda futura)"
		fi
	done

	# Layout de design/dados (T1-01/T1-08): aviso se ainda nao existir.
	for sub in design data; do
		if [ -d "$SETUP/$sub" ]; then
			ok "$SETUP/$sub/"
		else
			aviso "$SETUP/$sub/ ausente ainda"
		fi
	done
fi

# --- design: sem hex solto em setup-ui/src e setup-ui-kit/src -------------
# Excecoes do contrato: theme.rs e arquivos de tokens gerados (tokens*).
has_hex_hits() {
	local dir="$1"
	local hits
	hits="$(find "$dir" -type f \
		\( -name '*.rs' -o -name '*.css' -o -name '*.ui' \) \
		! -name 'theme.rs' ! -name 'tokens*' ! -path '*/tokens/*' \
		-print0 2>/dev/null |
		xargs -0 -r grep -HnE '#[0-9a-fA-F]{6}([^0-9a-fA-F]|$)' 2>/dev/null |
		grep -vE '^[^:]+:[0-9]+:[[:space:]]*(//|\*|/\*)' || true)"
	if [ -n "$hits" ]; then
		erro "$dir tem hex solto (#rrggbb); use tokens de setup_ui_kit::theme"
		printf '%s\n' "$hits" | head -20 | sed 's/^/       /'
	else
		ok "$dir sem hex solto (fora de theme.rs/tokens)"
	fi
}

for dir in \
	"$SETUP/crates/setup-ui/src" \
	"$SETUP/crates/setup-ui-kit/src"
do
	if [ -d "$dir" ]; then
		has_hex_hits "$dir"
	else
		aviso "$dir ausente ainda (onda futura); hex solto nao verificado"
	fi
done

# --- desktop: Exec=roseus-setup / Icon=roseus-setup -----------------------
check_desktop() {
	local f="$1"
	if [[ $'\n'"$(cat "$f" 2>/dev/null)"$'\n' == *$'\nExec=roseus-setup\n'* ]] &&
	   [[ $'\n'"$(cat "$f" 2>/dev/null)"$'\n' == *$'\nIcon=roseus-setup\n'* ]]; then
		ok "$f (Exec=roseus-setup, Icon=roseus-setup)"
	elif grep -qE '^(Exec|Icon)=[^[:space:]]*roseus-setup' "$f" 2>/dev/null; then
		erro "$f incompleto: precisa Exec=roseus-setup e Icon=roseus-setup"
	else
		erro "$f sem Exec=roseus-setup e Icon=roseus-setup"
	fi
}

if [ -d "$SETUP/data" ]; then
	achou_desktop=0
	for f in "$SETUP/data"/*.desktop; do
		[ -f "$f" ] || continue
		achou_desktop=1
		check_desktop "$f"
	done
	if [ "$achou_desktop" -eq 0 ]; then
		erro "nenhum .desktop em $SETUP/data/ (o .deb precisa de install-roseus.desktop)"
	fi
	if [ -s "$SETUP/data/roseus-setup.svg" ]; then
		ok "$SETUP/data/roseus-setup.svg"
	else
		erro "$SETUP/data/roseus-setup.svg (ausente ou vazio)"
	fi
else
	erro "$SETUP/data/ (ausente)"
fi

# No cutover o pacote roseus-setup passa a fornecer
# /usr/share/applications/install-roseus.desktop. A mesma entrada no overlay
# vira duplicata: dois arquivos disputando o mesmo caminho na imagem.
OVERLAY_DESKTOP="overlay/includes.chroot/usr/share/applications/install-roseus.desktop"
if [ -e "$OVERLAY_DESKTOP" ]; then
	erro "$OVERLAY_DESKTOP ainda duplica o .desktop fornecido pelo pacote roseus-setup (remova do overlay)"
else
	ok "overlay sem duplicata de install-roseus.desktop"
fi

# --- cutover: Calamares removido do overlay --------------------------------
# O instalador proprio substitui o Calamares; configuracoes e branding antigos
# nao podem voltar para a imagem (T5-02).
for d in \
	overlay/includes.chroot/etc/calamares \
	overlay/includes.chroot/usr/share/calamares
do
	if [ -e "$d" ]; then
		erro "$d ainda existe (Calamares removido no cutover)"
	else
		ok "$d ausente"
	fi
done

# --- metapacote roseus-installer: recommends ------------------------------
# roseus-setup entra em Recommends; calamares sai no cutover.
REC="resources/metapackages/roseus-installer/recommends"
if [ -s "$REC" ]; then
	if grep -qE '^[[:space:]]*calamares([[:space:]]|$)' "$REC" 2>/dev/null; then
		erro "$REC ainda lista calamares"
	else
		ok "$REC sem calamares"
	fi
	if grep -qE '^[[:space:]]*roseus-setup([[:space:]]|$)' "$REC" 2>/dev/null; then
		ok "$REC lista roseus-setup"
	else
		erro "$REC nao lista roseus-setup"
	fi
else
	erro "$REC (ausente ou vazio)"
fi

# --- icone do instalador no gerador de launchers ---------------------------
LAUNCHERS="resources/icons/launchers.py"
if [ -s "$LAUNCHERS" ] &&
   grep -qE '(^|[^[:alnum:]_-])roseus-setup([^[:alnum:]_-]|$)' "$LAUNCHERS" 2>/dev/null; then
	ok "$LAUNCHERS define o icone roseus-setup"
else
	erro "$LAUNCHERS sem roseus-setup"
fi

# --- pkexec na UI ou no build script --------------------------------------
UI_SRC="$SETUP/crates/setup-ui/src"
BUILD_SH="scripts/build-setup-deb.sh"
if [ -d "$UI_SRC" ] || [ -f "$BUILD_SH" ]; then
	pk=0
	if [ -f "$BUILD_SH" ] && grep -q 'pkexec' "$BUILD_SH" 2>/dev/null; then
		pk=1
	fi
	if [ -d "$UI_SRC" ] && grep -rq 'pkexec' "$UI_SRC" 2>/dev/null; then
		pk=1
	fi
	if [ "$pk" -eq 1 ]; then
		ok "pkexec presente no build script ou na UI"
	else
		erro "pkexec ausente em $BUILD_SH e $UI_SRC (fallback de privilegio)"
	fi
else
	aviso "pkexec nao verificado (setup-ui e build-setup-deb.sh ainda ausentes)"
fi

# --- engine: proibido sh -c / bash -c -------------------------------------
ENGINE_SRC="$SETUP/crates/setup-engine/src"
if [ -d "$ENGINE_SRC" ]; then
	hits="$(grep -HrnE \
		'(^|[^[:alnum:]_])(sh|bash)[[:space:]]+-[[:alpha:]]*c([^[:alnum:]_]|$)|"(sh|bash)"[^;]{0,80}"-[[:alpha:]]*c"' \
		"$ENGINE_SRC" --include='*.rs' 2>/dev/null |
		grep -vE '^[^:]+:[0-9]+:[[:space:]]*(//|/\*|\*)' || true)"
	if [ -n "$hits" ]; then
		erro "$ENGINE_SRC usa sh -c/bash -c (proibido; use Command com args sem shell)"
		printf '%s\n' "$hits" | head -20 | sed 's/^/       /'
	else
		ok "$ENGINE_SRC sem sh -c/bash -c"
	fi
else
	aviso "$ENGINE_SRC ausente ainda (onda futura); proibicao de shell nao verificada"
fi

# --- tokens do tema: snapshot e theme.rs em sincronia ----------------------
TOKENS_SCRIPT="scripts/gen-setup-tokens.py"
if [ -s "$TOKENS_SCRIPT" ]; then
	if python3 "$TOKENS_SCRIPT" --check >/dev/null 2>&1; then
		ok "tokens do setup em sincronia ($TOKENS_SCRIPT --check)"
	else
		erro "tokens do setup divergentes (rode python3 $TOKENS_SCRIPT --check)"
		python3 "$TOKENS_SCRIPT" --check 2>&1 | sed 's/^/       /' || true
	fi
else
	erro "$TOKENS_SCRIPT (ausente ou vazio)"
fi

# --- scripts/build-setup-deb.sh: sintaxe ----------------------------------
if [ -f "$BUILD_SH" ]; then
	if bash -n "$BUILD_SH" 2>/dev/null; then
		ok "$BUILD_SH (sintaxe bash)"
	else
		erro "$BUILD_SH (bash -n falhou)"
		bash -n "$BUILD_SH" || true
	fi
else
	aviso "$BUILD_SH ausente ainda (T1-08/T5)"
fi

# --- .deb do instalador, se existir ---------------------------------------
shopt -s nullglob
debs=(overlay/packages.chroot/roseus-setup_*.deb)
shopt -u nullglob

if [ "${#debs[@]}" -eq 0 ]; then
	erro "overlay/packages.chroot/roseus-setup_${VER}_amd64.deb ausente"
	printf '      para gerar: make setup (o CI ja gera; verify nao compila Rust)\n'
elif [ "${#debs[@]}" -gt 1 ]; then
	erro "overlay/packages.chroot/roseus-setup_*.deb tem ${#debs[@]} arquivos (esperado 1): ${debs[*]}"
else
	deb="${debs[0]}"
	ok "$deb"

	esperado="overlay/packages.chroot/roseus-setup_${VER}_amd64.deb"
	if [ "$deb" = "$esperado" ]; then
		ok "nome do .deb casa com VERSION"
	else
		erro "nome do .deb e' $deb; esperado $esperado"
	fi

	if ! command -v dpkg-deb >/dev/null 2>&1; then
		erro "dpkg-deb ausente; nao foi possivel inspecionar $deb"
	else
		pkg="$(dpkg-deb -f "$deb" Package 2>/dev/null || true)"
		debver="$(dpkg-deb -f "$deb" Version 2>/dev/null || true)"
		arch="$(dpkg-deb -f "$deb" Architecture 2>/dev/null || true)"
		[ "$pkg" = "roseus-setup" ] && ok "control: Package=roseus-setup" \
			|| erro "control: Package='$pkg' (esperado roseus-setup)"
		[ "$debver" = "$VER" ] && ok "control: Version=$debver == VERSION" \
			|| erro "control: Version='$debver'; VERSION=$VER"
		[ "$arch" = "amd64" ] && ok "control: Architecture=amd64" \
			|| erro "control: Architecture='$arch' (esperado amd64)"

		deps_raw="$(dpkg-deb -f "$deb" Depends 2>/dev/null || true)"
		deps="$(printf '%s' "$deps_raw" | tr ',\n' '  ' | sed 's/  */ /g')"
		faltam=""
		for dep in pkexec parted gdisk dosfstools e2fsprogs xfsprogs btrfs-progs \
			f2fs-tools cryptsetup lvm2 mdadm squashfs-tools rsync util-linux \
			grub-common grub2-common grub-pc-bin grub-efi-amd64-bin \
			efibootmgr os-prober
		do
			case " $deps " in
				*" $dep "*) ;;
				*) faltam="$faltam $dep" ;;
			esac
		done
		if [ -z "$faltam" ]; then
			ok "control: Depends contem todas as ferramentas obrigatorias"
		else
			erro "control: Depends sem:${faltam}"
		fi
		case " $deps " in
			*" pkexec "*) ok "control: Depends inclui pkexec" ;;
			*) erro "control: Depends sem pkexec" ;;
		esac

		listing="$(dpkg-deb -c "$deb" 2>/dev/null || true)"
		for path in \
			./usr/bin/roseus-setup \
			./usr/libexec/roseus-setup-engine \
			./usr/share/applications/install-roseus.desktop \
			./usr/share/icons/hicolor/scalable/apps/roseus-setup.svg \
			./usr/share/roseus-setup/version
		do
			case "$listing" in
				*" $path"*) ok "deb contem $path" ;;
				*) erro "deb sem $path" ;;
			esac
		done

		marker="$(dpkg-deb --fsys-tarfile "$deb" 2>/dev/null |
			tar -xO ./usr/share/roseus-setup/version 2>/dev/null || true)"
		marker="$(printf '%s' "$marker" | tr -d '[:space:]')"
		if [ "$marker" = "$VER" ]; then
			ok "marcador usr/share/roseus-setup/version == $VER"
		else
			erro "marcador de versao no deb='$marker'; VERSION=$VER"
		fi

		desk="$(dpkg-deb --fsys-tarfile "$deb" 2>/dev/null |
			tar -xO ./usr/share/applications/install-roseus.desktop 2>/dev/null || true)"
		if [[ $'\n'"$desk"$'\n' == *$'\nExec=roseus-setup\n'* ]] &&
		   [[ $'\n'"$desk"$'\n' == *$'\nIcon=roseus-setup\n'* ]]; then
			ok "desktop dentro do deb: Exec=roseus-setup, Icon=roseus-setup"
		else
			erro "desktop dentro do deb sem Exec=roseus-setup e Icon=roseus-setup"
		fi
	fi
fi

exit "$fail"
