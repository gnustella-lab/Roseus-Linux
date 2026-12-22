#!/bin/sh
# Compila o roseus-ambiente e gera o .deb da imagem (ver build-app-deb.sh).
exec "$(dirname "$0")/build-app-deb.sh" ambiente "$@"
