# Step 18. Audits

[Guide](../steps/18.md) · Audits: [bridge](../../m1/bridge-audit.md),
[verifier](../../m1/verifier-audit.md), [filesystem](../filesystem-audit.md),
[build driver and host assumptions](../driver-audit.md)

## What changed

- The bridge audit is at ABI 28 and covers three targets: what each routine
  checks, the three C conventions, the thread of the `stack` control, and the
  start on POSIX.
- The verifier audit says what the generator rests on, place by place, and what
  arm64 changes. The two rows that the M1 record called behind the code were
  already right, so its remark is gone.
- The filesystem audit is new, with 48 rows. `every_unsafe_site_has_an_audit_row`
  compares site and function, `every_audit_row_names_tests_that_exist` the tests.
- The driver audit is new. It holds the one table of host assumptions.

No observable contract changed but one message, below. No inventory cell and no
expectation moved.

## Findings

| Finding | State |
| --- | --- |
| `link_object` dropped the error of a failed removal after a failed link | repaired: the one diagnostic says that the output remains and why. `an_output_that_cannot_be_removed_is_named_in_the_one_error` failed before |
| The misuse fuzz of the bridge left out `nexus_select`, `nexus_sealed`, `nexus_world` and `nexus_reduce`, whose rows had only the null handle test | repaired: it drives all thirty and fails when it misses one |
| No bound was stated for the native frame of a step, and no target has stack probes | a test holds it to 256 bytes; the largest are 96 on Windows, 32 on Linux and 16 on macOS |
| `readdir` made a reference to a whole `dirent`, longer than the record | repaired: raw reads. No test failed before |
| `closedir` lost the eight bytes of a box at each scan of a directory on POSIX | repaired. No test failed before |
| No test drove `Dir::drop`, the variadic mode of `openat`, or a listing over one buffer | three tests added. The first two run on Linux and macOS only |
| Clippy of the bridge without `harness` failed on an unused import | repaired |
| `/dev/urandom` can take the number of a closed stream on Linux when `getrandom` is refused | [open, trusted](../driver-audit.md#the-random-source) |
| `link_command` gives `link.exe` a relative path as it is, so `@work` reads as a file of options | [open](../driver-audit.md#findings), for the step of M3 that adds the command |
| The words of a missing SDK, and an edited signed file that ran | [recorded](../driver-audit.md#assumptions) |

## The checks fail when they should

One function with an `unsafe` block was appended to a source, the check run, and
the file restored:

| Source | Check | Result |
| --- | --- | --- |
| `vibra-nexus-bridge/src/generated.rs` | `every_bridge_unsafe_site_has_an_audit_row` | failed, then passed once restored |
| `vibra-fs-scope/src/windows.rs` | `every_unsafe_site_has_an_audit_row` | failed, then passed once restored |
| `vibra-fs-scope/src/sys.rs` | `every_unsafe_site_has_an_audit_row` | failed, then passed once restored |

## Commands

On Windows x64, Rust 1.96.1, base `df33ce209`. All exited 0.

```powershell
cargo fmt --all --check
cargo clippy --locked --offline -p vibra-build -p vibra-codegen -p vibra-host -p vibra-fs-scope -p vibra-nexus-bridge -p vibra-conformance --all-targets --all-features -- -D warnings
cargo clippy --locked --offline -p vibra-nexus-bridge --all-targets --no-default-features -- -D warnings
cargo clippy --locked --offline -p vibra-fs-scope -p vibra-nexus-bridge -p vibra-codegen -p vibra-build --all-targets --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
cargo clippy --locked --offline -p vibra-fs-scope -p vibra-nexus-bridge -p vibra-codegen -p vibra-build --all-targets --target aarch64-apple-darwin --target-dir target/mac-lint -- -D warnings
cargo test --locked --offline -p vibra-fs-scope
cargo test --locked --offline -p vibra-build --test it refusal
cargo test --locked --offline -p vibra-nexus-bridge --features harness --test it misuse
cargo test --locked --offline -p vibra-nexus-bridge --no-default-features --test it misuse
cargo test --locked --offline -p vibra-nexus-bridge --test it hygiene
cargo test --locked --offline -p vibra-codegen --test it guard_page
cargo test --locked --offline -p vibra-conformance --test it architecture
cargo test --locked --offline -p vibra-conformance --test it ambient
```

`vibra-fs-scope`: 100 passed, 1 ignored, which `no_handle_kept` runs in a child.
The rows of POSIX print `NOT RUN` on Windows. The others: 9, 16, 16, 15, 1, 31 and
10 passed, none failed.

Not run here: the whole suites, the corpus, and anything on Linux or macOS. The
code for those two was type-checked only. All of it passed on the three platforms in
[run 51802305818](https://github.com/nahharris/vibra/actions/runs/51802305818), at
`fe16ab5c3`, whose code is the code that landed: 1929 cases and 527 native rows on
each, and the new POSIX tests on Linux and on macOS.
