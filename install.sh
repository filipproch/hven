#!/usr/bin/env sh

set -eu

BIN_NAME="hven"
PREFIX="${PREFIX:-/usr/local/bin}"
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
SOURCE_BIN="$SCRIPT_DIR/target/release/$BIN_NAME"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is required to build $BIN_NAME" >&2
  exit 1
fi

if ! command -v install >/dev/null 2>&1; then
  echo "error: install command is required" >&2
  exit 1
fi

mkdir -p "$SCRIPT_DIR/target/release"

echo "Building $BIN_NAME in release mode..."
cargo build --release --bin "$BIN_NAME" --manifest-path "$SCRIPT_DIR/Cargo.toml"

if [ ! -f "$SOURCE_BIN" ]; then
  echo "error: expected binary not found at $SOURCE_BIN" >&2
  exit 1
fi

if [ ! -d "$PREFIX" ]; then
  echo "Creating $PREFIX..."
  if [ -w "$(dirname "$PREFIX")" ]; then
    mkdir -p "$PREFIX"
  elif command -v sudo >/dev/null 2>&1; then
    sudo mkdir -p "$PREFIX"
  else
    echo "error: cannot create $PREFIX without elevated permissions" >&2
    exit 1
  fi
fi

echo "Installing $BIN_NAME to $PREFIX..."
if [ -w "$PREFIX" ]; then
  install -m 0755 "$SOURCE_BIN" "$PREFIX/$BIN_NAME"
elif command -v sudo >/dev/null 2>&1; then
  sudo install -m 0755 "$SOURCE_BIN" "$PREFIX/$BIN_NAME"
else
  echo "error: cannot write to $PREFIX and sudo is not available" >&2
  exit 1
fi

echo "Installed $BIN_NAME to $PREFIX/$BIN_NAME"
