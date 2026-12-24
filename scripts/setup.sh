#!/usr/bin/env bash
# Build Nark, sign it, put it into /Applications and open it.
set -euo pipefail

here=$(CDPATH="" cd "$(dirname "$0")" && pwd)
"$here/build.sh"
"$here/bundle.sh"
"$here/install.sh"
