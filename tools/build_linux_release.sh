#!/bin/sh
# Build one static musl executable and its redistribution files. Never install it.
set -eu
if [ "$#" -ne 2 ]; then
    echo "Usage: $0 {x86_64|aarch64} OUTPUT_DIRECTORY" >&2
    exit 2
fi
arch=$1
case "$arch" in
    x86_64) machine='Advanced Micro Devices X86-64' ;;
    aarch64) machine='AArch64' ;;
    *) echo "Unsupported Linux architecture: $arch" >&2; exit 2 ;;
esac
if [ "$(uname -m)" != "$arch" ] && [ -z "${MUSL_CC:-}" ]; then
    echo 'Use a native runner or set MUSL_CC to a target-specific cross compiler.' >&2
    exit 2
fi
cc=$(command -v "${MUSL_CC:-musl-gcc}") || { echo 'Missing musl C compiler.' >&2; exit 1; }
command -v readelf >/dev/null
mkdir -p -- "$2"
out=$(cd -- "$2" && pwd -P)
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
cd "$root"
target="$arch-unknown-linux-musl"
key="${arch}_unknown_linux_musl"
upper=$(printf '%s' "$key" | tr '[:lower:]' '[:upper:]')
mkdir -p -- "${CARGO_TARGET_DIR:-target/release-musl-$arch}"
work=$(cd -- "${CARGO_TARGET_DIR:-target/release-musl-$arch}" && pwd -P)
export LC_ALL=C CARGO_INCREMENTAL=0
export SOURCE_DATE_EPOCH
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
rustc=${RUSTC:-rustc}
sysroot=$("$rustc" --print sysroot)
# Encode the flags so prefixes containing spaces are passed as one argument.
flags=$(printf '%s\037%s\037%s\037%s\037%s' '-Ctarget-feature=+crt-static' \
    "--remap-path-prefix=$root=/pixel-weather" \
    "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" \
    "--remap-path-prefix=$work=/target" \
    "--remap-path-prefix=$sysroot=/rustc")
linker=${TARGET_LINKER:-cc}
command -v "$linker" >/dev/null || { echo "Missing linker: $linker" >&2; exit 1; }
env "CARGO_TARGET_DIR=$work" "CARGO_ENCODED_RUSTFLAGS=$flags" \
    "CC_$key=$cc" "AR_$key=${MUSL_AR:-ar}" "CARGO_TARGET_${upper}_LINKER=$linker" \
    cargo build --locked --release --target "$target" --bin pixel-weather
bin="$work/$target/release/pixel-weather"
readelf -hW "$bin" | grep -Eq "Machine:[[:space:]]+$machine[[:space:]]*$"
if readelf -lW "$bin" | grep -qw INTERP || readelf -dW "$bin" | grep -qw NEEDED; then
    echo 'Refusing an executable with a dynamic loader or shared libraries.' >&2
    exit 1
fi
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
if [ "${GITHUB_REF_TYPE:-}" = tag ] && [ "${GITHUB_REF_NAME:-}" != "v$version" ]; then
    echo "Tag does not match Cargo package version v$version." >&2
    exit 1
fi
if [ "$(uname -m)" = "$arch" ] && [ "$("$bin" --version)" != "pixel-weather $version" ]; then
    echo 'Executable did not report the expected version.' >&2
    exit 1
fi
python3 tools/release_notices.py "$target" "$out/THIRD-PARTY-NOTICES.txt"
install -m 755 "$bin" "$out/pixel-weather-linux-$arch"
install -m 644 LICENSE "$out/LICENSE"
printf '%s\n' "$version" > "$out/VERSION"
