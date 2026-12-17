"""Run against an extracted distribution. Never use the real home directory."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

with tempfile.TemporaryDirectory(prefix='test installer ') as tmp:
    home = Path(tmp)
    src = home/'bundle'
    shutil.copytree(sys.argv[1], src)
    env = dict(HOME=tmp, PATH=os.environ['PATH'])
    app = home/'Applications/AnsCalc.AppImage'
    receipt = home/'.local/share/anscalc/install.json'

    def run(*args, reject=False):
        p = subprocess.run([sys.executable, src/'install.py', *args], env=env,
                           capture_output=True, timeout=15)
        if bool(p.returncode) != reject:
            raise SystemExit(f'Unexpected installer result: {args} {p.returncode}')

    outside = home/'unmanaged'
    outside.mkdir()
    app.parent.symlink_to(outside)
    run(reject=True)
    assert not list(outside.iterdir())
    app.parent.unlink()
    icon = src/'anscalc.png'
    original = icon.read_bytes()
    icon.write_bytes(original+b'x')
    run(reject=True)
    assert not app.exists()
    icon.write_bytes(original)
    run()
    run()
    saved = receipt.read_bytes()
    for bad in (b'{', b'[]', b'{}', b'{"extra":true}'):
        receipt.write_bytes(bad)
        run('--remove', reject=True)
        assert app.exists()
    receipt.write_bytes(saved)
    run('--remove')
    assert not app.exists()
    print('PASS installer integrity, parent symlink, receipts, spaces and removal')
