#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build
cargo run -j2 --locked --manifest-path tests/oracle/Cargo.toml -- build/fixtures.bin
bazel-bin/tests/weezl_test/weezl_test build/fixtures.bin build/emitted.bin
cargo run -j2 --locked --manifest-path tests/oracle/Cargo.toml -- --readback build/emitted.bin
