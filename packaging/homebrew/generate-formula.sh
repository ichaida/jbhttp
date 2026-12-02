#!/usr/bin/env bash
# Generate a prebuilt-binary Homebrew Formula (Formula/jbhttp.rb) from release checksums.txt.
#
# Usage:
#   ./packaging/homebrew/generate-formula.sh \
#     --tag v0.1.0 \
#     --repo ichaida/jbhttp \
#     --checksums checksums.txt \
#     --output Formula/jbhttp.rb

set -euo pipefail

TAG=""
REPO="ichaida/jbhttp"
CHECKSUMS=""
OUTPUT="Formula/jbhttp.rb"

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

if [[ ! -f "${CHECKSUMS}" ]]; then
  echo "Error: checksums file not found: ${CHECKSUMS}" >&2
  exit 1
fi

VERSION="${TAG#v}"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"

lookup_sha() {
  local target="$1"
  local file="jbhttp-${TAG}-${target}.tar.gz"
  local sha
  sha="$(grep " ${file}\$" "${CHECKSUMS}" | awk '{print $1}' | head -n1 || true)"
  if [[ -z "${sha}" ]]; then
    echo "Error: missing checksum for ${file} in ${CHECKSUMS}" >&2
    exit 1
  fi
  echo "${sha}"
}

SHA_MAC_ARM64="$(lookup_sha "aarch64-apple-darwin")"
SHA_MAC_X64="$(lookup_sha "x86_64-apple-darwin")"
SHA_LINUX_X64="$(lookup_sha "x86_64-unknown-linux-musl")"
SHA_LINUX_ARM64="$(lookup_sha "aarch64-unknown-linux-gnu")"

mkdir -p "$(dirname "${OUTPUT}")"

cat > "${OUTPUT}" <<EOF
class Jbhttp < Formula
  desc "JetBrains HTTP Client in Rust — reusable library, CLI runner, and Ratatui TUI"
  homepage "https://github.com/${REPO}"
  version "${VERSION}"
  license "MIT"

  on_macos do
    on_arm do
      url "${BASE_URL}/jbhttp-${TAG}-aarch64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_ARM64}"
    end
    on_intel do
      url "${BASE_URL}/jbhttp-${TAG}-x86_64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_X64}"
    end
  end

  on_linux do
    on_arm do
      url "${BASE_URL}/jbhttp-${TAG}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "${SHA_LINUX_ARM64}"
    end
    on_intel do
      url "${BASE_URL}/jbhttp-${TAG}-x86_64-unknown-linux-musl.tar.gz"
      sha256 "${SHA_LINUX_X64}"
    end
  end

  def install
    bin.install "jbhttp"
  end

  test do
    (testpath/"sample.http").write <<~HTTP
      ### Sample Request
      # @name health
      GET https://example.com/health
      Accept: application/json
    HTTP

    output = shell_output("#{bin}/jbhttp list #{testpath}/sample.http")
    assert_match "health", output
    assert_match "https://example.com/health", output
  end
end
EOF

echo "Generated Homebrew formula at ${OUTPUT} (version ${VERSION})"
