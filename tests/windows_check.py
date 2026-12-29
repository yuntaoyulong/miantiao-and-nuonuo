#!/usr/bin/env python3
"""Validate PawSprint's Windows distribution without running its installer."""
import argparse
import struct
from pathlib import Path

ROLES = set("""
default pointer text vertical-text wait progress help crosshair cell move grab grabbing
not-allowed copy alias zoom-in zoom-out ns-resize ew-resize nwse-resize nesw-resize
context-menu pencil up-arrow person location
""".split())
SIZES = (32, 48, 64, 96)
STEPS = 12
JIFFIES = 6  # 100 ms in 1/60 second units.
MASK_BITS = b"1" + b"0" * 255


def require(condition, message):
    if not condition:
        raise ValueError(message)


def chunks(data):
    """Read a sequence of RIFF chunks with even-byte alignment."""
    offset = 0
    while offset < len(data):
        tag, length = struct.unpack_from("<4sI", data, offset)
        first = offset + 8
        end = first + length
        offset = end + length % 2
        require(offset <= len(data), f"truncated {tag!r} chunk")
        yield tag, data[first:end]


def check_cur(data, side):
    require(struct.unpack_from("<3H", data) == (0, 2, 1), "invalid CUR header")
    w, h, palette, reserved, x, y, n, start = struct.unpack_from("<4B2H2I", data, 6)
    require((w, h, palette, reserved) == (side, side, 0, 0), "invalid CUR directory")
    require(x < side and y < side, "hotspot outside the canvas")
    stride = ((side + 31) // 32) * 4
    plane = 4 * side * side
    length = plane + stride * side
    require(start == 22 and n == length + 40 and len(data) == start + n, "bad CUR length")
    header = struct.unpack_from("<IiiHHIIiiII", data, start)
    require(header == (40, side, 2 * side, 1, 32, 0, length, 0, 0, 0, 0),
            "invalid 32-bit uncompressed DIB")
    pixels = data[start + 40:start + 40 + plane]
    mask = data[start + 40 + plane:]
    alpha = pixels[3::4]
    require(0 in alpha and max(alpha) > 0, "missing artwork or transparency")
    # BGRA and AND rows run bottom-up. AND uses MSB first and zero DWORD padding.
    bits = alpha.translate(MASK_BITS)
    for row in range(side):
        expected = int(bits[row * side:(row + 1) * side], 2) << (stride * 8 - side)
        actual = int.from_bytes(mask[row * stride:(row + 1) * stride], "big")
        require(actual == expected, f"AND mask differs from alpha at DIB row {row}")
    return (x, y), pixels


def check_ani(blob, side):
    outer = list(chunks(blob))
    require(len(outer) == 1 and outer[0][0] == b"RIFF", "invalid RIFF")
    form = outer[0][1]
    require(form.startswith(b"ACON"), "not an ACON file")
    entries = list(chunks(form[4:]))
    require([tag for tag, _ in entries] == [b"anih", b"rate", b"LIST"], "unexpected ANI chunks")
    header, rates, frames = (data for _, data in entries)
    require(struct.unpack("<9I", header) == (36, STEPS, STEPS, 0, 0, 0, 0, JIFFIES, 1),
            "invalid ANI header or frame duration")
    require(struct.unpack(f"<{STEPS}I", rates) == (JIFFIES,) * STEPS, "uneven frame rate")
    require(frames.startswith(b"fram"), "missing frame list")
    items = list(chunks(frames[4:]))
    require(len(items) == STEPS, "wrong frame count")
    art = set()
    hotspots = set()
    for index, (tag, data) in enumerate(items):
        require(tag == b"icon", f"frame {index} is not an icon")
        try:
            hot, pixels = check_cur(data, side)
        except (ValueError, struct.error) as exc:
            raise ValueError(f"frame {index}: {exc}") from exc
        hotspots.add(hot)
        art.add(pixels)
    require(len(hotspots) == 1, "hotspot moves during animation")
    return len(art)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="Windows directory containing 32, 48, 64 and 96")
    root = parser.parse_args().root
    expected = {root / str(side) / (name + ".ani") for side in SIZES for name in ROLES}
    actual = set(root.glob("*/*.ani"))
    if actual != expected:
        raise SystemExit(f"Missing: {sorted(expected - actual)}. Extra: {sorted(actual - expected)}.")
    counts = []
    for path in sorted(expected):
        try:
            phases = check_ani(path.read_bytes(), int(path.parent.name))
            animated = path.stem in {'wait', 'progress'}
            require((phases > 1) == animated, f"unexpected number of distinct poses ({phases})")
            counts.append(phases)
        except (ValueError, struct.error, OSError) as exc:
            raise SystemExit(f"{path}: {exc}") from exc
    print(f"Windows: {len(counts)} ANI files, {len(counts) * STEPS} frames, "
          f"{min(counts)}–{max(counts)} distinct frames per file. Timing, hotspots and masks OK.")


if __name__ == "__main__":
    main()
