"""python3 tests/linux_validate.py /absolute/path/to/Linux

Use the system Xcursor decoder. All install operations run in a private HOME.
No live desktop or X server is needed.
"""
import ctypes as c
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

ROLES = set("""default pointer text vertical-text wait progress help crosshair cell move
grab grabbing not-allowed copy alias zoom-in zoom-out ns-resize ew-resize nwse-resize
nesw-resize context-menu pencil up-arrow person location""".split())
SIZES = (24, 32, 40, 48, 64, 96)
ANIMATED = {'wait', 'progress'}
DELAY = 100
U = c.c_uint32


class Image(c.Structure):
    _fields_ = [(field, U) for field in 'version size width height xhot yhot delay'.split()] + [
        ('pixels', c.POINTER(U))]


class Images(c.Structure):
    _fields_ = [('count', c.c_int), ('images', c.POINTER(c.POINTER(Image))), ('name', c.c_char_p)]


lib = c.CDLL('libXcursor.so.1')
lib.XcursorFilenameLoadImages.argtypes = [c.c_char_p, c.c_int]
lib.XcursorFilenameLoadImages.restype = c.POINTER(Images)
lib.XcursorImagesDestroy.argtypes = [c.POINTER(Images)]
lib.XcursorImagesDestroy.restype = None


def validate_file(path):
    count = 12 if path.name in ANIMATED else 1
    data = path.read_bytes()
    magic, header, version, n = struct.unpack_from('<4sIII', data)
    assert (magic, header, version, n) == (b'Xcur', 16, 65536, len(SIZES) * count), path
    offset = header + 12 * n
    for index, size in enumerate(SIZES):
        result = lib.XcursorFilenameLoadImages(os.fsencode(path), size)
        assert result and result.contents.count == count, (path, size)
        hotspots, distinct = set(), set()
        try:
            for i in range(count):
                img = result.contents.images[i].contents
                assert img.version == 1 and img.delay == DELAY
                assert img.size == img.width == img.height == size
                assert 0 <= img.xhot < size and 0 <= img.yhot < size
                hotspots.add((img.xhot, img.yhot))
                kind, subtype, position = struct.unpack_from('<III', data, 16 + 12 * (index * count + i))
                assert (kind, subtype, position) == (0xfffd0002, size, offset)
                pixels = c.string_at(img.pixels, size * size * 4)
                if sys.byteorder == 'little':
                    assert pixels == data[position + 36:position + 36 + len(pixels)]
                pixel_data = data[position + 36:position + 36 + len(pixels)]
                assert 0 in pixel_data[3::4] and max(pixel_data[3::4]) >= 192, (path, size, i)
                assert not any(max(b, g, r) > a for b, g, r, a in struct.iter_unpack('BBBB', pixel_data)), (path, size)
                distinct.add(pixels)
                offset += 36 + len(pixels)
        finally:
            lib.XcursorImagesDestroy(result)
        assert len(hotspots) == 1 and len(distinct) >= min(2, count), (path, size, len(distinct))
    assert offset == len(data)


def check_installer(root):
    with TemporaryDirectory(prefix='PawSprint 测试 ') as tmp:
        home = Path(tmp)
        config = home / 'my config/niri/config.kdl'
        config.parent.mkdir(parents=True)
        conf = b'cursor { xcursor-theme "Adwaita"; xcursor-size 24; hide-after-inactive-ms 800; }\n// keep this'
        config.write_bytes(conf)
        data = home / 'my data'
        runtime = home / 'runtime'
        runtime.mkdir(mode=0o700)
        env = dict(PATH=os.environ.get('PATH', os.defpath), HOME=str(home),
                   XDG_RUNTIME_DIR=str(runtime), XDG_DATA_HOME=str(data),
                   XDG_CONFIG_HOME=str(config.parent.parent), NIRI_CONFIG=str(config))
        theme = data / 'icons/PawSprint'
        alias = home / '.icons/PawSprint'

        def run(*args, fail=False):
            # Bypass wrappers. Neither user services nor the live desktop are touched.
            result = subprocess.run([sys.executable, '-I', str(root / 'pawsprint.py'), *args], env=env,
                                    cwd=home, capture_output=True, text=True, timeout=20)
            assert bool(result.returncode) == fail, (args, result.stdout, result.stderr)

        run('install')
        assert config.read_bytes() == conf and alias.resolve() == theme
        assert (alias / 'cursors/left_ptr').resolve() == theme / 'cursors/default'
        if shutil.which('niri'):
            run('install', '--niri', '48')
            assert config.read_bytes().startswith(conf) and config.read_bytes().count(b'include') == 1
            assert b'xcursor-size 48' in (theme / '.niri.kdl').read_bytes()
            run('install', '--niri', '64')
            assert b'xcursor-size 64' in (theme / '.niri.kdl').read_bytes()
            assert config.read_bytes().count(b'include') == 1
            subprocess.run(['niri', 'validate', '-c', str(config)], env=env, check=True)
        else:
            print('No niri executable, skipping compositor integration checks')
        suffix = b'\n// edited during install\n'
        config.write_bytes(config.read_bytes() + suffix)
        original = config.read_bytes()
        default = theme / 'cursors/default'
        state = theme / '.pawsprint-install.json'
        overlay = theme / '.niri.kdl'
        overlay_before = overlay.read_bytes() if overlay.exists() else None
        current = default.read_bytes()
        # First simulate a local edit. Until it matches a recorded version,
        # neither an upgrade nor an uninstall should touch the installation.
        older = (theme / 'cursors/pointer').read_bytes()
        assert older != current
        default.write_bytes(older)
        run('install', fail=True)
        run('uninstall', fail=True)
        assert default.read_bytes() == older and config.read_bytes() == original
        record = json.loads(state.read_text('utf-8'))
        record['files']['cursors/default'] = sha256(older).hexdigest()
        state.write_text(json.dumps(record), encoding='utf-8')
        old_inode = theme.stat().st_ino
        # Fail an explicit size change after swapping the directories.
        config.write_bytes(original + b'\nbad_niri_config {')
        run('install', '--niri', '48', fail=True)
        assert theme.stat().st_ino == old_inode and default.read_bytes() == older
        assert json.loads(state.read_text('utf-8')) == record
        assert (overlay.read_bytes() if overlay.exists() else None) == overlay_before
        config.write_bytes(original)
        identity = config.stat()
        run('install')
        assert default.read_bytes() == current and alias.resolve() == theme
        assert config.read_bytes() == original and config.stat().st_ino == identity.st_ino
        assert config.stat().st_mtime_ns == identity.st_mtime_ns
        assert (overlay.read_bytes() if overlay.exists() else None) == overlay_before
        record['files']['cursors/default'] = sha256(current).hexdigest()
        assert json.loads(state.read_text('utf-8')) == record
        assert not list(theme.parent.glob('.PawSprint-*'))
        run('uninstall')
        assert not theme.exists() and not os.path.lexists(alias) and config.read_bytes() == conf + suffix
        run('uninstall')
        config.write_bytes(b'bad_niri_config {')
        run('install', '--niri', '48', fail=True)
        assert not theme.exists() and not os.path.lexists(alias)
        assert config.read_bytes() == b'bad_niri_config {'
        theme.mkdir()
        (theme / 'existing').write_bytes(b'intact')
        run('install', fail=True)
        run('uninstall', fail=True)
        assert (theme / 'existing').read_bytes() == b'intact'


def main(root):
    theme = root / 'PawSprint'
    cursors = theme / 'cursors'
    files = [p for p in cursors.iterdir() if not p.is_symlink()]
    links = [p for p in cursors.iterdir() if p.is_symlink()]
    assert 'Name=PawSprint' in (theme / 'index.theme').read_text('utf8')
    assert set(p.name for p in files) == ROLES
    for path in files:
        validate_file(path)
    for path in links:
        assert os.readlink(path) in ROLES and path.resolve().parent == cursors and path.is_file()
    assert len(links) >= 100
    for name in 'left_ptr xterm hand2 watch left_ptr_watch hand1 n-resize nw-resize fleur cross'.split():
        assert (cursors / name).is_file()
    print('libXcursor OK:', len(files), 'roles x', len(SIZES), 'sizes,', len(links), 'aliases, 2 busy animations')
    check_installer(root)
    print('Isolated installation, upgrade, rollback and removal OK')


if __name__ == '__main__':
    main(Path(sys.argv[1]).resolve())
