#!/bin/bash
# Compila gli eseguibili Windows da Linux. Serve mingw-w64 (pacchetti gcc-mingw-w64-x86-64 e binutils-mingw-w64-x86-64).
set -e
cd "$(dirname "$0")"
T=x86_64-pc-windows-gnu
O=(--target $T --target-dir target-win)
if [ -d /usr/lib/rust-1.97/lib/rustlib/src ]; then
  # senza accesso ai pacchetti di rustup: la libreria standard per Windows si ricompila dai sorgenti di Ubuntu
  export PATH=/usr/lib/rust-1.97/bin:$PATH RUSTC_BOOTSTRAP=1
  O+=(-Z build-std=std,panic_unwind)
else
  rustup target add $T
fi
[ "$1" = launcher ] || cargo build --release "${O[@]}" -p fucina -p fucina-cli
# il launcher va compilato a parte: insieme all'app si porterebbe dietro anche le sue librerie grafiche
[ "$1" = app ] || { cargo build --profile launcher "${O[@]}" -p fucina-launcher && cp target-win/$T/launcher/fucina-launcher.exe target-win/$T/release/; }
