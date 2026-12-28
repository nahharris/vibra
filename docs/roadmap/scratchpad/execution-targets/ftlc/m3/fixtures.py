"""Generate isolated scaling and error cases after setup.py. Never touch the user's workspace."""
from pathlib import Path
import shutil

assert not Path(".git").exists() and Path("tree.tar").exists()
base = Path("examples/m2-baseline")
main = Path("src/app/main.vib")
body = (base / "start" / main).read_text()
header, entry = body.split("proc main")
entry = "proc main" + entry


def fixture(name, code, files=None):
    out = base / name
    out.mkdir(exist_ok=False)
    shutil.copyfile(base / "start/project.vibon", out / "project.vibon")
    (out / main).parent.mkdir(parents=True)
    (out / main).write_bytes(code.encode())
    for mod, source in (files or {}).items():
        (out / main.parent / (mod + ".vib")).write_bytes(source.encode())


iface = "interface Walk fn step takes {x: Self} returns r: U8 do return 0u8 endfn endinterface\n"
for n in [64, 256, 512, 1024]:
    types = "".join(f"type Box{i} of U8 impl Walk endimpl endtype\n" for i in range(n))
    fixture(f"impl{n}", header + iface + types + entry)
for n in [64, 256, 512]:
    lines = ["let a0: U64 be 0u64 endlet\n"]
    lines += [f"let a{i}: U64 be a{i-1} endlet\n" for i in range(1, n)]
    fixture(f"forward{n}", header + "".join(lines) + entry)
    fixture(f"reverse{n}", header + "".join(reversed(lines)) + entry)
for n in [16, 128]:
    files = {"shared": "fn seed returns r: U8 visibility @public do return 1u8 endfn\n"}
    for i in range(n):
        files[f"leaf{i}"] = "use @app.shared.seed enduse\nfn call returns r: U8 visibility @public do return seed() endfn\n"
    fixture(f"fan{n}", header + entry, files)
fixture("duplicate", header + iface + "type Box of U8 impl Walk endimpl impl Walk endimpl impl Walk endimpl endtype\n" + entry)
fixture("missing", "use @app.missing.item enduse\n" + body)
fixture("syntax", body.replace("endproc", "endfn"))
fixture("type", body.replace("0u8", "0u64"))
fixture("exit7", body.replace("0u8", "7u8"))
fixture("signature", body.replace("returns code: ExitCode", "returns code: U8").replace("ExitCode(0u8)", "0u8"))
fixture("cycle", header + "let a: U64 be b endlet\nlet b: U64 be a endlet\n" + entry)
fixture("conversion", header + """type Celsius of I32
  impl From(I8)
    fn convert takes {value: I8} returns converted: Self do return Celsius(From.convert(value)) endfn
  endimpl
  impl TryFrom(I8)
    type Error of I32 endtype
    fn convert takes {value: I8} returns converted: Result(Self I32) do
      return Result.ok(value: Celsius(From.convert(value)))
    endfn
  endimpl
endtype
""" + entry)
