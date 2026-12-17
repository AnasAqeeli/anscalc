"""Exercise the shipped installer and both binaries without touching user data."""
import os
from pathlib import Path
import subprocess as sp
from tempfile import TemporaryDirectory

with TemporaryDirectory(dir='target', prefix='release test ') as tmp:
    home = Path(tmp).absolute()
    env = {k:v for k,v in os.environ.items() if k in (
        'DISPLAY','WAYLAND_DISPLAY','XDG_RUNTIME_DIR','DBUS_SESSION_BUS_ADDRESS','LANG')}
    env.update(HOME=str(home),XDG_DATA_HOME=str(home/'share'), PATH='/usr/bin:/bin',
               XAUTHORITY=os.getenv('XAUTHORITY', str(Path.home()/'.Xauthority')))
    installer = ['python3','dist/install.py']
    app = home/'Applications/AnsCalc.AppImage'
    desktop = home/'share/applications/anscalc.desktop'
    icon = home/'share/icons/hicolor/256x256/apps/anscalc.png'
    sp.run(installer,env=env,check=True)
    assert f'Exec="{app}"' in desktop.read_text() and icon.is_file()
    sp.run(installer,env=env,check=True)
    for exe in ['dist/anscalc',app]:
        for backend, scale in [('WAYLAND_DISPLAY','1'), ('WAYLAND_DISPLAY','1.25'),
                               ('DISPLAY','1.5'), ('DISPLAY','2')]:
            e = dict(env,SLINT_SCALE_FACTOR=scale)
            e.pop('DISPLAY' if backend=='WAYLAND_DISPLAY' else 'WAYLAND_DISPLAY')
            cmd = [exe]
            if exe==app and backend=='DISPLAY':
                cmd.append('--appimage-extract-and-run')
            cmd.append('--smoke-test')
            sequence = ['', 'default','opt-in'] if exe==app and scale=='1' else ['']
            for phase in sequence:
                if len(sequence)>1:
                    e['ANSCALC_SMOKE_DIR']=str(home/'restart')
                if phase:
                    e['ANSCALC_RESTART_CHECK']=phase
                output = sp.check_output(cmd,env=e,timeout=30,text=True)
                print(Path(exe).name,backend,scale,phase,output.splitlines()[0],output.splitlines()[-1])
    keep = desktop.with_name('unrelated.desktop')
    keep.touch()
    sp.run(installer+['--remove'],env=env,check=True)
    assert keep.exists() and not any(p.exists() for p in (app,desktop,icon))
    desktop.write_text('unmanaged')
    assert sp.run(installer,env=env,capture_output=True).returncode != 0
    assert desktop.read_text()=='unmanaged' and not app.exists()
    print('PASS install, reinstall, removal, unmanaged protection')
