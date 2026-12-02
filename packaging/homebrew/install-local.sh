#!/usr/bin/env bash
# Build and install jbhttp locally via Homebrew (useful to test the formula before releasing).
#
# Usage:
#   ./packaging/homebrew/install-local.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

if ! command -v brew >/dev/null 2>&1; then
  echo "Error: Homebrew ('brew') is not installed. See https://brew.sh" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

TARBALL="${TMP_DIR}/jbhttp-local.tar.gz"
echo "Creating local source tarball from ${REPO_ROOT}..."
git -C "${REPO_ROOT}" archive --format=tar.gz -o "${TARBALL}" HEAD
SHA="$(shasum -a 256 "${TARBALL}" | awk '{print $1}')"

FORMULA="${TMP_DIR}/jbhttp.rb"
cat > "${FORMULA}" <<EOF
class Jbhttp < Formula
  desc "JetBrains HTTP Client in Rust — reusable library, CLI runner, and Ratatui TUI"
  homepage "https://github.com/ichaida/jbhttp"
  url "file://${TARBALL}"
  sha256 "${SHA}"
  version "0.1.0"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    (testpath/"sample.http").write <<~HTTP
      ### Sample Request
      # @name health
      GET https://example.com/health
    HTTP
    output = shell_output("#{bin}/jbhttp list #{testpath}/sample.http")
    assert_match "health", output
  end
end
EOF

echo "Installing jbhttp from local Homebrew formula..."
brew install --build-from-source "${FORMULA}"
brew test jbhttp
jbhttp --version
