#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${NTE_UPSTREAM:?Set NTE_UPSTREAM to the reviewed ok-nte checkout}"
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo fmt --check
cargo test --release --locked -- --include-ignored
cargo test --release --locked --features inspect-only --target-dir target/inspect -- --include-ignored
bash tools/bundle.sh --inspect-only
bash tools/bundle.sh
symbols=$(nm -u target/inspect/release/nte-mac)
if grep -Eq 'CGEvent(Post|Create)|AXIsProcessTrusted' <<< "$symbols"; then
    echo 'Input or Accessibility functions found in inspect-only binary.' >&2
    exit 1
fi
echo 'Checks complete. No live game input tested.'
