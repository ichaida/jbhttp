#!/usr/bin/env bash
# Sync docs/*.md into the GitHub Wiki repository (ichaida/jbhttp.wiki.git).
# Note: GitHub requires creating one initial page via the web UI Wiki tab before
# the backing `.wiki.git` repository accepts pushes.
#
# Usage:
#   ./packaging/sync-wiki.sh [--repo ichaida/jbhttp]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO="ichaida/jbhttp"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --repo) REPO="$2"; shift 2 ;;
    *) echo "Unknown argument: $1" >&2; exit 1 ;;
  esac
done

TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT

WIKI_URL="https://github.com/${REPO}.wiki.git"
echo "Cloning ${WIKI_URL}..."
if ! git clone "${WIKI_URL}" "${TMP}/wiki" 2>/dev/null; then
  echo "Wiki repository is not initialized yet."
  echo "Visit https://github.com/${REPO}/wiki and click 'Create the first page', then re-run this script."
  exit 1
fi

cp "${REPO_ROOT}"/docs/*.md "${TMP}/wiki/"
cd "${TMP}/wiki"
git add *.md
if git diff --cached --quiet; then
  echo "GitHub Wiki is already up to date."
else
  git commit -m "docs: sync wiki pages from docs/"
  git push origin HEAD
  echo "Synced docs/*.md to https://github.com/${REPO}/wiki"
fi
