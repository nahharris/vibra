# M2 step 06 · Directory authority (X3-20)

[Chapter 03](../../../../spec/03-effects.md#filesystem-policies) and its
[limits](../../../../spec/03-effects.md#limits) govern the six linked
system tests in `crates/vibra-build/tests/it/authority.rs`. Each uses
argument zero for the grant. The parent checks the fixture root and the
outside directory by exact entry names, kinds and sentinel bytes after
each process. Build products live separately.

| Test suffix | Required observation |
| --- | --- |
| write | The parent reads exactly `inside` from the new file. |
| parent, absolute | The path constructor returns `ScopeError.invalidPath`. A valid path would reach a write and fail the test. |
| link | Both replacing an existing file and creating a missing one return `FsError.denied`. |
| substitution | The child writes the first read's exact bytes. Before sending `next` on stdin, the parent renames and removes the subtree and puts a junction (Windows) or symlink (Unix) in its place. The second read returns `FsError.denied`. |
| shared_limit | A parent read and a read through `DirReadText.sub` succeed. The parent's next read returns `FsError.limitExceeded` at two invocations. |

The pause tests removal and fresh resolution. An unused descriptor that
allows deletion is invisible to these observations, particularly on POSIX.
The grant root may stay open. The link guard removes the link itself.

## Windows x86_64-pc-windows-msvc

Rust 1.96.1, dev archives, tested code 0958218752cc787a9d7152f1cc6247d03a989e0e
on step 07 a6390805fff77843aefb26b100209e06ac98cd72. System launcher,
no harness quota. Commands below exited zero on the restored source.

~~~powershell
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-build --all-features --test it -- authority::
cargo clippy --locked --offline -p vibra-build --all-features --test it -- -D warnings
cargo fmt --all --check
git diff --cached --check
~~~

The scratch mutation omitted the reparse attribute rejection in Windows
`open_checked`. After rebuilding both archives, the test command above with
filter `authority::smoke_host_directory_substitution` exited 101. The child
returned 5 instead of 0 at the second read. This identifies a wrong result,
without establishing what the child read. Restored and touched the source,
verified no adapter diff and rebuilt both archives. All six passed, zero
failed or ignored, 83 filtered out. No adapter change or new unsafe code.

Linux and macOS process results, full suites and corpus await CI. No change
to the 527 parity rows or 411 capability rows. No new language behavior.

## Results on the other platforms

The six tests passed on Linux in the
[run of the standing branch](https://github.com/nahharris/vibra/actions/runs/51786412174) and on macOS in the
[run of step 03](03-macos-process.md#measurement). The mutation of the link check was not repeated there.
