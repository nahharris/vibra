"""Instrument a disposable step 12 source copy to compare every verdict.

Run this script from the stack checkout with a separate disposable copy
as argument. Run the vibra-exec tests there, then discard the copy.
"""
import subprocess
import sys
from pathlib import Path

path = Path("crates/vibra-exec/src/verify.rs")
ref = "d5df0215"
old = subprocess.check_output(["git", "show", f"{ref}:{path.as_posix()}"], text=True)
source = (Path(sys.argv[1])/path).resolve()
assert source != path.resolve()
text = source.read_text()
sig = "pub fn verify(program: &Program) -> Result<(), VerifyError> {"
assert text.count(sig) == 1 and "readers: first.then_some" in text
dense = old[old.index(sig):old.index("/// A [`Program`] that passed",old.index(sig))]
dense = dense.replace("pub fn verify(", "fn dense(").replace(
    "summaries: &summaries,", "summaries: &summaries, readers: None,")
wrapper = """
    let result = sparse(program);
    assert_eq!(result, dense(program), "sparse and dense verification disagree");
    result
}
"""
text = text.replace(sig, sig+wrapper+dense+sig.replace("pub fn verify(", "fn sparse("))
source.write_text(text, newline="\n")
