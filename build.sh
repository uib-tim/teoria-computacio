#!/bin/sh
# Compila a WebAssembly i genera www/pkg. Requereix: rustup target add wasm32-unknown-unknown
# i wasm-bindgen-cli amb la mateixa versió que la crate wasm-bindgen de Cargo.lock.
set -e
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir www/pkg target/wasm32-unknown-unknown/release/turing.wasm
