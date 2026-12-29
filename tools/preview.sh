#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
demo=${PAWSPRINT_DEMO_BIN:-${CARGO_TARGET_DIR:-target}/release/demo}
test -x "$demo" || { echo "Build the Rust demo binary first" >&2; exit 1; }
"$demo" | ffmpeg -y -v error -f rawvideo -pixel_format rgba -video_size 640x300 -framerate 25 -i pipe:0 \
  -filter_complex 'split[a][b];[a]palettegen=reserve_transparent=0[p];[b][p]paletteuse=dither=bayer:bayer_scale=4' \
  -loop 0 dist/PawSprint.gif
test "$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames -of csv=p=0 dist/PawSprint.gif)" = 365

font=$(fc-match -f '%{file}' 'Noto Sans CJK SC')
panel() {
  mode=$1 rate=$2 frames=$3
  size=760x216 x=95 dx=190 y=174
  if [ "$mode" = brake ]; then size=560x226 x=94 dx=124 y=190; fi
  if [ "$mode" = click ]; then size=760x432; fi
  shift 3
  titles=''
  index=0
  for name in "$@"; do
    centre=$((x + dx * (index % 4)))
    if [ "$index" = 4 ]; then y=$((y+216)); fi
    titles="${titles}drawtext=fontfile='$font':fontsize=18:fontcolor=0x393830:x=$centre-text_w/2:y=$y:text='$name',"
    index=$((index+1))
  done
  "$demo" "--$mode" | ffmpeg -y -v error -f rawvideo -pixel_format rgba -video_size "$size" -framerate "$rate" -i pipe:0 \
    -filter_complex "${titles}split[a][b];[a]palettegen=reserve_transparent=0[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
    -loop 0 "dist/PawSprint-$mode.gif"
  test "$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames -of csv=p=0 "dist/PawSprint-$mode.gif")" = "$frames"
}
panel events 20/3 8 加载思考 选中文字 拖动 禁止操作
panel together 20 96 碰鼻舔毛 追逐玩球 吃鲜朗 相拥入睡
panel brake 25 70 快跑 指针停下 收步站稳 伸懒腰
panel click 10 16 左键拍球 右键拨球 中键击掌 双击扑球 向上追羽毛 向下扑羽毛 拖动叼球 停下洗脸
