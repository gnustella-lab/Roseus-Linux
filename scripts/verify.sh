#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fail=0
check_file() {
	if [ -s "$1" ]; then
		printf 'ok    %s\n' "$1"
	else
		printf 'FALHA %s (ausente ou vazio)\n' "$1"
		fail=1
	fi
}

check_file VERSION
check_file CODENAME
check_file auto/config
check_file docker/Dockerfile

for f in overlay/package-lists/*.list.chroot; do
	check_file "$f"
done

# O Roseus Calculator entra na imagem como .deb local (config/packages.chroot).
# Sem ele a imagem fica sem calculadora nenhuma.
shopt -s nullglob
calc_debs=(overlay/packages.chroot/roseus-calculator_*.deb)
if [ ${#calc_debs[@]} -eq 1 ]; then
	printf 'ok    %s (deb do Roseus Calculator)\n' "${calc_debs[0]}"
	# Nao encadeie `dpkg-deb | grep -q` sob pipefail: o grep sai no primeiro
	# match, o dpkg-deb leva SIGPIPE e a condicao fica falsa com o pacote bom.
	# Este bloco reprovou o calculator 0.3.4 dizendo "control ilegivel" com o
	# control perfeitamente legivel.
	calc_ctl=$(mktemp)
	dpkg-deb -f "${calc_debs[0]}" Package Conflicts Provides >"$calc_ctl" 2>/dev/null || true
	if grep -q 'roseus-calculator' "$calc_ctl"; then
		rm -f "$calc_ctl"
		printf 'ok    %s (control legivel)\n' "${calc_debs[0]}"
	else
		rm -f "$calc_ctl"
		printf 'FALHA %s (control ilegivel)\n' "${calc_debs[0]}"
		fail=1
	fi

	# A versao que o APP compilou, nao a que o control declara.
	# O binario sai com `strip = true` e o linker descarta a string de
	# env!("CARGO_PKG_VERSION"), entao o .deb carrega um marcador em
	# usr/share/roseus-calculator/version. Foi assim que um pacote rotulado
	# 1:0.3.4 com codigo 0.3.3 dentro passou por todo mundo.
	calc_ext=$(mktemp -d)
	dpkg-deb -x "${calc_debs[0]}" "$calc_ext" 2>/dev/null || true
	calc_marker="$calc_ext/usr/share/roseus-calculator/version"
	# $ver so e definida mais abaixo neste script; aqui lemos o VERSION direto
	calc_ver_esperada="$(cat VERSION 2>/dev/null | tr -d '[:space:]')"
	if [ -s "$calc_marker" ]; then
		calc_app_ver="$(tr -d '[:space:]' < "$calc_marker")"
		if [ "$calc_app_ver" = "$calc_ver_esperada" ]; then
			printf 'ok    calc: o app declara %s == VERSION\n' "$calc_app_ver"
		else
			printf 'FALHA calc: o app dentro do .deb declara %s, VERSION em %s\n' \
				"$calc_app_ver" "$calc_ver_esperada"
			fail=1
		fi
	else
		printf 'FALHA %s: sem usr/share/roseus-calculator/version (regenere o .deb)\n' \
			"${calc_debs[0]}"
		fail=1
	fi
	rm -rf "$calc_ext"
else
	printf 'FALHA overlay/packages.chroot/roseus-calculator_*.deb (%d arquivos; esperado 1)\n' "${#calc_debs[@]}"
	# O .deb e artefato de build, nao arquivo versionado: em CI ele sai do passo
	# "Gerar os .deb dos apps Rust" (scripts/build-welcome-deb.sh chama
	# scripts/build-calculator-deb.sh quando GITHUB_ACTIONS=true), antes da
	# checagem de pacote. Num host com toolchain, make calculator gera o mesmo.
	printf '      para gerar: make calculator (o CI ja gera; verify nao compila Rust)\n'
	fail=1
fi

# O Flectar Mail e o cliente de email da imagem e entra pelo mesmo caminho:
# .deb local em packages.chroot. Sem ele a imagem fica sem cliente de email.
flectar_debs=(overlay/packages.chroot/flectar-mail_*.deb)
if [ ${#flectar_debs[@]} -eq 1 ]; then
	printf 'ok    %s (deb do Flectar Mail)\n' "${flectar_debs[0]}"
	# mesmo motivo do bloco do calculator: dpkg-deb | grep -q sob pipefail
	flec_ctl=$(mktemp)
	dpkg-deb -f "${flectar_debs[0]}" Package Version >"$flec_ctl" 2>/dev/null || true
	if grep -qx 'Package: flectar-mail' "$flec_ctl"; then
		rm -f "$flec_ctl"
		printf 'ok    %s (control legivel)\n' "${flectar_debs[0]}"
	else
		rm -f "$flec_ctl"
		printf 'FALHA %s (control ilegivel ou pacote errado)\n' "${flectar_debs[0]}"
		fail=1
	fi
else
	printf 'FALHA overlay/packages.chroot/flectar-mail_*.deb (%d arquivos; esperado 1)\n' "${#flectar_debs[@]}"
	fail=1
fi

voltar_deb="overlay/packages.chroot/roseus-voltar_$(cat VERSION)_amd64.deb"
if [ -s "$voltar_deb" ]; then
	voltar_lista="$(dpkg-deb -c "$voltar_deb")"
	for path in usr/bin/roseus-voltar usr/bin/roseus-voltar-gui \
		etc/apt/apt.conf.d/05roseus-voltar etc/grub.d/41_roseus_voltar \
		usr/share/polkit-1/actions/org.roseus.voltar.policy; do
		if grep -q " \./$path\$" <<<"$voltar_lista"; then
			printf 'ok    roseus-voltar contem /%s\n' "$path"
		else
			printf 'FALHA %s sem /%s\n' "$voltar_deb" "$path"
			fail=1
		fi
	done
else
	printf 'FALHA %s (ausente; make voltar)\n' "$voltar_deb"
	fail=1
fi

# Tema, ilha e configuracoes chegam a imagem por pacote; auto/config para se
# eles faltarem. Sem rsvg-convert (host sem librsvg2-bin) so avisa: o CI tem.
if command -v rsvg-convert >/dev/null 2>&1; then
	if ./scripts/build-system-debs.sh >/dev/null 2>&1; then
		printf 'ok    pacotes roseus-theme, roseus-island e roseus-settings gerados\n'
	else
		printf 'FALHA scripts/build-system-debs.sh (nao gerou os .deb)\n'
		fail=1
	fi
else
	printf 'aviso: rsvg-convert ausente; pacotes do sistema nao gerados\n'
fi

# Uma chave de terceiros em trusted.gpg.d assina qualquer repositorio.
for repo in roseus helium; do
	if grep -q "signed-by=/usr/share/keyrings/$repo-archive-keyring.asc" \
		"overlay/archives/$repo.list.binary" 2>/dev/null; then
		printf 'ok    %s: chave restrita ao proprio repositorio\n' "$repo"
	else
		printf 'FALHA overlay/archives/%s.list.binary nao aponta para /usr/share/keyrings\n' "$repo"
		fail=1
	fi
done

# Os metapacotes sao gerados por scripts/build-metapackages.sh e ignorados pelo
# git, entao precisam existir em disco antes do lb build. Gerar aqui (e barato e
# deterministico) em vez de exigir que o chamador rode na ordem certa: o
# workflow roda este verify ANTES do build.sh, que e quem os geraria.
if ./scripts/build-metapackages.sh >/dev/null 2>&1; then
	printf 'ok    metapacotes gerados\n'
else
	printf 'FALHA scripts/build-metapackages.sh (nao gerou os .deb)\n'
	fail=1
fi

for meta in desktop dev installer; do
	meta_debs=(overlay/packages.chroot/"roseus-${meta}"_*_all.deb)
	if [ ${#meta_debs[@]} -eq 1 ]; then
		if [ "$(dpkg-deb -f "${meta_debs[0]}" Package 2>/dev/null)" = "roseus-${meta}" ]; then
			printf 'ok    %s (metapacote)\n' "${meta_debs[0]}"
		else
			printf 'FALHA %s (control ilegivel ou pacote errado)\n' "${meta_debs[0]}"
			fail=1
		fi
	else
		printf 'FALHA overlay/packages.chroot/roseus-%s_*_all.deb (%d arquivos; esperado 1)\n' \
			"$meta" "${#meta_debs[@]}"
		fail=1
	fi
done

# Valida a estrutura dos metapacotes sem rede e sem escrever nada. Pega lista
# malformada antes de o lb build reclamar.
if ./scripts/build-metapackages.sh --check >/dev/null 2>&1; then
	printf 'ok    metapacotes consistentes com resources/metapackages/\n'
else
	printf 'FALHA metapacote invalido (rode ./scripts/build-metapackages.sh --check)\n'
	fail=1
fi

# O Thunderbird foi substituido pelo Flectar Mail. Se ele voltar para uma lista
# de pacotes, a imagem passa a ter dois clientes e o padrao fica ambiguo.
if grep -rqE '^thunderbird(-l10n-[a-z-]+)?$' overlay/package-lists/; then
	printf 'FALHA thunderbird ainda esta nas listas de pacotes\n'
	fail=1
else
	printf 'ok    thunderbird removido das listas\n'
fi

if grep -qE '^x-scheme-handler/mailto=com\.flectar\.mail\.desktop$' \
	overlay/includes.chroot/etc/xdg/mimeapps.list 2>/dev/null; then
	printf 'ok    mailto aponta para o Flectar Mail\n'
else
	printf 'FALHA mailto nao aponta para com.flectar.mail.desktop\n'
	fail=1
fi

# O Flectar so aceita mailto: na linha de comando (mailto_links::launch_links
# descarta caminhos) e nao importa .ics avulso. Declarar esses tipos faria o
# menu "Abrir com" oferecer o cliente e o clique nao fazer nada.
for unsupported in message/rfc822 text/calendar; do
	if grep -qE "^${unsupported}=com\.flectar\.mail\.desktop" \
		overlay/includes.chroot/etc/xdg/mimeapps.list 2>/dev/null; then
		printf 'FALHA %s declarado para o Flectar, que nao abre arquivo por argumento\n' "$unsupported"
		fail=1
	else
		printf 'ok    %s nao declarado (o app nao trata)\n' "$unsupported"
	fi
done

# O cache de aplicativos NAO precisa de hook: desktop-file-utils declara
# `interest-noawait /usr/share/applications` e o dpkg dispara o postinst dele
# quando um .desktop e instalado, rodando update-desktop-database. Verificado no
# desktop-file-utils 0.28-1 do trixie, que esta na imagem.
# Procura uma INVOCACAO, nao uma mencao em comentario: remove as linhas que
# comecam com # e depois procura o comando no que sobrou.
if grep -rhs 'update-desktop-database' overlay/hooks/normal/ 2>/dev/null |
	sed 's/#.*//' | grep -q 'update-desktop-database'; then
	printf 'FALHA hook rodando update-desktop-database (desktop-file-utils ja tem trigger)\n'
	fail=1
else
	printf 'ok    nenhum hook redundante de update-desktop-database\n'
fi

# O repositorio APT entra na imagem por overlay/archives e permanece no
# sistema instalado. O keyring tem de ser armored para o live-build copiar
# como .asc, e o signed-by tem de casar com esse nome.
if grep -q 'BEGIN PGP PUBLIC KEY BLOCK' overlay/archives/roseus.key.chroot 2>/dev/null; then
	printf 'ok    overlay/archives/roseus.key.chroot (chave pgp)\n'
else
	printf 'FALHA overlay/archives/roseus.key.chroot (chave pgp ausente)\n'
	fail=1
fi
if grep -q 'signed-by=/etc/apt/trusted.gpg.d/roseus.key.chroot.asc' \
	overlay/archives/roseus.list.chroot 2>/dev/null; then
	printf 'ok    overlay/archives/roseus.list.chroot (signed-by casa com a chave)\n'
else
	printf 'FALHA overlay/archives/roseus.list.chroot nao aponta para roseus.key.chroot.asc\n'
	fail=1
fi

# A versao do metapacote no .deb tem de casar com VERSION: o apt nao rebaixa,
# entao publicar o repo antes do bump deixa o sistema instalado para sempre
# atras, sem mensagem de erro.
ver="$(cat VERSION 2>/dev/null || true)"
for meta in desktop dev installer; do
	meta_deb=$(ls overlay/packages.chroot/roseus-${meta}_*_all.deb 2>/dev/null | head -1)
	[ -n "$meta_deb" ] || continue
	deb_ver="$(dpkg-deb -f "$meta_deb" Version 2>/dev/null || true)"
	if [ "$deb_ver" = "$ver" ]; then
		printf 'ok    roseus-%s %s == VERSION\n' "$meta" "$deb_ver"
	else
		printf 'FALHA roseus-%s: .deb em %s, VERSION em %s\n' "$meta" "$deb_ver" "$ver"
		fail=1
	fi
done

# Se o repo ja foi publicado, exige .nojekyll e a arvore assinada. Sem
# .nojekyll o Pages roda Jekyll e descarta caminhos com _ ou .
if [ -d docs/apt ]; then
	if [ -f docs/.nojekyll ]; then
		printf 'ok    docs/.nojekyll presente\n'
	else
		printf 'FALHA docs/apt existe mas docs/.nojekyll nao (Pages rodaria Jekyll)\n'
		fail=1
	fi
	if [ -f docs/apt/dists/roseus/InRelease ]; then
		printf 'ok    docs/apt/dists/roseus/InRelease presente\n'
	else
		printf 'FALHA docs/apt sem InRelease assinado\n'
		fail=1
	fi
fi

if grep -q 'packages.chroot' auto/config; then
	printf 'ok    auto/config copia packages.chroot\n'
else
	printf 'FALHA auto/config nao copia packages.chroot (o deb nunca chega ao chroot)\n'
	fail=1
fi

if grep -q "exec='roseus-calculator'" \
	overlay/includes.chroot/etc/dconf/db/local.d/00-roseus 2>/dev/null; then
	printf 'ok    dconf aponta o atalho para roseus-calculator\n'
else
	printf 'FALHA dconf nao aponta org.cinnamon.desktop.default-applications.calculator\n'
	fail=1
fi

for f in \
	overlay/includes.chroot/usr/share/backgrounds/roseus/roseus-seda.png \
	overlay/includes.chroot/usr/share/backgrounds/roseus/roseus-wallpaper.png \
	overlay/bootloaders/grub-pc/splash.png \
	overlay/bootloaders/syslinux_common/splash.png \
	overlay/includes.chroot/boot/grub/roseus-wallpaper.png \
	overlay/includes.chroot/etc/default/grub.d/10-roseus.cfg \
	overlay/includes.chroot/etc/xdg/mimeapps.list \
	overlay/archives/helium.list.chroot \
	overlay/archives/helium.key.chroot; do
	check_file "$f"
done

# No sistema instalado, o 05_debian_theme so troca o fundo quando
# GRUB_BACKGROUND aponta para um arquivo existente.
if grep -qF 'GRUB_BACKGROUND="/boot/grub/roseus-wallpaper.png"' \
	overlay/includes.chroot/etc/default/grub.d/10-roseus.cfg 2>/dev/null; then
	printf 'ok    grub.d/10-roseus.cfg define GRUB_BACKGROUND\n'
else
	printf 'FALHA grub.d/10-roseus.cfg sem GRUB_BACKGROUND="/boot/grub/roseus-wallpaper.png"\n'
	fail=1
fi

if grep -q 'BEGIN PGP PUBLIC KEY BLOCK' overlay/archives/helium.key.chroot; then
	printf 'ok    overlay/archives/helium.key.chroot (chave pgp)\n'
else
	printf 'FALHA overlay/archives/helium.key.chroot (chave pgp ausente)\n'
	fail=1
fi

if grep -q '^helium-bin$' overlay/package-lists/40-roseus-apps.list.chroot; then
	printf 'ok    helium-bin na lista de apps\n'
else
	printf 'FALHA helium-bin ausente da lista de apps\n'
	fail=1
fi

if grep -rq '^firefox-esr' overlay/package-lists/; then
	printf 'FALHA firefox-esr ainda esta nas listas\n'
	fail=1
else
	printf 'ok    firefox-esr removido\n'
fi

while IFS= read -r script; do
	if bash -n "$script"; then
		printf 'ok    %s (sintaxe)\n' "$script"
	else
		fail=1
	fi
done < <(find scripts auto -type f \( -name '*.sh' -o -path 'auto/config' \))

while IFS= read -r hook; do
	if sh -n "$hook"; then
		printf 'ok    %s (sintaxe sh)\n' "$hook"
	else
		fail=1
	fi
done < <(find overlay/hooks -type f -name '*.hook.chroot*')

if python3 -c 'import sys; compile(open(sys.argv[1]).read(), sys.argv[1], "exec")' scripts/gen-assets.py; then
	printf 'ok    scripts/gen-assets.py (sintaxe)\n'
else
	fail=1
fi

# O Calamares foi removido no cutover (T5-02); nao ha mais arquivos/YAML de
# configuracao dele para validar aqui. O instalador proprio roseus-setup e
# validado em scripts/checks/setup.sh, chamado explicitamente mais abaixo.

# ---------------------------------------------------------------------------
# 0.3.0 — experiencia de primeiro boot
#
# O que da para provar SEM construir o ISO mora aqui. Cada area que cresceu
# nesta release ganhou um fragmento proprio em scripts/checks/ (theme.sh,
# icons.sh, welcome.sh, flatpak.sh, secureboot.sh, setup.sh) com a
# validacao profunda; este bloco guarda os invariantes que um release nao pode
# quebrar em silencio, com a mensagem dizendo o que quebrou e por que importa.
# ---------------------------------------------------------------------------

# O roseus-welcome e o app de primeiro boot e entra como .deb local, igual ao
# Calculator e ao Flectar. Dois .debs do mesmo pacote no diretorio fariam o apt
# escolher o de maior versao em silencio, e ninguem saberia qual foi para a
# imagem.
welcome_debs=()
for deb in overlay/packages.chroot/roseus-welcome_*.deb; do
	[ -f "$deb" ] && welcome_debs+=("$deb")
done
if [ ${#welcome_debs[@]} -eq 1 ]; then
	printf 'ok    %s (deb do roseus-welcome)\n' "${welcome_debs[0]}"
	welcome_pkg="$(dpkg-deb -f "${welcome_debs[0]}" Package 2>/dev/null || true)"
	welcome_ver="$(dpkg-deb -f "${welcome_debs[0]}" Version 2>/dev/null || true)"
	if [ "$welcome_pkg" = "roseus-welcome" ]; then
		printf 'ok    roseus-welcome (control: Package)\n'
	else
		printf 'FALHA %s: control diz Package=%s, esperado roseus-welcome\n' \
			"${welcome_debs[0]}" "${welcome_pkg:-<vazio>}"
		fail=1
	fi
	# Relacional de proposito: na proxima release o .deb e o VERSION sobem
	# juntos, e o que importa e eles casarem. Comparar com o literal '0.3.0'
	# faria o verify mentir na 0.3.1.
	if [ -n "$welcome_ver" ] && [ "$welcome_ver" = "$ver" ]; then
		printf 'ok    roseus-welcome %s == VERSION\n' "$welcome_ver"
	else
		printf 'FALHA roseus-welcome: .deb em %s, VERSION em %s\n' \
			"${welcome_ver:-<ilegivel>}" "$ver"
		fail=1
	fi
else
	printf 'FALHA overlay/packages.chroot/roseus-welcome_*.deb (%d arquivos; esperado 1)\n' \
		"${#welcome_debs[@]}"
	fail=1
fi

# Os apps Rust proprios que SUBSTITUEM um pacote do Debian entram como .deb
# local e sao checados em bloco: para cada um, o .deb existe sozinho no
# overlay, o control casa, a versao casa com o VERSION, o binario esta dentro
# do pacote, e o metapacote lista o nosso em vez do que ele substitui.
#
# A tabela e "nosso_pacote:substituido". Acrescentar um app aqui e o que faz o
# verify cobrir o substituto — o metapacote sozinho nao denuncia a troca
# esquecida.
apps_rust="roseus-monitor:gnome-system-monitor roseus-disk:baobab"
for par in $apps_rust; do
	nosso=${par%%:*}
	subst=${par##*:}

	debs=()
	for deb in overlay/packages.chroot/"${nosso}"_*.deb; do
		[ -f "$deb" ] && debs+=("$deb")
	done
	if [ ${#debs[@]} -ne 1 ]; then
		printf 'FALHA overlay/packages.chroot/%s_*.deb (%d arquivos; esperado 1)\n' \
			"$nosso" "${#debs[@]}"
		fail=1
		continue
	fi
	printf 'ok    %s (deb do %s)\n' "${debs[0]}" "$nosso"

	pkg="$(dpkg-deb -f "${debs[0]}" Package 2>/dev/null || true)"
	ver_deb="$(dpkg-deb -f "${debs[0]}" Version 2>/dev/null || true)"
	if [ "$pkg" = "$nosso" ]; then
		printf 'ok    %s (control: Package)\n' "$nosso"
	else
		printf 'FALHA %s: control diz Package=%s, esperado %s\n' \
			"${debs[0]}" "${pkg:-<vazio>}" "$nosso"
		fail=1
	fi
	if [ -n "$ver_deb" ] && [ "$ver_deb" = "$ver" ]; then
		printf 'ok    %s %s == VERSION\n' "$nosso" "$ver_deb"
	else
		printf 'FALHA %s: .deb em %s, VERSION em %s\n' \
			"$nosso" "${ver_deb:-<ilegivel>}" "$ver"
		fail=1
	fi

	# o binario tem de estar dentro do pacote, nao so o control.
	# Lista UMA vez para arquivo e busca nele: `dpkg-deb -c | grep -q` sob
	# `set -o pipefail` faz o dpkg-deb levar SIGPIPE (141) quando o grep sai no
	# primeiro match, e a condicao fica falsa com o arquivo presente. Foi esse
	# o falso negativo que este bloco produziu na primeira versao.
	lista=$(mktemp)
	dpkg-deb -c "${debs[0]}" >"$lista" 2>/dev/null || true
	if grep -q "\./usr/bin/${nosso}\$" "$lista"; then
		printf 'ok    %s (usr/bin/%s no pacote)\n' "$nosso" "$nosso"
	else
		printf 'FALHA %s: /usr/bin/%s ausente do pacote\n' "${debs[0]}" "$nosso"
		fail=1
	fi
	rm -f "$lista"

	# O roseus-monitor instala o proprio icone no hicolor do pacote: o Exec do
	# .desktop aponta para Icon=org.roseus.Monitor e, sem o arquivo, o menu cai
	# no icone generico (ou no herdado do hicolor). So o monitor carrega icone
	# no .deb; o disk usa o do tema, por isso a checagem e' por pacote.
	if [ "$nosso" = "roseus-monitor" ]; then
		lista_icone=$(mktemp)
		dpkg-deb -c "${debs[0]}" >"$lista_icone" 2>/dev/null || true
		if grep -q "\./usr/share/icons/hicolor/scalable/apps/org\.roseus\.Monitor\.svg\$" "$lista_icone"; then
			printf 'ok    %s (icone em hicolor no pacote)\n' "$nosso"
		else
			printf 'FALHA %s: /usr/share/icons/hicolor/scalable/apps/org.roseus.Monitor.svg ausente do pacote\n' \
				"${debs[0]}"
			fail=1
		fi
		rm -f "$lista_icone"
	fi

	# o metapacote nao pode puxar o pacote do Debian junto: os dois instalados
	# abririam janelas diferentes para a mesma tarefa
	if grep -qx "$subst" resources/metapackages/roseus-desktop/packages 2>/dev/null; then
		printf 'FALHA resources/metapackages/roseus-desktop/packages ainda lista %s\n' "$subst"
		fail=1
	elif grep -qx "$nosso" resources/metapackages/roseus-desktop/packages 2>/dev/null; then
		printf 'ok    roseus-desktop lista %s e nao o %s\n' "$nosso" "$subst"
	else
		printf 'FALHA resources/metapackages/roseus-desktop/packages nao lista %s\n' "$nosso"
		fail=1
	fi
done

# o metapacote nao pode puxar o gnome-system-monitor junto: os dois abririam
# janelas diferentes para a mesma tarefa
if grep -qx 'gnome-system-monitor' resources/metapackages/roseus-desktop/packages 2>/dev/null; then
	printf 'FALHA resources/metapackages/roseus-desktop/packages ainda lista gnome-system-monitor\n'
	fail=1
elif grep -qx 'roseus-monitor' resources/metapackages/roseus-desktop/packages 2>/dev/null; then
	printf 'ok    roseus-desktop lista roseus-monitor e nao o gnome-system-monitor\n'
else
	printf 'FALHA resources/metapackages/roseus-desktop/packages nao lista roseus-monitor\n'
	fail=1
fi

# O .deb e gerado a partir de resources/welcome/. Sem o Cargo.toml versionado,
# o .deb na imagem e um binario orfao: o CI nao tem o que compilar e ninguem
# consegue reproduzir o que foi distribuido. Exige o BINARIO roseus-welcome,
# nao so o pacote: e o nome que o Exec= do .desktop chama.
if [ -s resources/welcome/Cargo.toml ]; then
	if ! python3 - <<'PY'
import sys

try:
    import tomllib
except ModuleNotFoundError:  # Python < 3.11
    print("FALHA python3 sem tomllib; impossivel ler resources/welcome/Cargo.toml")
    raise SystemExit(1)

with open("resources/welcome/Cargo.toml", "rb") as handle:
    data = tomllib.load(handle)

nomes = {data.get("package", {}).get("name")}
nomes |= {bin_.get("name") for bin_ in data.get("bin", [])}

if "roseus-welcome" in nomes:
    print("ok    resources/welcome/Cargo.toml declara o binario roseus-welcome")
    raise SystemExit(0)

print("FALHA resources/welcome/Cargo.toml nao declara o binario roseus-welcome "
      "(nem package.name nem [[bin]]); Exec=roseus-welcome nao existiria")
raise SystemExit(1)
PY
	then
		fail=1
	fi
else
	printf 'FALHA resources/welcome/Cargo.toml (ausente ou vazio)\n'
	fail=1
fi

# O index.theme e o contrato entre o tema e o Cinnamon: os nomes em
# GtkTheme/IconTheme sao o que o seletor de temas grava no dconf. Se apontarem
# para outro tema, a sessao abre com a cara do Mint e o Roseus nunca aparece,
# mesmo com todo o CSS no lugar.
THEME_DIR="overlay/includes.chroot/usr/share/themes/Roseus"
if [ -s "$THEME_DIR/index.theme" ]; then
	printf 'ok    %s/index.theme\n' "$THEME_DIR"
	for chave in IconTheme GtkTheme; do
		if grep -qE "^${chave}=Roseus\$" "$THEME_DIR/index.theme"; then
			printf 'ok    index.theme %s=Roseus\n' "$chave"
		else
			printf 'FALHA %s/index.theme sem %s=Roseus (a sessao cai no tema padrao)\n' \
				"$THEME_DIR" "$chave"
			fail=1
		fi
	done
else
	printf 'FALHA %s/index.theme (ausente ou vazio)\n' "$THEME_DIR"
	fail=1
fi
# As quatro pastas sao procuradas por NOME pelo Cinnamon e pelo GTK; o conteudo
# de cada uma (cinnamon.css, gtk.css, metacity-theme-3.xml) e validado em
# scripts/checks/theme.sh, que e o dono daquela area.
for sub in cinnamon gtk-3.0 gtk-4.0 metacity-1; do
	if [ -d "$THEME_DIR/$sub" ]; then
		printf 'ok    %s/%s/\n' "$THEME_DIR" "$sub"
	else
		printf 'FALHA %s/%s/ (ausente; o Cinnamon ignora o tema)\n' "$THEME_DIR" "$sub"
		fail=1
	fi
done

# Herdar nao e preguica: nenhum tema cobre 100% dos icones do freedesktop, e
# sem Inherits o primeiro icone nao desenhado vira quadrado branco no menu.
ICONS_DIR="overlay/includes.chroot/usr/share/icons/Roseus"
if [ -s "$ICONS_DIR/index.theme" ]; then
	printf 'ok    %s/index.theme\n' "$ICONS_DIR"
	if grep -qE '^Inherits=[^[:space:]]' "$ICONS_DIR/index.theme"; then
		printf 'ok    icon theme Roseus herda de outro tema (Inherits)\n'
	else
		printf 'FALHA %s/index.theme sem Inherits= (icone nao desenhado vira quadrado branco)\n' \
			"$ICONS_DIR"
		fail=1
	fi
else
	printf 'FALHA %s/index.theme (ausente ou vazio)\n' "$ICONS_DIR"
	fail=1
fi

# O slideshow do Calamares foi removido junto com o Calamares no cutover
# (T5-02). O instalador roseus-setup tem UI propria, validada em
# scripts/checks/setup.sh (chamado abaixo).

# Secure Boot nesta release e documentacao, nao automacao (assinar exigiria
# guardar uma chave MOK no build). Entao o que o release pode exigir e que o
# documento exista de verdade: um stub de 200 bytes nao ensina ninguem a lidar
# com a tela azul do shim. O conteudo e checado em scripts/checks/secureboot.sh.
if [ -s docs/SECURE-BOOT.md ]; then
	sb_bytes="$(wc -c < docs/SECURE-BOOT.md | tr -d '[:space:]')"
	if [ "$sb_bytes" -gt 2048 ]; then
		printf 'ok    docs/SECURE-BOOT.md (%d bytes)\n' "$sb_bytes"
	else
		printf 'FALHA docs/SECURE-BOOT.md tem %d bytes (esperado > 2048; stub nao cobre MOK)\n' \
			"$sb_bytes"
		fail=1
	fi
else
	printf 'FALHA docs/SECURE-BOOT.md (ausente ou vazio)\n'
	fail=1
fi

# O .flatpakrepo e copiado do Flathub e traz a GPGKey do repositorio. Sem ela o
# flatpak recusa o remote ("sem chave publica") e o gnome-software abre sem
# fonte nenhuma — o usuario ve uma loja vazia e conclui que a distro nao tem
# loja.
FLATHUB_REPO="overlay/includes.chroot/etc/flatpak/remotes.d/flathub.flatpakrepo"
if [ -s "$FLATHUB_REPO" ]; then
	printf 'ok    %s\n' "$FLATHUB_REPO"
	if grep -q '^GPGKey=' "$FLATHUB_REPO"; then
		printf 'ok    flathub.flatpakrepo tem GPGKey\n'
	else
		printf 'FALHA %s sem GPGKey= (o flatpak recusa o remote)\n' "$FLATHUB_REPO"
		fail=1
	fi
else
	printf 'FALHA %s (ausente ou vazio; a loja abre sem o Flathub)\n' "$FLATHUB_REPO"
	fail=1
fi

# ---------------------------------------------------------------------------
# Instalador proprio: roseus-setup
#
# O roseus-setup substitui o Calamares. O fragmento scripts/checks/setup.sh
# cobre .deb, versao, .desktop, icone, engine sem shell, tokens e ausencia de
# resquicios do Calamares. Executado aqui explicitamente para o check aparecer
# sempre no log do verify; o loop de fragmentos abaixo pula este arquivo para
# nao roda-lo duas vezes.
# ---------------------------------------------------------------------------
if [ -s scripts/checks/setup.sh ]; then
	printf '\n== scripts/checks/setup.sh ==\n'
	if bash scripts/checks/setup.sh; then
		printf 'ok    scripts/checks/setup.sh (fragmento)\n'
	else
		printf 'FALHA scripts/checks/setup.sh (fragmento saiu != 0)\n'
		fail=1
	fi
else
	printf 'FALHA scripts/checks/setup.sh (ausente)\n'
	fail=1
fi

# ---------------------------------------------------------------------------
# Fragmentos por area
#
# Cada agente que adiciona funcionalidade deixa um scripts/checks/<area>.sh
# (contrato em INTERFACES.md): sai 0 = ok, != 0 = falha, e escreve uma linha
# por checagem no formato 'ok    '/'FALHA '. Um arquivo so para todo mundo
# daria 10 agentes editando as mesmas linhas ao mesmo tempo; um fragmento por
# area conflita so quando duas areas mudam juntas, e a mensagem de falha ja
# diz de quem e o problema.
#
# Ordem alfabetica para a saida ser estavel entre runs e entre maquinas —
# diff de log so mostra o que mudou de verdade. LC_ALL=C porque a colacao do
# locale muda a ordem de '_' e '.' e o mesmo repo geraria logs diferentes em
# pt_BR e no container do CI. Executa com `bash`, nao direto: o fragmento nao
# precisa de bit de execucao, e um arquivo criado agora no checkout do CI nao
# teria.
# ---------------------------------------------------------------------------
checks=()
for check in scripts/checks/*.sh; do
	[ "$check" = "scripts/checks/setup.sh" ] && continue
	[ -f "$check" ] && checks+=("$check")
done
if [ ${#checks[@]} -eq 0 ]; then
	printf 'aviso: nenhum fragmento em scripts/checks/\n'
else
	while IFS= read -r check; do
		printf '\n== %s ==\n' "$check"
		if bash "$check"; then
			printf 'ok    %s (fragmento)\n' "$check"
		else
			printf 'FALHA %s (fragmento saiu != 0)\n' "$check"
			fail=1
		fi
	done < <(printf '%s\n' "${checks[@]}" | LC_ALL=C sort)
fi

if [ "$fail" -ne 0 ]; then
	echo "verificacao falhou" >&2
	exit 1
fi

echo "verificacao concluida"
