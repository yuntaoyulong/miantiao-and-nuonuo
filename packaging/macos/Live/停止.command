#!/bin/sh
set -eu
cd "$(dirname "$0")"
exec /usr/bin/osascript -l JavaScript ./PawSprint.js stop
