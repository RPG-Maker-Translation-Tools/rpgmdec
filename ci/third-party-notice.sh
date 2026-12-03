#!/usr/bin/env bash
# Writes the third-party notice of a release for the C and C++ libraries.
# Usage: third-party-notice.sh <prefix of build-deps.sh> <output file>
set -euo pipefail

prefix=$1
output=$2
root=$(cd "$(dirname "$0")/.." && pwd)

section() {
    printf '\n## %s\n\n```text\n' "$1"
    cat "$2"
    printf '```\n'
}

{
    printf '# Third-party notices\n'
    section "Dear ImGui" "$root/licenses/imgui/LICENSE.txt"
    section "miniaudio" "$root/licenses/miniaudio/LICENSE"
    section "stb_image" "$root/licenses/stb/LICENSE"
    section "tinyfiledialogs (zlib license)" <(sed -n '1,2p' "$root/src/3rdparty/tinyfiledialogs.h")
    section "GLFW" "$prefix/licenses/GLFW.md"
    # Linked statically; the sources and this repository's build scripts allow relinking against another build.
    section "FFmpeg (LGPL 2.1 or later), unmodified, from https://ffmpeg.org/releases/" "$prefix/licenses/FFmpeg.txt"

    if [ -f /clang64/share/licenses/crt/COPYING.MinGW-w64-runtime.txt ]; then
        section "MinGW-w64 runtime" /clang64/share/licenses/crt/COPYING.MinGW-w64-runtime.txt
    fi
} > "$output"
