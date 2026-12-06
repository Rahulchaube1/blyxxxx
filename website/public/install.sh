#!/bin/sh
set -eu

project=https://github.com/Rahulchaube1/blyxxxx
fetch() { curl -q --proto '=https' --proto-redir '=https' -fsSL --retry 2 "$@"; }
tag=${BLYX_INSTALL_TAG:-}
if [ -z "$tag" ]; then
    url=$(fetch -o /dev/null -w '%{url_effective}' "$project/releases/latest")
    tag=${url##*/}
fi
printf '%s\n' "$tag" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$' || { echo "Expected a public Blyx version tag, got $tag" >&2; exit 1; }
case "$(uname -s)/$(uname -m)" in
    Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
    Linux/aarch64|Linux/arm64) target=aarch64-unknown-linux-gnu ;;
    Darwin/x86_64) target=x86_64-apple-darwin ;;
    Darwin/arm64) target=aarch64-apple-darwin ;;
    *) echo "This platform has no supported Blyx installer." >&2; exit 1 ;;
esac
temp=$(mktemp -d "${TMPDIR:-/tmp}/blyxup-install.XXXXXXXX")
trap 'rm -f "$temp/SHA256SUMS" "$temp/download" "$temp/blyxup" "$temp/blyxc"; rmdir "$temp"' EXIT
base="$project/releases/download/$tag"
fetch "$base/SHA256SUMS" -o "$temp/SHA256SUMS"
expected() { awk -v name="$1" '$2 == name || $2 == "*" name { print $1 }' "$temp/SHA256SUMS"; }
verified_download() {
    expected_sum=$(expected "$1")
    [ "${#expected_sum}" = 64 ] || { echo "The release $tag has no verified $1 for this platform." >&2; exit 1; }
    fetch "$base/$1" -o "$temp/download"
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$temp/download" | awk '{print $1}')
    else
        actual=$(shasum -a 256 "$temp/download" | awk '{print $1}')
    fi
    [ "$actual" = "$expected_sum" ] || { echo "SHA-256 mismatch for $1" >&2; exit 1; }
}
manager="blyxup-$target"
if [ -n "$(expected "$manager")" ]; then
    verified_download "$manager"
    mv "$temp/download" "$temp/blyxup"
    chmod 755 "$temp/blyxup"
    "$temp/blyxup" install "${1:-$tag}"
else
    # Released archives through v0.5.0 predate the native version manager.
    [ "${1:-$tag}" = "$tag" ] || [ "${1:-}" = stable ] || {
        echo "$tag predates blyxup. This installer can install its hosted compiler." >&2; exit 1;
    }
    verified_download "blyx-$tag-$target.tar.gz"
    tar -xOzf "$temp/download" blyxc > "$temp/blyxc"
    chmod 755 "$temp/blyxc"
    [ "$("$temp/blyxc" --version)" = "blyxc ${tag#v}" ]
    dest="${BLYXUP_HOME:-"$HOME/.blyx"}/legacy/$tag/$target"
    mkdir -p "$dest"
    if [ -e "$dest/blyxc" ]; then
        cmp -s "$temp/blyxc" "$dest/blyxc" || { echo "$dest/blyxc already contains a different file" >&2; exit 1; }
    else
        # Use a temporary file on the destination filesystem, then publish without overwriting.
        stage=$(mktemp "$dest/.blyxc.XXXXXXXX")
        if ! cp "$temp/blyxc" "$stage" || ! chmod 755 "$stage" || ! ln "$stage" "$dest/blyxc"; then
            rm -f "$stage"; exit 1
        fi
        rm -f "$stage"
    fi
    printf 'Installed Blyx %s. Add %s to PATH. This release predates blyxup and Nest bundling.\n' "$tag" "$dest"
fi
