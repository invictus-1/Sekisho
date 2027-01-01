"""All tests that touch devices, one after the other in the throwaway Windows (Windows Sandbox). Never on a real PC: the scripts refuse that.

  python tests/box.py <tools> [gate window camera pictures problems setup update]

<tools> is a folder with what setup.ps1, tests/camera/build.ps1 and `cargo build --release --features made-up` in `window` made:
Sekisho-Setup.exe, sekisho-gate.exe, sekisho.exe, sekisho-made-up.exe, probe.exe, fakecam.dll, silence.exe (cargo build --release --example silence).
For `update` also an older setup and its made-up build, with the number in the name. It needs the suite's own Security/fast/box.py."""
import pathlib, re, subprocess, sys
here = pathlib.Path(__file__).resolve().parent; tools = pathlib.Path(sys.argv[1]).resolve(); bad = 0
camera = ['probe.exe', 'fakecam.dll']; needs = dict(gate=['sekisho-gate.exe', *camera, 'silence.exe'], window=['sekisho-gate.exe', 'sekisho.exe', *camera], camera=['sekisho-gate.exe', 'sekisho-made-up.exe', *camera], pictures=['sekisho-made-up.exe'], problems=['sekisho-made-up.exe'],
    setup=['Sekisho-Setup.exe', 'Sekisho-Setup-0.1.0.exe', *camera], update=['Sekisho-Setup.exe', 'Sekisho-Setup-0.1.0.exe', 'sekisho-made-up.exe', 'sekisho-made-up-0.1.0.exe', *camera])
for name in sys.argv[2:] or needs:
    t = subprocess.run([sys.executable, here.parents[1]/'Security/fast/box.py', here/f'{name}.ps1', *(tools/f for f in needs[name])], capture_output=True, text=True, encoding='utf-8', errors='replace', timeout=900).stdout
    (tools/f'{name}.txt').write_text(t, 'utf-8'); ok = bool(re.search(r'^0 bad', t, re.M)); bad += not ok; print(f'{"ok  " if ok else "BAD "} {name}: {len(re.findall("^ok ", t, re.M))} checks', *re.findall('^BAD .*', t, re.M), sep='\n     ', flush=True)
sys.exit(bad > 0)
