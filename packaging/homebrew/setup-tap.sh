#!/usr/bin/env bash
# Bootstrap or update a public Homebrew Tap repository (e.g. ichaida/homebrew-tap)
# so users can install jbhttp with:
#   brew install ichaida/tap/jbhttp
#
# Usage:
#   ./packaging/homebrew/setup-tap.sh [--owner ichaida] [--tag v0.1.0] [--formula path/to/jbhttp.rb]
#
# If --tag is given and a GitHub Release exists for that tag, downloads its
# checksums.txt and generates a prebuilt binary Formula automatically.
# Otherwise, publishes the source-build formula from packaging/homebrew/jbhttp.rb.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OWNER="ichaida"
SOURCE_REPO="ichaida/jbhttp"
TAP_NAME="homebrew-tap"
TAG=""
FORMULA_OVERRIDE=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --owner)   OWNER="$2"; SOURCE_REPO="${OWNER}/jbhttp"; shift 2 ;;
    --repo)    SOURCE_REPO="$2"; shift 2 ;;
    --tap)     TAP_NAME="$2"; shift 2 ;;
    --tag)     TAG="$2"; shift 2 ;;
    --formula) FORMULA_OVERRIDE="$2"; shift 2 ;;
    -h|--help)
      sed -n '2,12p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

for cmd in gh git curl; do
  if ! command -v "${cmd}" >/dev/null 2>&1; then
    echo "Error: required command '${cmd}' is not installed." >&2
    exit 1
  fi
done

TAP_REPO="${OWNER}/${TAP_NAME}"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "${WORK_DIR}"' EXIT

FORMULA_PATH="${WORK_DIR}/jbhttp.rb"

if [[ -n "${FORMULA_OVERRIDE}" ]]; then
  cp "${FORMULA_OVERRIDE}" "${FORMULA_PATH}"
elif [[ -n "${TAG}" ]]; then
  echo "Fetching checksums.txt for ${SOURCE_REPO} ${TAG}..."
  gh release download "${TAG}" -R "${SOURCE_REPO}" -p "checksums.txt" -D "${WORK_DIR}"
  bash "${SCRIPT_DIR}/generate-formula.sh" \
    --tag "${TAG}" \
    --repo "${SOURCE_REPO}" \
    --checksums "${WORK_DIR}/checksums.txt" \
    --output "${FORMULA_PATH}"
else
  echo "No --tag specified; using source-build formula ${SCRIPT_DIR}/jbhttp.rb"
  cp "${SCRIPT_DIR}/jbhttp.rb" "${FORMULA_PATH}"
fi

# Create tap repo on GitHub if it doesn't exist yet
if ! gh repo view "${TAP_REPO}" >/dev/null 2>&1; then
  echo "Creating public Homebrew tap repository ${TAP_REPO}..."
  gh repo create "${TAP_REPO}" \
    --public \
    --description "Homebrew tap for jbhttp (JetBrains HTTP Client in Rust)" \
    --add-readme
fi

echo "Cloning ${TAP_REPO}..."
gh repo clone "${TAP_REPO}" "${WORK_DIR}/tap"
mkdir -p "${WORK_DIR}/tap/Formula"
cp "${FORMULA_PATH}" "${WORK_DIR}/tap/Formula/jbhttp.rb"

cd "${WORK_DIR}/tap"
git add Formula/jbhttp.rb
if git diff --cached --quiet; then
  echo "Formula/jbhttp.rb is already up to date in ${TAP_REPO}."
else
  COMMIT_MSG="feat(jbhttp): update formula${TAG:+ to ${TAG}}"
  git commit -m "${COMMIT_MSG}"
  git push origin HEAD
  echo "Published Formula/jbhttp.rb to https://github.com/${TAP_REPO}"
fi

echo ""
echo "Users can now install jbhttp via Homebrew:"
echo "  brew tap ${OWNER}/tap"
echo "  brew install jbhttp"
echo "Or in a single command:"
echo "  brew install ${OWNER}/tap/jbhttp"
