#!/bin/sh
set -eu
# Run in the project root after building the locked release.
tool=target/m3-tool
if [ ! -f "$tool" ]; then
    curl -fsSL https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage -o "$tool"
fi
printf '%s  %s\n' e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03 "$tool" | sha256sum -c -
chmod +x "$tool"
python3 packaging/runtime.py
printf '%s  %s\n' ee84d2a54b85f1ac5de5988e0b602e6fc3e813c42f5112606e3c65a5ed3dccac target/runtime-v4 | sha256sum -c -
exec python3 packaging/release.py
