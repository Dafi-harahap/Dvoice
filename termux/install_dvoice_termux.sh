#!/data/data/com.termux/files/usr/bin/bash
set -euo pipefail
pkg update -y
pkg install -y git rust clang cmake pkg-config openssl
WORKDIR="$HOME/omnivoice-rs"
[ -d "$WORKDIR" ] || git clone https://github.com/FerrisMind/omnivoice-rs.git "$WORKDIR"
cd "$WORKDIR"
cargo build --release -p omnivoice-server
echo "Selesai! Jalankan: $WORKDIR/target/release/omnivoice-server --host 127.0.0.1 --port 8000 --device cpu"
