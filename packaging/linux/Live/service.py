"""Per-user installation of the optional Wayland companion."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

SOURCE = Path(__file__).resolve().parent
HOME = Path.home()
TARGET = HOME / '.local/lib/pawsprint-live'
USER_UNITS = Path(os.getenv('XDG_CONFIG_HOME') or HOME / '.config') / 'systemd/user'
NAME = 'pawsprint-live.service'
UNIT = USER_UNITS / NAME
MANIFEST = TARGET / '.pawsprint-live.json'
FILES_V2_0 = (TARGET / 'cats.png', TARGET / 'pawsprint-live', UNIT)
FILES = (TARGET / 'events.png', *FILES_V2_0)


def require(test, message):
    if not test:
        raise ValueError(message)


def ctl(*args, check=True):
    return subprocess.run(['systemctl', '--user', *args], check=check,
                          stdout=subprocess.PIPE, text=True, timeout=30)


def record():
    require(USER_UNITS.is_absolute(), 'XDG_CONFIG_HOME 必须是绝对路径。')
    if not os.path.lexists(TARGET):
        return None
    require(TARGET.is_dir() and not TARGET.is_symlink()
            and MANIFEST.is_file() and not MANIFEST.is_symlink(),
            f'{TARGET} 不是本安装器创建的目录，已保留。')
    data = json.loads(MANIFEST.read_text('utf-8'))
    require(isinstance(data, dict) and data.get('format') == 1
            and isinstance(data.get('files'), dict)
            and set(data['files']) in ({p.name for p in FILES_V2_0}, {p.name for p in FILES}),
            f'{MANIFEST} 安装记录无效。')
    return data['files']


def unchanged(path, hashes):
    return (path.is_file() and not path.is_symlink()
            and sha256(path.read_bytes()).hexdigest() == hashes[path.name])


def verify_unit(old):
    if old:
        require(unchanged(UNIT, old), f'{UNIT} 有改动或缺失，请先检查并恢复。')
    else:
        require(not os.path.lexists(UNIT), f'已有同名服务 {UNIT}，已保留。')
    # Do not replace, start or stop a distribution unit with the same name.
    result = ctl('show', '-p', 'FragmentPath', '--value', NAME, check=False)
    # systemctl versions differ on whether an unknown unit exits 0 or 4.
    require(result.returncode in (0, 4), '无法访问用户的 systemd 会话。')
    fragment = result.stdout.strip()
    require(not fragment or (old and Path(fragment).resolve() == UNIT.resolve()),
            f'检测到同名服务 {fragment}，未更改。')


def put(path, contents, *, create=False):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        staged = Path(f.name)
        try:
            f.write(contents)
            f.flush()
            staged.chmod(0o755 if path.name == 'pawsprint-live' else 0o600)
            if create:
                # Link atomically without replacing an untracked file, even
                # if it was created after preflight (including a symlink).
                os.link(staged, path)
            else:
                os.replace(staged, path)
        finally:
            staged.unlink(missing_ok=True)


def remove_if_empty():
    if TARGET.is_dir() and not any(TARGET.iterdir()):
        TARGET.rmdir()


def enable(old):
    files = {}
    for p in FILES:
        src = SOURCE / p.name
        require(src.is_file() and not src.is_symlink() and src.stat().st_size,
                f'缺少 {src}，请完整解压 Linux 安装包。')
        files[p] = src.read_bytes()
        if old and p.name in old:
            require(unchanged(p, old), f'{p} 有改动或缺失，已保留。')
        else:
            require(not os.path.lexists(p), f'{p} 不属于当前安装，已保留。')
    verify_unit(old)
    hashes = {p.name: sha256(data).hexdigest() for p, data in files.items()}
    files[MANIFEST] = json.dumps({'format': 1, 'files': hashes}).encode()
    previous = {p: p.read_bytes() for p in files
                if old and (p == MANIFEST or p.name in old)}
    was_enabled = old and ctl('is-enabled', '--quiet', NAME, check=False).returncode == 0
    was_running = old and ctl('is-active', '--quiet', NAME, check=False).returncode == 0
    USER_UNITS.mkdir(parents=True, exist_ok=True)
    if not old:
        TARGET.mkdir(mode=0o700, parents=True)
    written = []
    try:
        for path, data in files.items():
            if previous.get(path) != data:
                put(path, data, create=path not in previous)
                written.append(path)
        ctl('daemon-reload')
        ctl('enable', '--now', NAME)
        if was_running and written:
            ctl('restart', NAME)
        time.sleep(0.25)
        require(ctl('is-active', '--quiet', NAME, check=False).returncode == 0,
                '跟随程序未启动。请运行 journalctl --user -u pawsprint-live.service -n 20 查看原因。')
    except BaseException:
        # The running executable keeps its inode until restart. Put the old
        # files back first on upgrades, then return to the previous unit state.
        try:
            if not was_enabled:
                ctl('disable', '--now', NAME, check=False)
            elif not was_running:
                ctl('stop', NAME, check=False)
        finally:
            for path in reversed(written):
                if path in previous:
                    put(path, previous[path])
                else:
                    path.unlink(missing_ok=True)
            remove_if_empty()
            ctl('daemon-reload', check=False)
            if was_running:
                ctl('restart', NAME, check=False)
        raise
    print('已启动 PawSprint 双猫跟随，并启用图形会话自启动。')


def disable(old):
    if not old:
        print('未安装 PawSprint 跟随程序。')
        return
    verify_unit(old)
    ctl('disable', '--now', NAME)
    for path in FILES:
        if path.name not in old:
            continue
        if unchanged(path, old):
            path.unlink()
        elif os.path.lexists(path):
            print(f'保留已改动的文件 {path}')
    MANIFEST.unlink()
    remove_if_empty()
    ctl('daemon-reload')
    print('已停止并卸载 PawSprint 跟随程序。')


if __name__ == '__main__':
    try:
        if sys.argv[1] == 'disable':
            disable(record() if os.path.lexists(MANIFEST) else None)
        else:
            enable(record())
    except (ValueError, OSError, subprocess.SubprocessError) as exc:
        sys.exit(f'PawSprint Live — {exc}')
