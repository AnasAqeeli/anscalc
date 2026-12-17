"""Build from a source allowlist twice. Publish locally only after both gates pass."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess as sp
import tarfile
import tomllib
from tempfile import TemporaryDirectory

from privacy import CARGO, HOME, scan

ROOT = Path.cwd()
VERSION = tomllib.loads((ROOT/'Cargo.toml').read_text())['workspace']['package']['version']
OUTPUT = ROOT / 'dist' / f'v{VERSION}-local.4'
FILES = ('Cargo.toml Cargo.lock LICENSE README.md CHANGELOG.md SECURITY.md calculator.png '
         '.github/workflows/check.yml .github/ISSUE_TEMPLATE/bug.md packaging/security_test.py '
         'spec/m8_ridge.py packaging/sources.py packaging/runtime.py packaging/runtime.sh ans-orbit.svg ans-orbit.png anscalc.svg '
         'anscalc.png ridge.png packaging/AppRun packaging/fonts.conf packaging/anscalc.desktop '
         'packaging/review.sh packaging/install.py packaging/check.py packaging/bench.py '
         'packaging/fuzzel-check.py packaging/release.py packaging/privacy.py packaging/clean.py')


def export(dest):
    files = list(map(Path, FILES.split()))
    notices = Path('packaging/notices')
    files.append(notices/'Origins.txt')
    for line in (notices/'Origins.txt').read_text().splitlines():
        _, name, _ = line.split('  ')
        if name.endswith(('.tar.gz','.tar.xz')):
            docs = list(notices.glob(name+'_LICENSE*')) + list(notices.glob(name+'_COPY*')) + list(notices.glob(name+'_LGPL*'))
            if not docs:
                raise SystemExit('Missing runtime notice for '+name)
            files.extend(docs)
        elif not name.endswith('.patch'):
            files.append(notices/name)
    files.extend(p for p in Path('crates').rglob('*') if p.suffix in ('.rs', '.slint') or p.name == 'Cargo.toml')
    for p in files:
        if p.resolve() != ROOT / p:
            raise SystemExit('Unexpected symlink in source')
        (dest / p).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(p, dest / p)
    scan(dest)


def archive(src, output, label):
    def neutral(info):
        info.uid = info.gid = 0
        info.uname = info.gname = ''
        return info
    with tarfile.open(output, 'w:gz') as tar:
        tar.add(src, arcname=label, filter=neutral)
    with TemporaryDirectory() as tmp, tarfile.open(output) as tar:
        tar.extractall(tmp, filter='data')
        scan(Path(tmp))


def build(source, work):
    shutil.copytree(source, work)
    target = work / 'target'
    target.mkdir()
    for name in ('m3-tool',):
        cached = ROOT / 'target' / name
        if cached.is_file():
            shutil.copyfile(cached, target / name)
    mappings = [(HOME, '/build/home'), (CARGO, '/build/cargo'), (ROOT, '/build/origin'),
                (work, '/build/src'), (target, '/build/target')]
    flags = [f'--remap-path-prefix={path}={alias}' for path, alias in mappings]
    env = {k:os.environ[k] for k in ('PATH','HOME','CARGO_HOME','RUSTUP_HOME','LANG') if k in os.environ}
    env.update(CARGO_TARGET_DIR=str(target), CARGO_ENCODED_RUSTFLAGS='\x1f'.join(flags),
               PYTHONDONTWRITEBYTECODE='1')
    sp.run(['cargo','build','--release','--locked','--bin','anscalc','--quiet'], cwd=work, env=env, check=True)
    scan(target / 'release/anscalc', [work, work.parent.name])
    env['ANSCALC_PRIVATE_MARKERS'] = '\n'.join([env.get('ANSCALC_PRIVATE_MARKERS',''), str(ROOT), work.parent.name])
    sp.run(['sh','packaging/review.sh'], cwd=work, env=env, check=True)
    sp.run(['sha256sum','-c','SHA256SUMS'], cwd=work/'dist', check=True)


if __name__ == '__main__':
    if OUTPUT.exists():
        raise SystemExit('Review output already exists')
    with TemporaryDirectory(prefix='anscalc-') as stage:
        source = Path(stage) / 'source'
        export(source)
        from sources import collect
        collect(source)
        for number in (1, 2):
            with TemporaryDirectory(prefix=f'probe{number}-') as tmp:
                work = Path(tmp) / 'anscalc'
                build(source, work)
                if number == 2:
                    shutil.copytree(work/'dist', Path(stage)/'dist')
        image = Path(stage)/'AnsCalc-x86_64.AppImage'
        shutil.copytree(Path(stage)/'dist/licenses',source/'third-party/licenses')
        shutil.copy2(Path(stage)/'dist'/image.name, image)
        for folder, suffix in [('source','source'), ('dist','x86_64')]:
            archive(Path(stage)/folder, Path(stage)/f'AnsCalc-{VERSION}-{suffix}.tar.gz', f'AnsCalc-{folder}')
        with (Path(stage)/'SHA256SUMS').open('w') as sums:
            for path in [image, *sorted(Path(stage).glob('*.tar.gz'))]:
                print(hashlib.sha256(path.read_bytes()).hexdigest(), path.name, sep='  ', file=sums)
        scan(Path(stage))
        shutil.copytree(stage, OUTPUT)
