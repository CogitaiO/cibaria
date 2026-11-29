#!/usr/bin/env bash
# Собирает многокорневую иконку Windows (assets/icon.ico) из PNG 256×256.
# Нужен ImageMagick 7 (команда `magick`); это только dev-time шаг, не runtime.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/assets/icon-256.png"
OUT="$ROOT/assets/icon.ico"
SIZES="256,128,64,48,32,24,16"

if ! command -v magick >/dev/null 2>&1; then
  echo "Нужен ImageMagick 7 (команда magick)." >&2
  exit 1
fi

magick "$SRC" -define "icon:auto-resize=$SIZES" "$OUT"
echo "Иконка: $OUT ($SIZES)"
