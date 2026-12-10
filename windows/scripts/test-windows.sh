#!/bin/bash
# Every check that can run on this Mac: types, engines (Vitest) and the real app with screenshots (Playwright).
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
cd "$here/app"
export PATH="/opt/homebrew/bin:$PATH"
npx tsc --noEmit -p tsconfig.json
npx vitest run
npx electron-vite build
node tests/ui/screens.mjs "${1:-$here/ui-shots}"
