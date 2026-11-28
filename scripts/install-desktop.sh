#!/usr/bin/env bash
# Устанавливает ярлык Cibaria в меню приложений GNOME.
# Запускает release-бинарник нового egui-интерфейса (не debug!).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$ROOT/target/release/cibaria"
ICON="$ROOT/assets/icon.svg"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

if [[ ! -x "$BIN" ]]; then
  echo "Нет $BIN — сначала соберите: cargo build --release -p cibaria" >&2
  exit 1
fi

mkdir -p "$APPS"
rm -f "$APPS/amino-calc.desktop"
cat > "$APPS/cibaria.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Cibaria
GenericName=Лабораторные расчёты
Comment=КРАС и БЦ (Работа 16) и BreadCalc — расчёт состава и выхода
Exec=$BIN
TryExec=$BIN
Icon=$ICON
Terminal=false
StartupNotify=true
Categories=Education;Science;
Keywords=КРАС;БЦ;BreadCalc;хлеб;белок;аминокислоты;
StartupWMClass=cibaria
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS" >/dev/null 2>&1 || true
fi
echo "Ярлык установлен: $APPS/cibaria.desktop"
echo "Иконка: $ICON"
echo "Бинарник: $BIN"
