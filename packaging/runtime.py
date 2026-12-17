"""Rebuild the launcher from the release archive in a networkless disposable directory."""
from pathlib import Path
import subprocess, tempfile, shutil, hashlib

inputs = Path('third-party/runtime')
if not inputs.exists():
    inputs = Path('target/m8-runtime-src')
output = Path('target/runtime-v4')
if output.exists():
    raise SystemExit('Keep existing runtime; use a fresh directory')
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    for line in Path('packaging/notices/Origins.txt').read_text().splitlines():
        digest, name, url = line.split('  ')
        if name.endswith(('.tar.gz','.tar.xz','.patch')):
            shutil.copyfile(inputs/name, root/name)
            if hashlib.sha256((root/name).read_bytes()).hexdigest() != digest:
                raise SystemExit('Bad source checksum: '+name)
    work = root/'work'
    work.mkdir()
    p = subprocess.run(['bwrap','--unshare-all','--die-with-parent','--ro-bind','/usr','/usr',
        '--symlink','usr/lib','/lib','--symlink','usr/lib','/lib64','--symlink','usr/bin','/bin',
        '--ro-bind','/etc','/etc','--proc','/proc','--dev','/dev','--tmpfs','/tmp',
        '--ro-bind',root,'/inputs','--bind',work,'/build','--ro-bind',Path('packaging/runtime.sh').resolve(),'/run.sh',
        '--clearenv','--setenv','HOME','/tmp','--setenv','PATH','/usr/bin','--chdir','/build','bash','/run.sh'],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if p.returncode:
        raise SystemExit(p.stdout[-1400:])
    output.parent.mkdir(exist_ok=True)
    shutil.copy2(work/'runtime',output)
    print(hashlib.sha256(output.read_bytes()).hexdigest(),output)
