"""Fuzzel --launch-prefix test: only run the installed calculator, then exit."""
from pathlib import Path
import os
import sys

app = str(Path.home() / 'Applications/AnsCalc.AppImage')
if sys.argv[1:] != [app]:
    sys.exit(f'Unexpected Exec: {sys.argv[1:]}')
print('Fuzzel resolved', app, flush=True)
os.execl('/usr/bin/timeout', 'timeout', '6', app, '--benchmark')
