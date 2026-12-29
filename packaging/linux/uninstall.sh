#!/bin/sh
set -eu
cd "$(dirname "$0")"
sh Live/disable.sh
exec python3 -I ./pawsprint.py uninstall
