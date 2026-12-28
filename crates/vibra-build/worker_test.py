"""Installed worker integration test. Use a disposable copy of a trusted install."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

exe, fixture = (Path(arg).resolve() for arg in sys.argv[1:])
triple = 'x86_64-pc-windows-msvc'
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    binary = root / 'vibra-dev.exe'
    shutil.copyfile(exe, binary)
    source = exe.parent / 'vibra-toolchain' / triple
    install = root / 'vibra-toolchain' / triple
    worker = install / 'worker'
    shutil.copytree(source / 'worker', worker)
    shutil.copyfile(source / 'archive.vibon', install / 'archive.vibon')
    project = root / 'project'
    shutil.copytree(fixture, project)
    main = project / 'src/app/main.vib'
    original = main.read_bytes()
    stage = root / 'stage'
    stage.mkdir()
    env = dict(os.environ, TMP=str(stage), TEMP=str(stage))
    # No vswhere, linker search path or toolchain in this private tree.
    env['ProgramFiles(x86)'] = str(root / 'absent')
    env['PATH'] = str(root / 'absent')
    with subprocess.Popen([binary, '--session', '@app'], cwd=project, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        def ask():
            process.stdin.write(b'worker\n')
            process.stdin.flush()
            reply = json.loads(process.stdout.readline())
            assert not list(stage.glob('vibra-*')), list(stage.iterdir())
            assert not (project / '.vibra-build').exists()
            return reply

        first = ask()
        assert first['exit'] == 7 and not first['reused'], first
        again = ask()
        assert again['exit'] == 7 and again['reused'], again
        # A warm compiler still owes the exit status of this child. Exercise
        # both directions of a same-width edit, including a return to zero.
        for code in (0, 1, 0, 7):
            main.write_bytes(original.replace(b'7u8', f'{code}u8'.encode()))
            edited = ask()
            assert edited['exit'] == code and not edited['reused'], edited
        for path in sorted(worker.iterdir()) + [install / 'archive.vibon']:
            data = path.read_bytes()
            path.write_bytes(data + b'!')
            refused = ask()
            assert not refused['ok'] and 'pin' in refused['error'], refused
            path.write_bytes(data)
        # Bind malformed inputs to their own fixture pins, distinguishing
        # image refusal from the digest failures above. Only the disposable
        # copy is edited. Every failed request must leave the stage empty.
        entry = worker / 'entry.obj'
        pin = worker / 'runtime.vibon'
        shim, record = entry.read_bytes(), pin.read_bytes()
        def digest(data):
            return hashlib.sha256(data).hexdigest().encode('ascii')
        for invalid in (shim[:16], shim.replace(b'.text', b'.oops'),
                        shim.replace(b'vibra_dev_launch', b'vibra_bad_launch')):
            assert invalid != shim
            entry.write_bytes(invalid)
            pin.write_bytes(record.replace(digest(shim), digest(invalid)))
            refused = ask()
            assert not refused['ok'] and 'image inputs' in refused['error'], refused
        entry.write_bytes(shim)
        pin.write_bytes(record)
        assert ask()['exit'] == 7
        main.write_bytes(original.replace(b'7u8', b'false'))
        assert not ask()['ok']
        main.write_bytes(original.replace(b'7u8', b'0u8'))
        restored = ask()
        assert restored['exit'] == 0 and not restored['reused'], restored
        # Also exercise concurrent staging, including failure after the
        # private input files have been created and a successful retry.
        extra = ''.join(f'\nfn helper{i} returns value: U64 do return 0u64 endfn\n'
                        for i in range(512))
        main.write_bytes(original + extra.encode())
        assert ask()['exit'] == 7
        entry.write_bytes(shim[:16])
        pin.write_bytes(record.replace(digest(shim), digest(shim[:16])))
        refused = ask()
        assert not refused['ok'] and 'image inputs' in refused['error'], refused
        entry.write_bytes(shim)
        pin.write_bytes(record)
        assert ask()['exit'] == 7
        process.stdin.close()
        assert process.wait(timeout=30) == 0
    granted = fixture.parents[1] / 'V2-TOOL-claim-binding-changes' / 'tree'
    probe = subprocess.run([binary, '--session', '@app'], cwd=granted, env=env,
                           input=b'prepare\ninterpret\nnative\nworker\n',
                           capture_output=True, check=True, timeout=30)
    replies = [json.loads(line) for line in probe.stdout.splitlines()]
    assert len(replies) == 4 and replies[0]['ok'], replies
    assert all(not r['ok'] and 'grant-free' in r['error'] for r in replies[1:]), replies
    for bad in (b'!' * 64 + b'\n', b'\xff\n'):
        failed = subprocess.run([binary,'--session','@app'], cwd=project, env=env,
                                input=bad, capture_output=True, timeout=30)
        assert failed.returncode == 1 and failed.stderr and not failed.stdout, failed
print('worker passed without linker discovery, repeated launch, three unsupported objects, five pin mismatches, bad edit, recovery, grant refusals, malformed requests and cleanup')
