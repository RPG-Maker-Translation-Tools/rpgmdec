#!/usr/bin/env bash
# Builds the libraries a release links statically: GLFW, and an LGPL FFmpeg reduced to what the audio preview decodes.
# Usage: build-deps.sh <install prefix>. Runs on Linux and in an MSYS2 CLANG64 shell; honors CC and CXX.
set -euo pipefail

GLFW_VERSION=3.5.1
GLFW_SHA256=ea79bc5feffc254c87291980c2d0bce9acebb68c4983b79f961dcd2cb8a611a0
FFMPEG_VERSION=9.1
FFMPEG_SHA256=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433
# The flags the executable is compiled with, so each library matches it. release.yml sets these; the defaults serve local runs.
# CPU is the one baseline; FFmpeg also gets no runtime CPU detection, so it can't pick code the baseline lacks.
CPU=${CPU:-x86-64-v2}
OPT_FLAGS=${OPT_FLAGS:--g0 -ffunction-sections -fdata-sections -fmerge-all-constants}
RELEASE_FLAGS=${RELEASE_FLAGS:--Oz -DNDEBUG}

mkdir -p "$1"
prefix=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

# fetch <file> <url> <sha256>
fetch() {
    curl -fsSL --retry 5 --retry-all-errors -o "$1" "$2"
    printf '%s  %s\n' "$3" "$1" | sha256sum -c -
}

fetch glfw.zip "https://github.com/glfw/glfw/releases/download/$GLFW_VERSION/glfw-$GLFW_VERSION.zip" "$GLFW_SHA256"
fetch ffmpeg.tar.xz "https://ffmpeg.org/releases/ffmpeg-$FFMPEG_VERSION.tar.xz" "$FFMPEG_SHA256"
unzip -q glfw.zip
tar -xJf ffmpeg.tar.xz

cmake -S "glfw-$GLFW_VERSION" -B glfw-build -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_FLAGS="$OPT_FLAGS -march=$CPU" \
    -DCMAKE_C_FLAGS_RELEASE="$RELEASE_FLAGS" \
    -DCMAKE_INSTALL_PREFIX="$prefix" \
    -DCMAKE_INSTALL_LIBDIR=lib \
    -DGLFW_LIBRARY_TYPE=STATIC \
    -DGLFW_INSTALL=ON \
    -DGLFW_BUILD_DOCS=OFF \
    -DGLFW_BUILD_EXAMPLES=OFF \
    -DGLFW_BUILD_TESTS=OFF
cmake --build glfw-build
cmake --install glfw-build

cd "ffmpeg-$FFMPEG_VERSION"
./configure \
    --prefix="$prefix" \
    --cc="${CC:-clang}" \
    --cxx="${CXX:-clang++}" \
    --arch=x86_64 --cpu="$CPU" --disable-runtime-cpudetect --optflags="$RELEASE_FLAGS" \
    --extra-cflags="$OPT_FLAGS -march=$CPU" \
    --extra-ldflags="${LDFLAGS:-}" \
    --enable-static --disable-shared --enable-pic \
    --disable-autodetect --disable-programs --disable-doc --disable-debug --disable-network \
    --disable-avdevice --disable-avfilter --disable-swscale \
    --disable-everything \
    --enable-demuxer=mov,ogg \
    --enable-decoder=aac,vorbis \
    --enable-parser=aac,vorbis
make -j"$(nproc)"
make install

mkdir -p "$prefix/licenses"
cp COPYING.LGPLv2.1 "$prefix/licenses/FFmpeg.txt"
cp "../glfw-$GLFW_VERSION/LICENSE.md" "$prefix/licenses/GLFW.md"
