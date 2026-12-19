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

# Toolchain Rust 1.90.0 pinada (tarball oficial com sha256 verificado) para a
# UI de vidro da calculadora (resources/calculator-glass: rust-glass 0.4.0,
# edition 2024, wgpu 30). O cargo 1.85 do trixie continua sendo o dos demais
# apps e do launcher/GTK; o build da calculadora usa esta toolchain so' para o
# pacote glass via ROSEUS_CALCULATOR_GLASS_TOOLCHAIN. Ver docs/RUST-MIGRATION.md.
ENV RUST_GLASS_VERSION=1.90.0 \
    RUST_GLASS_SHA256=bff8974f2d3ee6c0e6ac926b533f65bbdd3697d2c2b925bdae5f45b9eed10a67 \
    ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=/opt/rust-1.90.0/bin
RUN set -eux; \
    wget -q -O /tmp/rust-glass-toolchain.tar.xz \
      "https://static.rust-lang.org/dist/rust-${RUST_GLASS_VERSION}-x86_64-unknown-linux-gnu.tar.xz"; \
    echo "${RUST_GLASS_SHA256}  /tmp/rust-glass-toolchain.tar.xz" | sha256sum -c -; \
    tar -xJf /tmp/rust-glass-toolchain.tar.xz -C /opt; \
    "/opt/rust-${RUST_GLASS_VERSION}-x86_64-unknown-linux-gnu/install.sh" \
      --prefix=/opt/rust-1.90.0 \
      --components=rustc,cargo,rust-std-x86_64-unknown-linux-gnu \
      --disable-ldconfig; \
    rm -rf /tmp/rust-glass-toolchain.tar.xz \
      "/opt/rust-${RUST_GLASS_VERSION}-x86_64-unknown-linux-gnu"; \
    /opt/rust-1.90.0/bin/rustc --version

WORKDIR /build
