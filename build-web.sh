#!/bin/sh
# Builds the browser version into web/ (needs: rustup target add wasm32-unknown-unknown)
set -e
cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/reach_branch.wasm web/
echo "web/ is ready: serve it with any static server, e.g. npx serve web"
