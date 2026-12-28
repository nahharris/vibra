from audit import load, same, report

rows = load("feedback",96)
same(rows,"revision")
same(rows,"rc diagnostics codes",lambda r: (r["case"],r["arm"]))
same([r for r in rows if r["case"]!="limit"],"diagnostics codes")
for r in rows:
    if r["arm"] == "lab-feedback":
        assert r["rc"] == 80
    if r["case"] == "limit":
        assert r["codes"] == (["@tool.limitExceeded"] if r["arm"] == "check" else [])
    if r["case"] in ("open256", "unknown"):
        assert r["codes"] == ["@contract.unproved"] * (256 if r["case"] == "open256" else 1)
    if r["case"] == "refuted":
        assert r["codes"] == ["@contract.refuted"]
report(rows,"check",5,("wall_ns","contracts"))
control, = load("control",1)
assert control["rc"] and control["codes"] == ["@tool.limitExceeded"] and "image" not in control
