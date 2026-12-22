#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
export CARGO_TARGET_DIR="$ROOT/.cache/native-rig-demo"
args=()
# Optional local-only offline configuration, not needed on a normal machine.
if [[ -n "${RIG_DEMO_OFFLINE_CONFIG:-}" ]]; then args+=(--offline --config "$RIG_DEMO_OFFLINE_CONFIG"); fi
cargo test --manifest-path "$ROOT/experiments/native-window/rig-demo/Cargo.toml" "${args[@]}"
