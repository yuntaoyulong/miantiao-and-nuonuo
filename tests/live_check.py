"""Check one or more PawSprint Live atlases. Run with dist/ or any paths to platform directories."""
from hashlib import sha256
from pathlib import Path
import sys
from PIL import Image

SIDE = 128
COLUMNS = 8
ROWS = 44


def atlas_file(path):
    if path.is_file():
        return path
    if path.name == 'Live':
        return path / 'cats.png'
    return path / 'Live/cats.png'


def check(path):
    events=path.name=='events.png'
    height=26 if events else ROWS
    with Image.open(path) as check_crc:
        assert check_crc.format == 'PNG'
        check_crc.verify()
    with Image.open(path) as atlas:
        assert atlas.mode == 'RGBA' and atlas.size == (COLUMNS*SIDE, height*SIDE), path
        rows = []
        for row in range(height):
            poses = []
            for col in range(COLUMNS):
                x, y = col * SIDE, row * SIDE
                frame = atlas.crop((x, y, x + SIDE, y + SIDE))
                alpha = frame.getchannel('A')
                bbox = alpha.getbbox()
                assert bbox, (path, row, col, 'empty cell')
                x0, y0, x1, y1 = bbox
                assert x0 > 0 and y0 > 0 and x1 < SIDE and y1 < SIDE, (path, row, col, 'edge contact', bbox)
                assert sum(alpha.histogram()[128:]) > SIDE*SIDE//25, (path, row, col, 'missing opaque content')
                poses.append(sha256(frame.tobytes()).digest())
            if events:
                assert len(set(poses))==(8 if row in (4,5) else 1),(row,'wrong event sequence')
            else:
                assert len(set(poses)) >= (8 if row >= 20 else 2), (row, 'missing poses')
            rows.append(tuple(poses))
        assert len(set(rows)) == height, 'duplicate rows'
        if not events:
            assert len(set(rows[16])) == 8, 'missing turn direction'
            for face in range(8):
                assert rows[25+face][-1] == rows[16][face], (face, 'jump on last step')
    print(f'{path} · {COLUMNS*height} non-empty cells, clear borders, distinct rows')
    return sha256(path.read_bytes()).digest()


if __name__ == '__main__':
    args = [Path(item) for item in sys.argv[1:]] or [Path('dist')]
    if len(args) == 1 and (args[0] / 'Linux').is_dir():
        args = [args[0] / platform for platform in ('Linux', 'Windows', 'macOS')]
    for name in ('cats.png','events.png'):
        hashes = {check(atlas_file(p).with_name(name)) for p in args}
        assert len(hashes) == 1, 'platform atlases differ'
    if len(args) > 1:
        print(f'{len(args)} byte-identical Live atlases')
