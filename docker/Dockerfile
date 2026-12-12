FROM debian:trixie-slim

ENV DEBIAN_FRONTEND=noninteractive

# O build roda scripts/build.sh dentro do container e esse script gera, antes do
# auto/config, tres coisas que NAO vem prontas do Debian:
#   - os metapacotes (dpkg-deb, so shell);
#   - o .deb do roseus-welcome, que exige toolchain Rust + headers de GTK4 e
#     libadwaita (cargo, rustc, pkg-config, build-essential);
#   - o tema/icon theme, que pode rasterizar SVG para PNG (librsvg2-bin: rsvg-convert).
# Sem essas dependencias o build em container falha no meio, depois de baixar o
# chroot inteiro -- por isso elas entram na mesma camada do live-build.
RUN apt-get update \
	&& apt-get install -y --no-install-recommends \
		live-build \
		debootstrap \
		cpio \
		apt-utils \
		bzip2 \
		file \
		xorriso \
		squashfs-tools \
		mtools \
		dosfstools \
		syslinux \
		syslinux-common \
		syslinux-utils \
		isolinux \
		grub-common \
		grub-pc-bin \
		grub-efi-amd64-bin \
		gnupg \
		debian-archive-keyring \
		ca-certificates \
		rsync \
		wget \
		git \
		python3-pil \
		python3-yaml \
		xz-utils \
		cargo \
		rustc \
		pkg-config \
		build-essential \
		libgtk-4-dev \
		libadwaita-1-dev \
		fonts-inter librsvg2-bin \
	&& rm -rf /var/lib/apt/lists/*

WORKDIR /build
