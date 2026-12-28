#!/bin/sh
set -eu
cd "$(dirname "$0")"
export RUSTFLAGS="-C relocation-model=static -C link-arg=-nostdlib -C link-arg=-static -C link-arg=-no-pie"
cargo build --offline --release
install -m755 "${CARGO_TARGET_DIR:-target}/release/nitrosearch-ultra-lite" nitrosearch-ultra-lite
