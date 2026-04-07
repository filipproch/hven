#!/usr/bin/env sh

set -eu

BIN_NAME="hven"
PREFIX="${PREFIX:-${HOME}/.local/bin}"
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
  if [ ! -w "$(dirname "$PREFIX")" ]; then
    echo "error: cannot create $PREFIX without elevated permissions" >&2
    echo "hint: set PREFIX to a writable directory such as \$HOME/.local/bin" >&2
    exit 1
  fi
  mkdir -p "$PREFIX"
fi

echo "Installing $BIN_NAME to $PREFIX..."
if [ ! -w "$PREFIX" ]; then
  echo "error: cannot write to $PREFIX without elevated permissions" >&2
  echo "hint: set PREFIX to a writable directory such as \$HOME/.local/bin" >&2
  exit 1
fi
install -m 0755 "$SOURCE_BIN" "$PREFIX/$BIN_NAME"

echo "Installed $BIN_NAME to $PREFIX/$BIN_NAME"
