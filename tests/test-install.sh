#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir "$root/bin" "$root/payload" "$root/installed"
export PLUE_INSTALL_DIR="$root/installed" PLUE_VERSION=v0.0.1
export ARCHIVE="$root/fixture.tar.gz"
export PATH="$root/bin:$PATH"
cat >"$root/bin/curl" <<'FIXTURE'
#!/bin/sh
test "$2" = -o || exit 1
cp "$ARCHIVE" "$3"
FIXTURE
chmod +x "$root/bin/curl"
echo previous >"$root/installed/plue"
: >"$root/payload/plue"
tar czf "$ARCHIVE" -C "$root/payload" plue
if bash install.sh; then exit 1; fi
grep -qx previous "$root/installed/plue"
printf '#!/bin/sh\necho installed\n' >"$root/payload/plue"
tar czf "$ARCHIVE" -C "$root/payload" plue
bash install.sh
test "$("$root/installed/plue")" = installed
