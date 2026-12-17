"""Release gate. Report counts, never matching bytes."""
import os
from pathlib import Path
import re
import sys

HOME = Path.home()
CARGO = Path(os.getenv('CARGO_HOME', HOME / '.cargo')).resolve()
PATTERN = re.compile(rb'/(?:home|Users)/[\w.-]+|gh[pousr]_[\w]{30,}|github_pat_\w{40,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|(?:AKIA|ASIA)[A-Z0-9]{16}\b|xox[baprs]-[\w-]{20,}|https?://[^/\s:]+:[^/\s@]+@', re.I)


def inspect_bytes(data, extra=()):
    markers = {str(HOME), str(CARGO), str(Path.cwd()), *map(str, extra)}
    markers.update(os.getenv('ANSCALC_PRIVATE_MARKERS', '').splitlines())
    if len(HOME.name) >= 5 and HOME.name not in ('runner', 'build', 'builder'):
        markers.add(HOME.name)
    return sum(data.count(os.fsencode(s)) for s in markers if len(s) > 1), len(PATTERN.findall(data))


def scan(path, extra=()):
    if path.is_symlink():
        if path.name != '.DirIcon' or os.readlink(path) != 'anscalc.png':
            raise SystemExit('Unexpected release symlink')
    elif path.is_dir():
        for child in path.iterdir():
            scan(child, extra)
    elif path.is_file():
        markers, patterns = inspect_bytes(os.fsencode(path.name) + b'\0' + path.read_bytes(), extra)
        if markers or patterns:
            raise SystemExit(f'Privacy gate: {path.name}: {markers} marker hits, {patterns} pattern hits')
    else:
        raise SystemExit('Missing or unsupported release input')


if __name__ == '__main__':
    if not all(inspect_bytes(f)[1] for f in (b'\0/home/' + b'synthetic-user/src\0', b'ghp_' + b'0'*36, b'-----BEGIN '+b'PRIVATE KEY-----')):
        raise SystemExit('Fixture not detected')
    for arg in sys.argv[1:]:
        scan(Path(arg))
