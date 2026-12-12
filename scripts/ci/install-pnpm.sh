#!/usr/bin/env bash
# <wtl> project: orca | file: scripts/ci/install-pnpm.sh | author: watchthelight </wtl>
#
# Installs the pnpm that package.json names, on a CI runner. The package comes from the npm
# registry, and its SHA-256 is compared with the one written here before it is installed.
#
#   bash scripts/ci/install-pnpm.sh
#
# After a change of the version in package.json, put the new hash here. It is what this prints:
#
#   npm pack pnpm@<version> && sha256sum pnpm-<version>.tgz
set -euo pipefail

version="10.29.3"
sha256="a74f4dbd3f5a7ca874d004135271f0b697b683bf1fd2fc2133961161cd25b29c"

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
named="$(node -p "require('./package.json').packageManager")"
if [ "$named" != "pnpm@$version" ]; then
  echo "package.json names $named, and this script holds the hash of pnpm@$version" >&2
  exit 1
fi

work="$(mktemp -d)"
cd "$work"
npm pack "pnpm@$version" --silent > /dev/null
echo "$sha256  pnpm-$version.tgz" | sha256sum --check --strict -
npm install --global "./pnpm-$version.tgz"
echo "pnpm $(pnpm --version)"
