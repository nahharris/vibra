"""Validate the paired runs and print medians. Uses only Python's standard library."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

if not __debug__:
    raise RuntimeError('Run without -O')
for path in sorted(Path(__file__).parent.glob('*.csv')):
    with path.open(encoding='utf8', newline='') as f:
        rows = list(csv.DictReader(f))
    assert rows, path
    if 'rss' in rows[0]:
        assert [int(r['edit']) for r in rows] == list(range(1001)), path
        for key in ('rss', 'privateBytes', 'peakRss'):
            samples = [int(r[key]) / 2**20 for r in rows]
            print(path.name, key, 'MiB (first 100 / last 100 / max)',
                  *(round(n, 2) for n in (median(samples[1:101]), median(samples[-100:]), max(samples))))
        continue
    data = defaultdict(lambda: defaultdict(dict))
    old, new = ('control','reader') if path.name.startswith('01-') else ('parent','current')
    for row in rows:
        arm = row['arm']
        block = int(row['block'])
        pair = data[row['case'], row.get('mode','')][block]
        assert arm in (old,new) and arm not in pair and int(row['ns']) > 0, (path,row)
        pair[arm] = row
        if 'exit' in row:
            expected = 0 if row.get('request') in (None,'run') or path.name == '02-session.csv' else block % 2
            assert int(row['exit']) == expected, row
        if 'reused' in row:
            assert int(row['reused']) == (path.name == '02-session.csv' and arm == new and block != 0), row
    for label, blocks in sorted(data.items()):
        assert len(blocks) > 1 and sorted(blocks) == list(range(len(blocks))), path
        for pair in blocks.values():
            assert set(pair) == {old,new}, pair
            assert pair[old].get('revision') == pair[new].get('revision'), pair
        pairs = [(int(pair[old]['ns']) / 1e6, int(pair[new]['ns']) / 1e6)
                 for i,pair in blocks.items() if i]
        a,b = zip(*pairs)
        print(path.name, *label, f'{median(a):.2f} -> {median(b):.2f} ms',
              f'{median(x/y for x,y in pairs):.3f}x',
              f'{median(100*(x-y)/x for x,y in pairs):.1f}% paired saving',
              f'{sum(x>y for x,y in pairs)}/{len(pairs)} wins')
