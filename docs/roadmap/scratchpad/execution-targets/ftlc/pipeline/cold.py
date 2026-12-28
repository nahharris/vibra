"""Fresh process through first complete response and clean shutdown."""
import csv
import json
import random
import subprocess
import sys
import time
from pathlib import Path

parent, current, fixtures, output = (Path(arg).resolve() for arg in sys.argv[1:])
rng = random.Random(534)
with output.open('x', newline='', encoding='utf8') as f:
    rows = csv.writer(f, lineterminator='\n')
    rows.writerow(['case','block','arm','request','ns','revision'])
    for case in ('start', 'tree511'):
        for block in range(22):
            order = [('parent',parent), ('current',current)]
            rng.shuffle(order)
            revisions = set()
            for arm, exe in order:
                start = time.perf_counter_ns()
                p = subprocess.run([exe,'--session','@app'],cwd=fixtures/case,
                    input=b'prepare\n',capture_output=True,timeout=60,check=True)
                elapsed = time.perf_counter_ns()-start
                r = json.loads(p.stdout)
                assert r['ok'] and r['exit'] is None and not r['reused'] and not p.stderr, p
                revisions.add(r['revision'])
                rows.writerow([case,block,arm,'prepare',elapsed,r['revision']])
            assert len(revisions)==1
            f.flush()
