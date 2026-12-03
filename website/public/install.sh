#!/bin/sh
set -eu
if ! command -v cargo >/dev/null 2>&1; then
    echo "The numerical CLI installer requires Cargo. Download a compiler at https://www.blyx-lang.space/download" >&2
    exit 1
fi
exec cargo install --locked --version 0.3.0 blyxc
