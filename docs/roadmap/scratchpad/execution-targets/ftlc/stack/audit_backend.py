from audit import load, report, same, median

rows = load("variants", 133)
same(rows, "image image_size exit io object_bytes", lambda r: (r["case"], r["arm"]))
same([r for r in rows if r["arm"] in ("base", "parallel", "noverify")], "image object_bytes")
same([r for r in rows if r["arm"] in ("single", "fast")], "image object_bytes")
same(rows, "functions exit io")
for r in rows:
    assert r["workers"] == (4 if r["arm"] in ("fast", "parallel") and r["functions"] >= 32 else 0)
    assert r["exit"] == (7 if r["case"] == "exit7" else 0)
    assert 0 < r["backend_ns"] <= r["stages"]["emit"] <= r["wall_ns"]
report(rows, "base", 5, ("wall_ns","emit","backend_ns","run_ns","peak_ws","image_size"))
for case in ["start", "spin", "tree511"]:
    for arm in ["base","parallel","single","fast","speed","size","noverify"]:
        g = [r for r in rows if r["case"] == case and r["arm"] == arm and r["block"]]
        print(case, arm, "functions",g[0]["functions"], "object",g[0]["object_bytes"],
              "emit percent", round(median(100*r["stages"]["emit"]/r["wall_ns"] for r in g),2))
runtime = load("execution", 30)
same(runtime, "image exit", lambda r: r["arm"])
same([r for r in runtime if r["arm"] in ("base","parallel")], "image")
same([r for r in runtime if r["arm"] in ("speed","size")], "image")
assert all(r["exit"] == 0 for r in runtime)
report(runtime, "base", 5)
