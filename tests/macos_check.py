"""Read back a Mousecape plist and all embedded PNGs. Pillow is only used here."""
import io
import math
from pathlib import Path
import plistlib
import sys
from PIL import Image


def check(path):
    if path.is_dir():
        path /= 'PawSprint.cape'
    with path.open('rb') as f:
        data = plistlib.load(f)
    assert data['MinimumVersion'] == data['Version'] == 2.0
    portraits=path.name=='PawSprint-Portraits.cape'
    assert data['Identifier'] == ('io.pawsprint.portraits' if portraits else 'io.pawsprint.duo')
    assert data['CapeName'] == ('PawSprint Portraits' if portraits else 'PawSprint') and data['CapeVersion'] == 2.0
    assert data['HiDPI'] and not data['Cloud'] and data['Author']
    cursors = data['Cursors']
    cg = 'com.apple.coregraphics.'
    named = ('Arrow', 'ArrowS', 'IBeam', 'IBeamS', 'IBeamXOR', 'Wait',
             'Move', 'Alias', 'Copy', 'ArrowCtx')
    numeric = (2, 3, 4, 5, 7, 8, 11, 12, 13, *range(17, 25), *range(26, 39), *range(40, 44))
    expected = {cg + name for name in named} | {f'com.apple.cursor.{k}' for k in numeric}
    assert cursors.keys() == expected, cursors.keys() ^ expected
    for name in ('Arrow', 'IBeam'):
        assert cursors[cg + name] == cursors[cg + name + 'S']
    unique = set()
    for role, item in cursors.items():
        assert item['PointsWide'] == item['PointsHigh'] == 48
        assert 0 <= item['HotSpotX'] < 48 and 0 <= item['HotSpotY'] < 48
        n = item['FrameCount']
        busy = role in {cg + 'Wait', 'com.apple.cursor.4'}
        assert n == (12 if busy else 1) and math.isclose(item['FrameDuration'], 0.1), (role, n)
        reps = item['Representations']
        assert len(reps) == 2
        if tuple(reps) in unique:
            continue
        unique.add(tuple(reps))
        for size, blob in zip((48, 96), reps):
            with Image.open(io.BytesIO(blob)) as check_crc:
                assert check_crc.format == 'PNG'
                check_crc.verify()
            with Image.open(io.BytesIO(blob)) as image:
                assert image.size == (size, size*n) and image.mode == 'RGBA'
                phases = set()
                for i in range(n):
                    frame = image.crop((0, size*i, size, size*(i+1)))
                    lo, hi = frame.getextrema()[3]
                    assert lo == 0 and hi > 235, (role, size, i, lo, hi)
                    phases.add(frame.tobytes())
                assert (len(phases) > 1) == busy, (role, size, len(phases))
    assert len(unique) == 22, len(unique)
    print(f'{path.name} · {len(cursors)} identifiers, {len(unique)} roles, 2 busy animations, 1x + 2x PNG, verified')


if __name__ == '__main__':
    root=Path(sys.argv[1])
    check(root)
    if root.is_dir():check(root/'PawSprint-Portraits.cape')
