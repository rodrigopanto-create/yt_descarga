#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "Usage: $0 NDK_PATH OUTPUT_DIRECTORY" >&2
    exit 2
fi

root=$(cd "$(dirname "$0")/.." && pwd)
ndk=$(cygpath -u "$1")
toolchain="$ndk/toolchains/llvm/prebuilt/windows-x86_64/bin"
test -x "$toolchain/clang.exe"
mkdir -p "$2"
output=$(cd "$2" && pwd)
case "$output/" in
    "$root/relink/"*) echo "Output must be outside relink/." >&2; exit 2 ;;
esac
if [ -e "$output/ffmpeg" ] || [ -e "$output/ffprobe" ]; then
    echo "Output executables already exist; choose an empty directory." >&2
    exit 2
fi
cd "$root/relink"

text_objects=(
    fftools/textformat/avtextformat.o fftools/textformat/tf_compact.o
    fftools/textformat/tf_default.o fftools/textformat/tf_flat.o
    fftools/textformat/tf_ini.o fftools/textformat/tf_json.o
    fftools/textformat/tf_mermaid.o fftools/textformat/tf_xml.o
    fftools/textformat/tw_avio.o fftools/textformat/tw_buffer.o
    fftools/textformat/tw_stdout.o
)
common=(fftools/cmdutils.o fftools/opt_common.o)
video_objects=(
    fftools/ffmpeg_dec.o fftools/ffmpeg_demux.o fftools/ffmpeg_enc.o
    fftools/ffmpeg_filter.o fftools/ffmpeg_hw.o fftools/ffmpeg_mux.o
    fftools/ffmpeg_mux_init.o fftools/ffmpeg_opt.o fftools/ffmpeg_sched.o
    fftools/graph/graphprint.o fftools/sync_queue.o fftools/thread_queue.o
)
libraries=(-lavfilter -lavformat -lavcodec -lswresample -lswscale -lavutil)
system_libraries=(
    -pthread -lm -latomic -lm -latomic -pthread -lm -latomic
    -lmp3lame -lm -lm -latomic -lm -latomic -lm -latomic
    -landroid -lmediandk -pthread
)
flags=(
    --target=aarch64-linux-android21 -Llib
    -Wl,-z,max-page-size=16384 -Wl,--as-needed -Wl,-z,noexecstack
    -Qunused-arguments -fPIE -pie
)

"$toolchain/clang.exe" "${flags[@]}" -o "$output/ffmpeg" \
    "${video_objects[@]}" "${text_objects[@]}" \
    fftools/resources/resman.o fftools/resources/graph.html.o \
    fftools/resources/graph.css.o "${common[@]}" fftools/ffmpeg.o \
    "${libraries[@]}" "${system_libraries[@]}"
"$toolchain/clang.exe" "${flags[@]}" -o "$output/ffprobe" \
    "${text_objects[@]}" "${common[@]}" fftools/ffprobe.o \
    "${libraries[@]}" "${system_libraries[@]}"

echo "Executables written to $output; originals were not changed."
