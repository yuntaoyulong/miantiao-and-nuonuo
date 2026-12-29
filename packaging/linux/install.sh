#!/bin/sh
set -eu
cd "$(dirname "$0")"
python3 -I ./pawsprint.py install "$@"
if [ "${1:-}" = "--niri" ]; then
  sh Live/enable.sh
fi
