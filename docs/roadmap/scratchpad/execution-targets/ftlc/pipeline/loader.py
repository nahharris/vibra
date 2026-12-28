"""Paired process costs with and without a real import, stable and fresh paths."""
import csv
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from time import perf_counter_ns

worker,out=[Path(a).resolve() for a in sys.argv[1:]]
rng=random.Random(542)
dll="vibra_nexus_bridge.dll"
with tempfile.TemporaryDirectory() as tmp,out.open('x',newline='') as output:
    root=Path(tmp)
    for arm in ["plain","bridge"]:
        cmd=["rustc","--edition=2024","-O",Path(__file__).with_name("load_control.rs"),"-o",root/(arm+".exe")]
        if arm=="bridge":
            cmd+=["--cfg","bridge","-L","native="+str(worker)]
        subprocess.run(cmd,check=True)
    shutil.copyfile(worker/dll,root/dll)
    rows=csv.writer(output,lineterminator="\n")
    rows.writerow(["case","block","arm","spawn","wait","total"])
    for kind in ["fixed","fresh"]:
        for i in range(61):
            if i%2 or i==0:
                order=["plain","bridge"]
                rng.shuffle(order)
            else:
                order.reverse()
            for arm in order:
                exe=root/(arm+".exe")
                with tempfile.TemporaryDirectory(dir=root) as scratch:
                    if kind=="fresh":
                        exe=Path(shutil.copyfile(exe,Path(scratch)/"program.exe"))
                        copy=Path(shutil.copyfile(root/dll,Path(scratch)/dll))
                        assert copy.read_bytes()==(root/dll).read_bytes()
                        assert exe.read_bytes()==(root/(arm+".exe")).read_bytes()
                    t=perf_counter_ns()
                    p=subprocess.Popen([exe],stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL)
                    spawned=perf_counter_ns()
                    status=p.wait(timeout=20)
                    end=perf_counter_ns()
                    assert status==0
                    rows.writerow([kind,i,arm,spawned-t,end-spawned,end-t])
