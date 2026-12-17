#!/usr/bin/env python3
"""User-only install/upgrade or --remove. Preserve settings and modified files."""
import argparse
from hashlib import sha256
import json
import re
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--remove', action='store_true')
remove = parser.parse_args().remove
src = Path(__file__).resolve().parent
home = Path.home()
data = Path(os.getenv('XDG_DATA_HOME') or home / '.local/share')
app = home / 'Applications/AnsCalc.AppImage'
icon = data / 'icons/hicolor/256x256/apps/anscalc.png'
entry = data / 'applications/anscalc.desktop'
receipt = data / 'anscalc/install.json'
paths = (app, icon, entry)
for destination in (*paths, receipt):
    if (not destination.is_absolute() or '..' in destination.parts or
            any(p.is_symlink() for p in (destination, *destination.parents))):
        parser.error('Invalid or symlinked installation path')
old = {}
if receipt.exists():
    if not receipt.is_file() or receipt.stat().st_size > 65536:
        parser.error('Invalid receipt')
    try:
        old = json.loads(receipt.read_text())
    except (ValueError, RecursionError):
        parser.error('Unreadable receipt')
    if (not isinstance(old, dict) or set(old) != set(map(str, paths)) or
            not all(isinstance(v, str) and re.fullmatch('[0-9a-f]{64}', v) for v in old.values())):
        parser.error('Invalid receipt contents')
if remove and not old:
    parser.error('No managed installation here')
for path in paths:
    if path.is_symlink() or (path.exists() and (
            not path.is_file() or old.get(str(path)) != sha256(path.read_bytes()).hexdigest())):
        parser.error(f'Refusing to change unmanaged or modified file: {path}')

if remove:
    for path in reversed(paths):
        if str(path) in old:
            path.unlink(missing_ok=True)
    receipt.unlink()
    print('Removed AnsCalc. Preferences and memory retained.')
else:
    for name in ('SHA256SUMS','anscalc.desktop','AnsCalc-x86_64.AppImage','anscalc.png'):
        if (src/name).is_symlink() or not (src/name).is_file():
            parser.error('Missing or unsafe installer input')
    if any(c in str(app) for c in '\n\r"`$\\'):
        parser.error('Unsupported desktop Exec path')
    sums = {name: digest for digest, name in (line.split('  ', 1) for line in
            (src / 'SHA256SUMS').read_text().splitlines())}

    def verified(name):
        content = (src / name).read_bytes()
        if sha256(content).hexdigest() != sums[name]:
            parser.error(f'Bad checksum: {name}')
        return content

    exe = str(app).replace('%','%%')
    desktop = verified('anscalc.desktop').decode().replace('Exec=anscalc', f'Exec="{exe}"')
    files = {app: verified('AnsCalc-x86_64.AppImage'), icon: verified('anscalc.png'),
             entry: desktop.encode()}
    files[receipt] = json.dumps({str(p): sha256(b).hexdigest() for p,b in files.items()}).encode()
    from contextlib import ExitStack
    with ExitStack() as stack:
        staged = {}
        for path, content in files.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            temp = Path(stack.enter_context(TemporaryDirectory(dir=path.parent))) / path.name
            temp.write_bytes(content)
            temp.chmod(0o755 if path == app else 0o644)
            staged[path] = temp
        subprocess.run(['desktop-file-validate', staged[entry]], check=True)
        for path, temp in staged.items():
            temp.replace(path)
    print(f'Installed {app} and {entry}')
