#!/usr/bin/env bash
# Устанавливает ярлык «Лабораторные расчёты» в меню приложений GNOME.
# Запускает release-бинарник нового egui-интерфейса (не debug!).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$ROOT/target/release/amino-calc"
ICON="$ROOT/assets/icon.svg"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

if [[ ! -x "$BIN" ]]; then
  echo "Нет $BIN — сначала соберите: cargo build --release -p amino-calc" >&2
  exit 1
fi

mkdir -p "$APPS"
cat > "$APPS/amino-calc.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Лабораторные расчёты
Comment=КРАС и БЦ (Работа 16) и BreadCalc — расчёт выхода хлеба
Exec=$BIN
TryExec=$BIN
Icon=$ICON
Terminal=false
StartupNotify=true
Categories=Education;Science;
Keywords=КРАС;БЦ;BreadCalc;хлеб;белок;аминокислоты;
StartupWMClass=amino-calc
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS" >/dev/null 2>&1 || true
fi
echo "Ярлык установлен: $APPS/amino-calc.desktop"
echo "Иконка: $ICON"
echo "Бинарник: $BIN"
