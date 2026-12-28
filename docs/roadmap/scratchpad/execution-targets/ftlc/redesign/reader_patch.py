from pathlib import Path
root=Path.cwd()
assert (root/"tree.tar").is_file() and not (root/".git").exists()
p=root/"crates/vibra-host/src/launch_data.rs"
s=p.read_text(encoding="utf8")
marker="    preflight(bytes, &ORIGINS)?;"
assert s.count(marker)==1 and "common_origins" not in s
s=s.replace(marker,marker+"\n    if let Some(rows) = common_origins(bytes) { return Ok(rows); }")
p.write_bytes((s+"\n"+Path(__file__).with_name("common_origins.rs").read_text(encoding="utf8")).encode())
