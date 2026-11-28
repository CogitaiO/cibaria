#!/usr/bin/env bash
# Перерисовывает PNG-иконку окна из assets/icon.svg.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/assets/icon.svg"
OUT="$ROOT/assets/icon-256.png"

if ! command -v rsvg-convert >/dev/null 2>&1; then
  echo "Нужен rsvg-convert (пакет librsvg2-bin)." >&2
  exit 1
fi

rsvg-convert -w 256 -h 256 "$SRC" -o "$OUT"
echo "Иконка: $OUT"
