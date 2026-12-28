"""Compare a live compiler with clean one-shot session requests after each edit."""
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

parent, current, fixtures, output = (Path(arg).resolve() for arg in sys.argv[1:])
with tempfile.TemporaryDirectory() as directory, output.open('x', encoding='utf8') as out:
    root = Path(directory)
    shutil.copytree(fixtures / "tree511" / "src", root / "src")
    marker = root / 'project.vibon'
    shutil.copyfile(fixtures / 'tree511' / marker.name, marker)
    manifest = marker.read_bytes()
    source = root / 'src/app/main.vib'
    text = source.read_bytes()
    leaf = b'x 511u64'
    with subprocess.Popen([current, '--session', '@app'], cwd=root,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as live:
        for label, data in [
            ('initial', text),
            ('same-width leaf', text.replace(leaf, b'x 510u64')),
            ('shifted leaf', text.replace(leaf, b'x 51u64')),
            ('earlier spans', b'\n' + text),
            ('invalid type', text.replace(leaf, b'x false')),
            ('restore after type failure', text),
            ('unknown name', text.replace(b'f1(0u64)', b'fX(0u64)')),
            ('rename declaration and calls', text.replace(b'f511', b'g511')),
            ('invalid syntax', text[:-12]),
            ('restore after syntax failure', text),
            ('invalid manifest', text),
            ('restore manifest', text),
            ('unchanged', text),
        ]:
            if label not in ('initial','invalid manifest','restore manifest','unchanged'):
                assert data != source.read_bytes(), label
            source.write_bytes(data)
            marker.write_bytes(b'{' if label == 'invalid manifest' else manifest)
            clean = subprocess.run([parent,'--session','@app'], cwd=root, input=b'interpret\n',
                                   capture_output=True, timeout=60, check=True)
            expected = json.loads(clean.stdout)
            live.stdin.write(b'interpret\n')
            live.stdin.flush()
            result = json.loads(live.stdout.readline())
            hit = result.pop('reused', False)
            assert not expected.pop('reused',False) and hit == (label == 'unchanged'), label
            assert expected == result, (label, expected, result)
            reject = label in ('invalid type','unknown name','invalid syntax','invalid manifest')
            assert result['ok'] != reject, (label, result)
            if not reject:
                assert result['exit'] == int(label in ('same-width leaf','shifted leaf')), label
            print(json.dumps(dict(case=label,hit=hit,reply=result)),file=out,flush=True)
        live.stdin.close()
        assert live.wait(timeout=20) == 0
        assert not (root / '.vibra-build').exists()
