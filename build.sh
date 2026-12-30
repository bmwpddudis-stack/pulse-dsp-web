#!/usr/bin/env bash
set -euo pipefail

wasm-pack build --target web --release --out-dir pkg
echo "Built WASM package into ./pkg"
