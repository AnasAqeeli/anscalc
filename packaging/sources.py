"""Collect verified upstream archives or unpack them for a fresh offline build."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tomllib
import urllib.request


def locked():
    for p in tomllib.loads(Path('Cargo.lock').read_text())['package']:
        if 'source' in p:
            yield f"{p['name']}-{p['version']}.crate", p['checksum']


def verify(path, expected):
    if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise SystemExit('Invalid source: ' + path.name)


def collect(source):
    dest = source/'third-party'
    crates = dest/'crates'
    crates.mkdir(parents=True)
    cargo = Path(os.environ.get('CARGO_HOME', Path.home()/'.cargo'))
    for name, digest in locked():
        cached = next((cargo/'registry/cache').glob('index.crates.io-*/'+name))
        shutil.copyfile(cached, crates/name)
        verify(crates/name, digest)
    runtime = dest/'runtime'
    runtime.mkdir()
    for line in (source/'packaging/notices/Origins.txt').read_text().splitlines():
        digest, name, url = line.split('  ')
        if not name.endswith(('.tar.gz','.tar.xz','.patch')):
            continue
        cached = Path('third-party/runtime')/name
        if not cached.exists():
            cached = Path('target/m8-runtime-src')/name
        if cached.is_file():
            shutil.copyfile(cached, runtime/name)
        else:
            (runtime/name).write_bytes(urllib.request.urlopen(url, timeout=60).read())
        verify(runtime/name, digest)


def rebuild():
    vendor = Path('target/offline-sources')
    vendor.mkdir(parents=True)
    for name, digest in locked():
        path = Path('third-party/crates')/name
        verify(path, digest)
        with tarfile.open(path) as t:
            if any(not (m.isfile() or m.isdir()) or not m.name.startswith(path.stem+'/') for m in t):
                raise SystemExit('Unexpected entry in '+name)
            t.extractall(vendor, filter='data')
        folder = vendor/path.stem
        files = {p.relative_to(folder).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()
                 for p in folder.rglob('*') if p.is_file()}
        (folder/'.cargo-checksum.json').write_text(json.dumps(dict(package=digest,files=files)))
    home = Path('target/offline-cargo').resolve()
    home.mkdir()
    (home/'config.toml').write_text('[source.crates-io]\nreplace-with="local"\n[source.local]\ndirectory='
                                    +json.dumps(str(vendor.resolve()))+'\n')
    env = dict(os.environ, CARGO_HOME=str(home), CARGO_NET_OFFLINE='true',
               CARGO_TARGET_DIR=str(Path('target').resolve()))
    subprocess.run(['cargo','build','--frozen','--release','--bin','anscalc'],env=env,check=True)


if __name__ == '__main__':
    rebuild()
