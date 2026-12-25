#!/usr/bin/env bash
# curl -fsSL https://raw.githubusercontent.com/dommcdev/fake-pedals/main/install.sh | bash
set -euo pipefail

repo=dommcdev/fake-pedals
prefix="${PREFIX:-$HOME/.local}"
bin="$prefix/bin/fake-pedals"

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "$bin"
  echo "Removed $bin."
  exit 0
fi

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) arch=x64 ;;
  Linux-aarch64 | Linux-arm64) arch=arm64 ;;
  *) echo "fake-pedals requires Linux on x86_64 or ARM64." >&2; exit 1 ;;
esac

release=latest/download
if [[ -n "${FAKE_PEDALS_VERSION:-}" ]]; then
  release="download/$FAKE_PEDALS_VERSION"
fi
url="https://github.com/$repo/releases/$release/fake-pedals-linux-$arch"
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
echo "Downloading $url"
curl -fsSL "$url" -o "$tmp"
install -Dm755 "$tmp" "$bin"
echo "Installed fake-pedals to $bin."
