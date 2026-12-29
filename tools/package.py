"""Assemble per-platform archives. Keep Xcursor aliases and no local names."""
from hashlib import sha256
from pathlib import Path
from shutil import copyfile
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'dist'

def clean(info):
    info.uid = info.gid = 0
    info.uname = info.gname = ''
    info.mtime = 0
    info.pax_headers = {}
    return info


def archive(target, files, relative, prefix):
    with zipfile.ZipFile(target, 'w', zipfile.ZIP_DEFLATED, compresslevel=7) as z:
        for path in sorted(files):
            if path.is_file() and not path.is_symlink() and '__pycache__' not in path.parts:
                item = zipfile.ZipInfo((Path(prefix) / path.relative_to(relative)).as_posix())
                item.external_attr = (0o100755 if path.suffix in ('.sh','.command') else 0o100644) << 16
                z.writestr(item, path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=7)
    with zipfile.ZipFile(target) as z:
        if z.testzip() is not None:
            raise RuntimeError(f'Archive validation failed in {target.name}')


if __name__ == '__main__':
    for platform in ('Linux', 'Windows', 'macOS'):
        for notice in ('LICENSE', 'THIRD-PARTY-NOTICES.txt'):
            copyfile(ROOT / notice, DIST / platform / notice)
    targets = [DIST / 'PawSprint-Linux.tar.gz']
    with tarfile.open(targets[0], 'w:gz', dereference=False, compresslevel=6) as t:
        t.add(DIST / 'Linux', arcname='PawSprint-Linux', filter=clean)
    for platform in ('Windows', 'macOS'):
        base = DIST / platform
        dest = DIST / f'PawSprint-{platform}.zip'
        archive(dest, base.rglob('*'), base, dest.stem)
        targets.append(dest)
    source = [ROOT / f for f in ('Cargo.toml', 'Cargo.lock', 'README.md', 'LICENSE', 'THIRD-PARTY-NOTICES.txt', '.gitignore', '.gitattributes', 'live/Cargo.toml', 'live/Cargo.lock')]
    for folder in ('src', 'assets', 'packaging', 'tools', 'tests', 'live/src', 'docs'):
        source.extend((ROOT / folder).rglob('*'))
    # Package Android source only. Never include signing keys or local build files.
    for pattern in ('AndroidManifest.xml', 'README.md', '*.sh', 'res/**/*.xml',
                    'src/**/*.java', 'tests/*.java', 'tests/*.py'):
        source.extend((ROOT / 'android').glob(pattern))
    dest = DIST / 'PawSprint-source.zip'
    archive(dest, source, ROOT, 'PawSprint')
    targets += [dest, DIST / 'PawSprint.gif', DIST / 'PawSprint-events.gif', DIST / 'PawSprint-together.gif', DIST / 'PawSprint-brake.gif', DIST / 'PawSprint-click.gif', DIST / 'PawSprint.html']
    with (DIST / 'SHA256SUMS').open('w', encoding='utf-8') as f:
        for p in targets:
            print(f'{p.name}  {p.stat().st_size / 1048576:.2f} MiB')
            f.write(f'{sha256(p.read_bytes()).hexdigest()}  {p.name}\n')
