#!/usr/bin/env bash
# Install Freqtrade Visualizer for the current user.
#
# One command, nothing to download first (installs or updates to the latest):
#   curl -fsSL https://raw.githubusercontent.com/saamy4r/Freqtrade_app/main/scripts/install-linux.sh | bash
#
# Uninstall (keeps your bots and trades):
#   curl -fsSL https://raw.githubusercontent.com/saamy4r/Freqtrade_app/main/scripts/install-linux.sh | bash -s -- --uninstall
#
# From a checkout:
#   scripts/install-linux.sh                # latest release from GitHub
#   scripts/install-linux.sh <tarball>      # a downloaded release
#   scripts/install-linux.sh --local        # the local `dx build --release` output
#   scripts/install-linux.sh --uninstall
#
# Everything goes under $HOME. No root, nothing outside XDG directories.
set -euo pipefail

REPO="saamy4r/Freqtrade_app"
APP="freqtrade-visualizer"
PREFIX="$HOME/.local"
# Deliberately ~/.local/lib and not ~/.local/share/$APP: that second path is
# the app's own data directory (see backend::data_dir), so installing there
# would put the binary next to ft.db and --uninstall would delete the bots.
LIBDIR="$PREFIX/lib/$APP"
DATADIR="$PREFIX/share/$APP"
BIN="$PREFIX/bin/$APP"
DESKTOP="$PREFIX/share/applications/$APP.desktop"
ICON="$PREFIX/share/icons/hicolor/512x512/apps/$APP.png"

die() { echo "Error: $*" >&2; exit 1; }

refresh_menus() {
  command -v update-desktop-database >/dev/null && \
    update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null && \
    gtk-update-icon-cache -qtf "$PREFIX/share/icons/hicolor" 2>/dev/null || true
}

if [ "${1:-}" = "--uninstall" ]; then
  rm -rf "$LIBDIR"
  rm -f "$BIN" "$DESKTOP" "$ICON"
  refresh_menus
  echo "Freqtrade Visualizer was removed."
  echo "Your bots and cached trades are still in $DATADIR/"
  echo "(delete that folder too if you want to start over)."
  exit 0
fi

[ "$(uname -s)" = Linux ] || die "this installer is for Linux."
[ "$(uname -m)" = x86_64 ] || die "only 64-bit Intel/AMD PCs (x86_64) are supported, this one is $(uname -m)."

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

download() {  # url dest
  if command -v curl >/dev/null; then curl -fL --progress-bar -o "$2" "$1"
  elif command -v wget >/dev/null; then wget -q --show-progress -O "$2" "$1"
  else die "please install curl or wget first."
  fi
}

latest_tag() {
  # The /releases/latest page redirects to /releases/tag/<tag>. Reading the
  # redirect avoids the GitHub API and its rate limit.
  local url
  if command -v curl >/dev/null; then
    url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")
  else
    url=$(wget -q --max-redirect=5 -S --spider "https://github.com/$REPO/releases/latest" 2>&1 \
      | awk '/^  Location: /{l=$2} END{print l}')
  fi
  url=${url%$'\r'}
  echo "${url##*/}"
}

ICON_SRC=""
case "${1:-}" in
  --local)
    ROOT="$(cd "$(dirname "$0")/.." && pwd)"
    SRC="$ROOT/target/dx/freqtrade/release/linux/app"
    [ -f "$SRC/freqtrade" ] || die "no release build found. Run:
  dx build --package freqtrade --platform desktop --release"
    ICON_SRC="$ROOT/assets/icon/icon.png"
    ;;
  "")
    TAG=$(latest_tag)
    case "$TAG" in v[0-9]*) ;; *) die "could not find the latest release (no internet?)." ;; esac
    echo "Downloading Freqtrade Visualizer $TAG..."
    TARBALL="$STAGE/$APP.tar.gz"
    download "https://github.com/$REPO/releases/download/$TAG/$APP-$TAG-linux-x64.tar.gz" "$TARBALL" \
      || die "download failed."
    ;;
  -*) die "unknown option $1" ;;
  *) TARBALL="$1" ;;
esac

if [ -n "${TARBALL:-}" ]; then
  [ -f "$TARBALL" ] || die "no such file: $TARBALL"
  mkdir "$STAGE/x"
  tar -xzf "$TARBALL" -C "$STAGE/x" || die "$TARBALL is not a valid release archive."
  # The release tarball ships the binary as `freqtrade`.
  FOUND=$(find "$STAGE/x" \( -name freqtrade -o -name "$APP" \) -type f | head -1)
  [ -n "$FOUND" ] || die "no program found in $TARBALL"
  SRC=$(dirname "$FOUND")
fi

BINARY="$SRC/freqtrade"
[ -f "$BINARY" ] || BINARY="$SRC/$APP"
[ -f "$BINARY" ] || die "no program found in $SRC"
[ -f "$ICON_SRC" ] || ICON_SRC="$SRC/icon.png"

mkdir -p "$LIBDIR" "$(dirname "$BIN")" "$(dirname "$DESKTOP")" "$(dirname "$ICON")"

# Named freqtrade-visualizer, not freqtrade: this monitors bots, it is not the
# bot software, and shadowing that on PATH would be a nasty surprise.
install -m 755 "$BINARY" "$LIBDIR/$APP"
ln -sf "$LIBDIR/$APP" "$BIN"
[ -f "$ICON_SRC" ] && install -m 644 "$ICON_SRC" "$ICON"

cat > "$DESKTOP" <<DESKTOP_EOF
[Desktop Entry]
Type=Application
Name=Freqtrade Visualizer
GenericName=Trading Bot Monitor
Comment=Monitor your Freqtrade bots
Exec=$BIN
Icon=$APP
Terminal=false
Categories=Office;Finance;
Keywords=freqtrade;trading;crypto;bot;
StartupWMClass=freqtrade-visualizer
DESKTOP_EOF

refresh_menus

echo
echo "Freqtrade Visualizer is installed."
echo "Open it from your app menu, or run: $APP"

# The app needs the system's web view (WebKitGTK). Most desktops have it;
# minimal installs may not, so say exactly what to install.
if command -v ldd >/dev/null && ldd "$LIBDIR/$APP" 2>/dev/null | grep -q "not found"; then
  echo
  echo "One more step: your system is missing libraries the app needs:"
  ldd "$LIBDIR/$APP" | awk '/not found/{print "  " $1}'
  echo "Install them with:"
  if   command -v apt-get >/dev/null; then echo "  sudo apt-get install -y libwebkit2gtk-4.1-0 libxdo3"
  elif command -v dnf     >/dev/null; then echo "  sudo dnf install -y webkit2gtk4.1 libxdo"
  elif command -v pacman  >/dev/null; then echo "  sudo pacman -S --needed webkit2gtk-4.1 xdotool"
  elif command -v zypper  >/dev/null; then echo "  sudo zypper install -y libwebkit2gtk-4_1-0 xdotool"
  else echo "  (WebKitGTK 4.1 and libxdo, from your distribution's package manager)"
  fi
fi

case ":$PATH:" in
  *":$PREFIX/bin:"*) ;;
  *) echo
     echo "Note: $PREFIX/bin is not on your PATH, so the '$APP' command only works"
     echo "after you log out and back in (the app menu entry works right away)." ;;
esac
