"""Install or undo a per-user PawSprint theme, optionally overriding niri's cursor."""
import argparse
from contextlib import contextmanager
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

NAME = 'PawSprint'
HOME = Path.home()
PACKAGE = Path(__file__).resolve().parent / NAME
THEME = Path(os.getenv('XDG_DATA_HOME') or HOME / '.local/share') / 'icons' / NAME
LEGACY = HOME / '.icons' / NAME
CONFIG = Path(os.getenv('XDG_CONFIG_HOME') or HOME / '.config') / 'niri/config.kdl'
STATE = THEME / '.pawsprint-install.json'
OVERLAY = THEME / '.niri.kdl'
SIZES = (24, 32, 40, 48, 64, 96)


def check(ok, why):
    if not ok:
        raise ValueError(why)


def inventory(folder):
    """Ignore installer metadata. Check symlink text, not its target's contents."""
    result = {}
    for item in sorted(folder.rglob('*')):
        if item in (STATE, OVERLAY):
            continue
        pos = item.relative_to(folder)
        if item.is_symlink():
            target = os.readlink(item)
            check(pos.parent == Path('cursors') and Path(target).name == target
                  and not (item.parent / target).is_symlink() and item.is_file(),
                  f'无效链接 {item}')
            result[str(pos)] = '->' + target
        elif item.is_dir():
            result[str(pos)] = 'dir'
        else:
            check(item.is_file(), f'不支持的文件 {item}')
            result[str(pos)] = sha256(item.read_bytes()).hexdigest()
    return result


def write(path, contents, *, validate=False):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False, suffix='.kdl') as temp:
        tmp = Path(temp.name)
        temp.write(contents)
    try:
        if path.exists():
            shutil.copymode(path, tmp)
        if validate:
            subprocess.run(['niri', 'validate', '-c', str(tmp)], check=True)
        os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)


def load():
    check(not THEME.is_symlink() and STATE.is_file() and not STATE.is_symlink(),
          f'{THEME} 已存在且不属于本安装器，未覆盖。')
    data = json.loads(STATE.read_text('utf-8'))
    check(data.get('format') == 1 and inventory(THEME) == data['files'],
          f'{THEME} 中的内容发生过变化，已保留。请先备份或移出改动。')
    size = data.get('size')
    check(not OVERLAY.is_symlink() and
          ((size in SIZES and OVERLAY.read_bytes() == kdl(size))
           if size else not OVERLAY.exists()), '专用光标配置发生过变化，已保留。')
    return data


def kdl(size):
    return ('cursor {\n    xcursor-theme "PawSprint"\n    xcursor-size %d\n}\n' % size).encode()


def include_line():
    quoted = json.dumps(str(OVERLAY), ensure_ascii=False)
    return ('\ninclude optional=true ' + quoted + ' // PawSprint cursor\n').encode()


def configure(data, size):
    previous = data.get('size')
    if size == previous and not size:
        return
    path = (Path(data['config']) if previous else
            Path(os.getenv('NIRI_CONFIG') or CONFIG).expanduser().resolve())
    check(path.is_file() and not path.is_symlink(),
          f'找不到可用的 niri 配置 {path}，仅安装可运行 sh install.sh。')
    original = path.read_bytes()
    line = include_line()
    check(original.count(line) == int(bool(previous)),
          '光标 include 已被手动改动。请检查 niri 配置，避免重复或误删。')
    updated = (original if previous else original + line) if size else original.replace(line, b'', 1)
    if size:
        write(OVERLAY, kdl(size))
    try:
        if updated != original:
            write(path, updated, validate=True)
        else:
            subprocess.run(['niri', 'validate', '-c', str(path)], check=True)
    except BaseException:
        if previous:
            write(OVERLAY, kdl(previous))
        else:
            OVERLAY.unlink(missing_ok=True)
        raise
    if not size:
        OVERLAY.unlink(missing_ok=True)
    data.update(size=size, config=str(path))


def remove_link(data):
    if (data['legacy'] and LEGACY.is_symlink()
            and os.readlink(LEGACY) == str(THEME)):
        LEGACY.unlink()


def exchange(left, right):
    """Atomically swap two non-empty theme directories on Linux."""
    swap = getattr(ctypes.CDLL(None, use_errno=True), 'renameat2', None)
    check(swap is not None, '当前系统缺少 renameat2，未替换原主题。')
    at_fdcwd, rename_exchange = -100, 2
    if swap(at_fdcwd, os.fsencode(left), at_fdcwd, os.fsencode(right), rename_exchange):
        err = ctypes.get_errno()
        raise OSError(err, os.strerror(err), str(right))


@contextmanager
def publish(old, data):
    """Keep the verified previous installation intact until setup completes."""
    if old and old['files'] == data['files']:
        yield
        return
    THEME.parent.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='.PawSprint-', dir=THEME.parent))
    staged = work / NAME
    keep_backup = False
    try:
        shutil.copytree(PACKAGE, staged, symlinks=True)
        check(inventory(staged) == data['files'], '复制校验失败。')
        if data.get('size'):
            shutil.copy2(OVERLAY, staged / OVERLAY.name)
        write(staged / STATE.name, json.dumps(data, ensure_ascii=False).encode())
        if old:
            check(load() == old, '安装期间原主题发生变化，已停止更新。')
            exchange(staged, THEME)
        else:
            staged.rename(THEME)
        try:
            yield
        except BaseException:
            if old:
                keep_backup = True
                exchange(staged, THEME)
                keep_backup = False
            else:
                THEME.rename(staged)
            raise
    finally:
        if keep_backup:
            print(f'原主题已保留在 {staged}', file=sys.stderr)
        else:
            shutil.rmtree(work)


def install(size):
    check((PACKAGE / 'index.theme').is_file() and (PACKAGE / 'cursors/left_ptr').is_file(),
          '主题不完整，请完整解压 Linux 的 tar.gz 文件。')
    files = inventory(PACKAGE)
    check(STATE.name not in files and OVERLAY.name not in files, '安装包内含本地配置，已停止。')
    old = load() if os.path.lexists(THEME) else None
    data = dict(old or {'format': 1, 'legacy': False}, files=files)
    previous = data.get('size')
    create_link = False
    if LEGACY.parent.resolve() != THEME.parent.resolve():
        if os.path.lexists(LEGACY):
            check(LEGACY.resolve() == THEME.resolve(), f'已有同名目录 {LEGACY}，未覆盖。')
        else:
            create_link = data['legacy'] = True
    with publish(old, data):
        created = False
        try:
            if create_link:
                LEGACY.parent.mkdir(exist_ok=True, parents=True)
                LEGACY.symlink_to(THEME, target_is_directory=True)
                created = True
            if size and size != previous:
                configure(data, size)
            if created or data.get('size') != previous:
                write(STATE, json.dumps(data, ensure_ascii=False).encode())
        except BaseException:
            if created:
                remove_link(data)
            if data.get('size') != previous:
                configure(data, previous)
            raise
    action = '已更新' if old and old['files'] != files else '已安装'
    print(f'{action} {THEME}')
    if data.get('size'):
        print(f"niri 已设置 PawSprint，尺寸 {data['size']}。")
    else:
        print('可在桌面光标设置中选择 PawSprint。')


def uninstall():
    if not os.path.lexists(THEME):
        print('未找到已安装的 PawSprint。')
        return
    data = load()
    configure(data, None)
    remove_link(data)
    shutil.rmtree(THEME)
    print('已卸载 PawSprint。若曾自动配置 niri，其原有光标设置已恢复。')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description='PawSprint · 双猫光标')
    parser.add_argument('action', choices=('install', 'uninstall'))
    parser.add_argument('--niri', nargs='?', const=64, type=int, choices=SIZES)
    args = parser.parse_args()
    try:
        check(THEME.is_absolute(), '请将 XDG_DATA_HOME 设为绝对路径。')
        if args.action == 'install':
            install(args.niri)
        else:
            uninstall()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f'PawSprint — {exc}')
