#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

ENGINE="${CONTAINER_ENGINE:-}"
if [ -z "$ENGINE" ]; then
	if command -v docker >/dev/null 2>&1; then
		ENGINE=docker
	elif command -v podman >/dev/null 2>&1; then
		ENGINE=podman
	else
		echo "erro: docker ou podman e necessario para o build em container." >&2
		exit 1
	fi
fi

mkdir -p dist

"$ENGINE" build -t roseus-builder -f docker/Dockerfile .

"$ENGINE" run --rm --privileged \
	-v "$ROOT":/src:ro \
	-v "$ROOT/dist":/out \
	-e ROSEUS_EDICAO="${ROSEUS_EDICAO:-completa}" \
	roseus-builder \
	bash -c '
		set -euo pipefail
		mkdir -p /build
		rsync -a \
			--exclude="/.git" --exclude="/dist" --exclude="/config" \
			--exclude="/chroot" --exclude="/binary" --exclude="/cache" \
			/src/ /build/
		cd /build
		bash scripts/build.sh
		cp dist/*.iso dist/*.sha256 /out/
		chown -R "$(stat -c %u /out):$(stat -c %g /out)" /out/* 2>/dev/null || true
	'
