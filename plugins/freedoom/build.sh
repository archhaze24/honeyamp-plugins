#!/usr/bin/env bash
set -euo pipefail

core=ab781e69a8bdb1e8b086df960b09a786f69850f1
core_sha=e22ff0daac2a70989b762a6b7e34f8cccaf6ee3c38e3605fddf5ddb786b1f66c
deb=https://archive.ubuntu.com/ubuntu/pool/universe/f/freedoom/freedoom_0.13.0-3_all.deb
deb_sha=a50e362ef3fe6f509cb1ce214565289c6b3757f8804289a1fd1e7adfdd849ba5
wad_sha=487d63ebd8a5aacbeac9a1ddf7c1ff9404440779264e4b362b4710e9b2aa34c9

verify() {
    local digest
    if [[ ! -f $1 ]]; then
        echo "File not found: $1" >&2
        exit 1
    fi
    digest=$(shasum -a 256 < "$1")
    if [[ ${digest%% *} != "$2" ]]; then
        echo "SHA256 mismatch for $1. Expected $2." >&2
        exit 1
    fi
}

if [[ -n ${FREEDOOM_WAD:-} ]]; then
    [[ $FREEDOOM_WAD = /* ]] || FREEDOOM_WAD="$PWD/$FREEDOOM_WAD"
    verify "$FREEDOOM_WAD" "$wad_sha"
fi

cd "$(dirname "$0")/../.."
mkdir -p target
out=$(mktemp -d "$PWD/target/freedoom.XXXXXXXX")
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

if [[ -z ${FREEDOOM_WAD:-} ]]; then
    echo "Downloading Freedoom data from Ubuntu..."
    curl -fsSL --proto '=https' "$deb" -o "$work/freedoom.deb"
    verify "$work/freedoom.deb" "$deb_sha"
    ar p "$work/freedoom.deb" data.tar.zst > "$work/data.tar.zst"
    FREEDOOM_WAD="$out/freedoom2.wad"
    member=./usr/share/games/doom/freedoom2.wad
    if command -v zstd >/dev/null; then
        zstd -dc "$work/data.tar.zst" | tar -xOf - "$member" > "$FREEDOOM_WAD"
    elif ! tar -xOf "$work/data.tar.zst" "$member" > "$FREEDOOM_WAD"; then
        echo "Install zstd or set FREEDOOM_WAD to an existing freedoom2.wad." >&2
        exit 1
    fi
    verify "$FREEDOOM_WAD" "$wad_sha"
fi

echo "Building PrBoom..."
export PRBOOM_DIR="$work/core"
mkdir "$PRBOOM_DIR"
curl -fsSL --proto '=https' "https://codeload.github.com/libretro/libretro-prboom/tar.gz/$core" -o "$work/core.tar.gz"
verify "$work/core.tar.gz" "$core_sha"
tar -xzf "$work/core.tar.gz" -C "$PRBOOM_DIR" --strip-components=1
if [[ $(uname -s) = Darwin ]]; then
    export CC=/usr/bin/clang
fi
make -s -C "$PRBOOM_DIR" -j2 STATIC_LINKING=1 TARGET=libprboom.a GIT_VERSION="${core:0:7}" CC="${CC:-cc}"

export CARGO_PROFILE_DEV_DEBUG=0 FREEDOOM_WAD
export FREEDOOM_PACKAGE="$out/freedoom.hamp"
cargo test --locked -j2 -p honeyamp-freedoom -- --include-ignored
test -s "$FREEDOOM_PACKAGE"
printf '\nInstall this package in honeyamp: %s\nSelect this file in Freedoom settings: %s\n' \
    "$FREEDOOM_PACKAGE" "$FREEDOOM_WAD"
