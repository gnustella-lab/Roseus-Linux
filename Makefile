VERSION := $(shell cat VERSION)
ISO := dist/roseus-$(VERSION)-amd64.iso
PYTHON ?= python3

.PHONY: all assets welcome monitor theme config build verify test boot-test release-check clean distclean help calculator flectar metapackages disk voltar ambiente setup system

all: build

assets:
	$(PYTHON) scripts/gen-assets.py

welcome:
	@if [ ! -x scripts/build-welcome-deb.sh ]; then \
		echo "erro: scripts/build-welcome-deb.sh nao existe ou nao e executavel." >&2; \
		echo "o alvo depende do script que compila resources/welcome/ e monta o .deb." >&2; \
		exit 1; \
	fi
	./scripts/build-welcome-deb.sh
	@set -e; \
	found=0; \
	for d in overlay/packages.chroot/roseus-welcome_*.deb; do \
		[ -f "$$d" ] || continue; \
		found=1; \
		printf 'ok    %s\n' "$$d"; \
	done; \
	if [ "$$found" -eq 0 ]; then \
		echo "erro: o script terminou mas nao gerou overlay/packages.chroot/roseus-welcome_*.deb." >&2; \
		exit 1; \
	fi

monitor:
	@if [ ! -x scripts/build-monitor-deb.sh ]; then \
		echo "erro: scripts/build-monitor-deb.sh nao existe ou nao e executavel." >&2; \
		echo "o alvo depende do script que compila resources/monitor/ e monta o .deb." >&2; \
		exit 1; \
	fi
	./scripts/build-monitor-deb.sh
	@set -e; \
	found=0; \
	for d in overlay/packages.chroot/roseus-monitor_*.deb; do \
		[ -f "$$d" ] || continue; \
		found=1; \
		printf 'ok    %s\n' "$$d"; \
	done; \
	if [ "$$found" -eq 0 ]; then \
		echo "erro: o script terminou mas nao gerou overlay/packages.chroot/roseus-monitor_*.deb." >&2; \
		exit 1; \
	fi

# Tema e icones sao gerados por scripts que podem nao existir (nesta release o
# tema pode ser estatico, versionado em overlay/). O alvo roda todo gerador que
# encontrar -- por glob, para nao quebrar se o nome variar -- e so falha se,
# alem de nao haver gerador, o tema tambem estiver ausente. Um "ok" falso aqui
# esconderia um gerador que sumiu.
theme:
	@set -e; ran=0; \
	for gen in scripts/gen-theme*.py scripts/gen-icons*.py resources/icons/generate*.py; do \
		[ -f "$$gen" ] || continue; \
		echo "==> $$gen"; $(PYTHON) "$$gen"; ran=1; \
	done; \
	if [ "$$ran" -eq 0 ]; then \
		if [ -f overlay/includes.chroot/usr/share/themes/Roseus/index.theme ]; then \
			echo "tema estatico: nada a regenerar (edite overlay/includes.chroot/usr/share/themes/Roseus/)"; \
		else \
			echo "erro: nenhum gerador de tema/icones e o tema nao esta no overlay." >&2; \
			echo "esperado scripts/gen-theme.py, scripts/gen-icons.py ou resources/icons/generate.py" >&2; \
			exit 1; \
		fi; \
	fi

metapackages:
	./scripts/build-metapackages.sh

# Tema, ilha e configuracoes, empacotados do overlay (sem compilar).
system:
	./scripts/build-system-debs.sh

calculator:
	./scripts/build-calculator-deb.sh

.PHONY: disk
disk:
	./scripts/build-disk-deb.sh

voltar:
	./scripts/build-voltar-deb.sh

ambiente:
	./scripts/build-ambiente-deb.sh

.PHONY: setup
setup:
	./scripts/build-setup-deb.sh

flectar:
	./scripts/fetch-flectar-mail.sh

# auto/config copia overlay/packages.chroot para config/. As listas migradas
# vão depender dos metapacotes, então eles precisam existir antes da cópia —
# sem isso `make config && lb build` falharia com "pacote não encontrado".
#
# O welcome NAO entra aqui de propósito: compilar Rust leva minutos e `make
# config` é o atalho de 30 s de quem só quer rodar `lb config` sem toolchain.
# A ordem certa no build completo é garantida por scripts/build.sh, que gera o
# .deb do welcome (se estiver velho ou ausente) antes de chamar ./auto/config.
config: metapackages system
	./auto/config

build:
	./scripts/build.sh

verify: assets
	./scripts/verify.sh

test:
	./scripts/test-qemu.sh

# Boot headless do ISO em QEMU ate o prompt de login (BIOS e UEFI). Sai com
# erro em kernel panic, queda no initramfs ou timeout. Ver o --help do script.
boot-test:
	./scripts/boot-test-qemu.sh --firmware bios
	./scripts/boot-test-qemu.sh --firmware uefi

# Pipeline local de release. NAO publica nada: o repositorio APT e publicado
# pelo workflow apt-publish no CI (scripts/repo-publish.sh, fora do make).
# Aqui so roda a verificacao, gera os .deb e confere que tudo que o CI vai
# empacotar existe. Sem rede, sem GPG, sem lb build.
release-check: welcome calculator monitor disk voltar ambiente setup system metapackages
	$(MAKE) verify
	@set -eu; fail=0; \
	need() { \
		if [ -s "$$1" ]; then printf 'ok    %s\n' "$$1"; \
		else printf 'FALHA %s (ausente ou vazio)\n' "$$1"; fail=1; fi; \
	}; \
	ver="$$(cat VERSION)"; \
	printf '==> conferindo os artefatos que o CI empacota (versao %s)\n' "$$ver"; \
	need CHANGELOG.md; \
	need .github/workflows/build-iso.yml; \
	need scripts/make-zsync.sh; \
	need scripts/docker-build.sh; \
	need docker/Dockerfile; \
	if grep -q "^## \[$$ver\]" CHANGELOG.md; then \
		printf 'ok    CHANGELOG tem a secao [%s] (notas da release)\n' "$$ver"; \
	else \
		printf 'FALHA CHANGELOG sem a secao [%s] (o workflow extrai as notas dela)\n' "$$ver"; \
		fail=1; \
	fi; \
	base="overlay/packages.chroot"; \
	deb_ok() { \
		name="$$1"; arch="$$2"; want="$$3"; \
		found=0; \
		for d in "$$base/$${name}_"*.deb; do \
			[ -f "$$d" ] || continue; \
			found=1; \
			got_pkg="$$(dpkg-deb -f "$$d" Package 2>/dev/null || true)"; \
			got_ver="$$(dpkg-deb -f "$$d" Version 2>/dev/null || true)"; \
			got_arch="$$(dpkg-deb -f "$$d" Architecture 2>/dev/null || true)"; \
			if [ "$$got_pkg" = "$$name" ] && [ "$$got_ver" = "$$want" ] && [ "$$got_arch" = "$$arch" ]; then \
				printf 'ok    %s (%s %s)\n' "$$d" "$$got_pkg" "$$got_ver"; \
			else \
				printf 'FALHA %s (control: %s %s %s; esperado %s %s %s)\n' \
					"$$d" "$$got_pkg" "$$got_ver" "$$got_arch" "$$name" "$$want" "$$arch"; \
				fail=1; \
			fi; \
		done; \
		if [ "$$found" -eq 0 ]; then \
			printf 'FALHA %s/%s_%s_%s.deb (ausente)\n' "$$base" "$$name" "$$want" "$$arch"; \
			fail=1; \
		fi; \
	}; \
	deb_ok roseus-welcome amd64 "$$ver"; \
	deb_ok roseus-desktop all "$$ver"; \
	deb_ok roseus-dev all "$$ver"; \
	deb_ok roseus-installer all "$$ver"; \
	deb_ok roseus-archive-keyring all "$$ver"; \
	deb_ok roseus-theme all "$$ver"; \
	deb_ok roseus-island all "$$ver"; \
	deb_ok roseus-settings all "$$ver"; \
	deb_any() { \
		n=0; \
		for d in "$$base/$$1_"*.deb; do [ -f "$$d" ] && n=$$((n + 1)); done; \
		if [ "$$n" -ge 1 ]; then printf 'ok    %s/%s_*.deb (%d arquivo(s))\n' "$$base" "$$1" "$$n"; \
		else printf 'FALHA %s/%s_*.deb (ausente)\n' "$$base" "$$1"; fail=1; fi; \
	}; \
	deb_ok roseus-calculator amd64 "1:$$ver"; \
	deb_ok roseus-monitor amd64 "$$ver"; \
	deb_ok roseus-disk amd64 "$$ver"; \
	deb_ok roseus-voltar amd64 "$$ver"; \
	deb_ok roseus-ambiente amd64 "$$ver"; \
	deb_ok roseus-setup amd64 "$$ver"; \
	deb_any flectar-mail; \
	for list in overlay/package-lists/*.list.chroot; do need "$$list"; done; \
	need overlay/archives/roseus.list; \
	need overlay/archives/helium.list; \
	if [ "$$fail" -ne 0 ]; then \
		echo "release-check falhou: corrija os itens acima antes de taguear." >&2; \
		exit 1; \
	fi; \
	echo "release-check ok: artefatos prontos para o CI (nada foi publicado)."

clean:
	rm -rf config chroot binary cache .build dist
	rm -f *.iso *.iso.zsync *.sha256 *.contents *.files *.packages *.log

distclean: clean

help:
	@printf '%s\n' \
		'make assets        Gera wallpaper, logos e branding' \
		'make welcome       Compila o roseus-welcome e gera o .deb da imagem' \
		'make monitor       Compila o roseus-monitor e gera o .deb da imagem' \
		'make theme         Regenera o tema e o icon theme a partir dos geradores' \
		'make metapackages  Gera os metapacotes roseus-desktop/dev/installer' \
		'make system        Gera os pacotes de tema, ilha e configuracoes' \
		'make calculator    Gera o .deb do Roseus Calculator para a imagem' \
		'make voltar        Compila o Roseus Voltar (pontos de volta) e gera o .deb' \
		'make ambiente      Compila o roseus-ambiente (projetos isolados) e gera o .deb' \
		'make setup         Compila o instalador Roseus e gera o .deb da imagem' \
		'make flectar       Baixa o .deb do Flectar Mail (cliente de email)' \
		'make config        Configura o live-build e aplica o overlay' \
		'make build         Gera o ISO em dist/' \
		'make verify        Valida scripts e arquivos de configuracao' \
		'make release-check Roda verify e os builds de .deb, sem publicar nada' \
		'make test          Inicializa o ISO no QEMU' \
		'make boot-test     Boot headless do ISO no QEMU (BIOS e UEFI) ate o login' \
		'make clean         Remove artefatos de build'
