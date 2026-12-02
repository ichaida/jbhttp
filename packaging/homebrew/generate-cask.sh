#!/usr/bin/env bash
# Generate a Homebrew Cask (Casks/jbhttp-desktop.rb) for macOS Apple Silicon & Intel .dmg releases.
#
# Usage:
#   ./packaging/homebrew/generate-cask.sh \
#     --tag v0.1.0 \
#     --repo ichaida/jbhttp \
#     --checksums checksums.txt \
#     --output Casks/jbhttp-desktop.rb

set -euo pipefail

TAG=""
REPO="ichaida/jbhttp"
CHECKSUMS=""
OUTPUT="Casks/jbhttp-desktop.rb"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tag)       TAG="$2"; shift 2 ;;
    --repo)      REPO="$2"; shift 2 ;;
    --checksums) CHECKSUMS="$2"; shift 2 ;;
    --output)    OUTPUT="$2"; shift 2 ;;
    -h|--help)
      sed -n '2,10p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

if [[ -z "${TAG}" || -z "${CHECKSUMS}" ]]; then
  echo "Error: --tag and --checksums are required" >&2
  exit 1
fi

VERSION="${TAG#v}"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"

lookup_sha() {
  local file="$1"
  local sha
  sha="$(grep " ${file}\$" "${CHECKSUMS}" | awk '{print $1}' | head -n1 || true)"
  if [[ -z "${sha}" ]]; then
    echo "Error: missing checksum for ${file} in ${CHECKSUMS}" >&2
    exit 1
  fi
  echo "${sha}"
}

ARM_DMG="jbhttp-desktop-${TAG}-macos-arm64.dmg"
X64_DMG="jbhttp-desktop-${TAG}-macos-x64.dmg"

SHA_ARM="$(lookup_sha "${ARM_DMG}")"
SHA_X64="$(lookup_sha "${X64_DMG}")"

mkdir -p "$(dirname "${OUTPUT}")"

cat > "${OUTPUT}" <<EOF
cask "jbhttp-desktop" do
  arch arm: "arm64", intel: "x64"

  version "${VERSION}"
  sha256 arm:   "${SHA_ARM}",
         intel: "${SHA_X64}"

  url "${BASE_URL}/jbhttp-desktop-v#{version}-macos-#{arch}.dmg"
  name "jbhttp"
  desc "JetBrains-style desktop HTTP Client built with Rust and Tauri v2"
  homepage "https://github.com/${REPO}"

  app "jbhttp.app"

  zap trash: [
    "~/Library/Application Support/com.ichaida.jbhttp",
    "~/Library/Caches/com.ichaida.jbhttp",
    "~/Library/Preferences/com.ichaida.jbhttp.plist",
  ]
end
EOF

echo "Generated Homebrew Cask at ${OUTPUT} (version ${VERSION})"
