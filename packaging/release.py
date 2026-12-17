"""Invoked by sh packaging/review.sh after the pinned tool checks."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess as sp
import tempfile
from privacy import scan

dist = Path('dist')
image = dist / 'AnsCalc-x86_64.AppImage'
native = dist / 'anscalc'
dist.mkdir()


def put(src, dest, mode=0o644):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dest)
    dest.chmod(mode)


def notices(dest):
    active = set(sp.check_output(['cargo','tree','--workspace','--offline','--locked',
        '--prefix','none','--edges','normal,build','--format','{p}'],text=True).splitlines())
    active = {tuple(line.split()[:2]) for line in active if line.strip()}
    supplemental = Path('packaging/notices')
    for line in (supplemental/'Origins.txt').read_text().splitlines():
        checksum, name, _ = line.split('  ')
        if '_LICENSE' in name and hashlib.sha256((supplemental/name).read_bytes()).hexdigest() != checksum:
            raise SystemExit('Changed notice: ' + name)
    shutil.copytree(supplemental, dest.parent/'upstream')
    metadata = json.loads(sp.check_output(['cargo', 'metadata', '--locked', '--offline',
        '--filter-platform', 'x86_64-unknown-linux-gnu', '--format-version', '1']))
    with dest.open('w') as out:
        print('AnsCalc and Slint: GPL-3.0-only. See LICENSE.\n'
              'Rust dependencies (includes build tools); individual license terms follow.\n', file=out)
        count = 0
        for pkg in metadata['packages']:
            key = pkg['name'], 'v'+pkg['version']
            if not pkg['source'] or key not in active:
                continue
            active.remove(key)
            count += 1
            print(pkg['name'], pkg['version'], pkg['license'], pkg['repository'], file=out)
            folder = Path(pkg['manifest_path']).parent
            prefix = pkg['name']+'-'+pkg['version']+'_'
            docs = [p for p in folder.rglob('*') if p.is_file() and (
                p.name.upper().startswith(('LICENSE','LICENCE','COPYING','NOTICE','COPYRIGHT'))
                or p.parent.name.upper() in ('LICENSES','LICENCES'))]
            docs.extend(supplemental.glob(prefix+'LICENSE*'))
            if not docs or not pkg['license']:
                raise SystemExit('Missing license for ' + prefix)
            for doc in sorted(docs):
                if doc.is_symlink() or not doc.stat().st_size:
                    raise SystemExit('Invalid license: '+doc.name)
                print(doc.name, doc.read_text(errors='replace'), sep='\n', file=out)
        active.difference_update((p['name'],'v'+p['version']) for p in metadata['packages'] if not p['source'])
        if active or not count:
            raise SystemExit(f'Unmatched packages: {active}')
        print('Rust dependency notices:', count)


with tempfile.TemporaryDirectory(dir='target') as tmp:
    root = Path(tmp) / 'AnsCalc.AppDir'
    usr = root / 'usr'
    licenses = usr / 'share/licenses/anscalc'
    put('target/release/anscalc', usr / 'bin/anscalc', 0o755)
    put('packaging/AppRun', root / 'AppRun', 0o755)
    put('packaging/fonts.conf', usr / 'etc/fonts.conf')
    put('packaging/anscalc.desktop', root / 'anscalc.desktop')
    sp.run(['desktop-file-validate', root / 'anscalc.desktop'], check=True)
    put('anscalc.png', root / 'anscalc.png')
    (root / '.DirIcon').symlink_to('anscalc.png')
    for font in ['DejaVuSans', 'DejaVuSansMono']:
        put(f'/usr/share/fonts/TTF/{font}.ttf', usr / f'share/fonts/{font}.ttf')
    for lib in ('fontconfig.so.1 freetype.so.6 expat.so.1 z.so.1 bz2.so.1.0 png16.so.16 '
                'brotlidec.so.1 brotlicommon.so.1 xkbcommon.so.0').split():
        put('/usr/lib/lib' + lib, usr / 'lib' / ('lib' + lib))
    packages = ['ttf-dejavu','fontconfig','freetype2','expat','libpng','brotli','bzip2','libxkbcommon','zlib-ng-compat']
    for name in packages:
        shutil.copytree(Path('/usr/share/licenses') / name, licenses / name)
    (licenses/'Arch-packages.txt').write_bytes(sp.check_output(['pacman','-Q',*packages]))
    put('/usr/include/zlib.h', licenses / 'zlib.h')
    put('LICENSE', licenses / 'LICENSE')
    notices(licenses / 'ThirdParty.txt')
    shutil.copytree(licenses, dist/'licenses')
    scan(root)
    sp.run(['target/m3-tool','--appimage-extract-and-run','--runtime-file','target/runtime-v4',
            root, Path(tmp)/image.name], env=dict(os.environ, ARCH='x86_64'), check=True)
    put(Path(tmp)/image.name, image, 0o755)
    put('target/release/anscalc', native, 0o755)
    put('anscalc.png', dist / 'anscalc.png')
    put('packaging/anscalc.desktop', dist / 'anscalc.desktop')
    put('packaging/install.py', dist / 'install.py', 0o755)
    scan(dist)
    sp.run([image.resolve(), '--appimage-extract'], cwd=tmp, stdout=sp.DEVNULL, check=True)
    extracted = Path(tmp) / 'squashfs-root'
    scan(extracted)
    for rel, original in [('usr/bin/anscalc', native), ('usr/share/licenses/anscalc/LICENSE', Path('LICENSE'))]:
        if (extracted / rel).read_bytes() != original.read_bytes():
            raise SystemExit('AppImage mismatch: ' + rel)
    with (dist / 'SHA256SUMS').open('w') as out:
        for path in sorted(dist.rglob('*')):
            if path.is_file() and path.name != 'SHA256SUMS':
                print(hashlib.sha256(path.read_bytes()).hexdigest(), path.relative_to(dist), sep='  ', file=out)
