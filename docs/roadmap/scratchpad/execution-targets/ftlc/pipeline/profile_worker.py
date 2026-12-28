"""Capture stage durations from a disposable trace_worker.py build."""
import csv
import json
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

exe, fixtures, output = [Path(p).resolve() for p in sys.argv[1:]]
extra = "embedded vibra-program.obj vibra_nexus_bridge.dll.lib entry.obj vibra_nexus_bridge.dll".split()
keys = ("begin captured prepared lower verify metadata origins emit functions "
        "descriptor serialize object package digest directories inputs pe write "
        "reread ready spawn spawned entered admitted finished cleanup done").split()
with output.open("x",newline="",encoding="utf8") as out:
    writer=csv.writer(out,lineterminator="\n")

    for case in ("start","tree511"):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            shutil.copytree(fixtures/case/"src",root/"src")
            shutil.copyfile(fixtures/case/"project.vibon",root/"project.vibon")
            source=root/"src/app/main.vib"
            original=source.read_bytes()
            edit=original.replace(b"0u8",b"1u8") if case=="start" else original.replace(b"x 511u64",b"x 510u64")
            samples=[]
            with (root/"phases").open("wb") as log, subprocess.Popen(
                [exe,"--session","@app"],cwd=root,stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,stderr=log) as child:
                for i in range(32):
                    source.write_bytes(edit if i%2 else original)
                    child.stdin.write(b"worker\n")
                    child.stdin.flush()
                    response=json.loads(child.stdout.readline())
                    assert response["ok"] and response["exit"]==i%2 and not response["reused"],response
                child.stdin.close()
                assert child.wait(timeout=20)==0
            stamps={}
            for line in (root/"phases").read_text().splitlines():
                tag,stage,ns=line.split()
                assert tag=="phase" and stage not in stamps,line
                stamps[stage]=int(ns)
                if stage=="done":
                    if "embedded" in stamps and "embedded" not in keys:
                        keys[keys.index("ready"):keys.index("ready")] = extra
                    if "package" not in stamps and "package" in keys:
                        del keys[keys.index("package"):keys.index("pe")]
                    assert stamps.keys()==set(keys),stamps.keys()
                    values=[stamps[b]-stamps[a] for a,b in zip(keys,keys[1:])]
                    values.append(stamps["done"]-stamps["begin"])
                    if case=="start" and not samples:
                        writer.writerow(["case","block",*keys[:-1],"total"])
                    writer.writerow([case,len(samples),*values])
                    samples.append(values)
                    stamps.clear()
            assert len(samples)==32
            print(case," ".join(f"{k}={statistics.median(col)/1e6:.2f}" for k,col in
                    zip(keys[:-1]+["total"],zip(*samples[1:]))))
