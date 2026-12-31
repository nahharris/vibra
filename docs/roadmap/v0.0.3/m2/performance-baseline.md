# Performance baseline

Except for object sizes, these are the numbers that the tool of
[step 17](evidence/17-baseline-tool.md) measured in the [sweep](exit.md#the-sweep) of
M2. No threshold is set and no speedup is claimed. That document says what each
program does and what each number counts.

The whole sets are [Linux](evidence/baseline-x86_64-unknown-linux-gnu.tsv),
[Windows](evidence/baseline-x86_64-pc-windows-msvc.tsv) and
[macOS](evidence/baseline-aarch64-apple-darwin.tsv). The Windows set replaces that
of step 17, whose times were taken beside other builds and were not for publication.

## Where

| | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Image | `ubuntu26` 20261214.36.1 | `win25-vs2026` 20261213.340.1 | `macos26` 20261215.0569.1 |
| System | Linux 7.0.0-1024-azure, glibc 2.43 | Windows NT 10.0.26100.0 | macOS 26.7.3, Darwin 25.6.0 |
| Processor | AMD EPYC 9V74, 4 processors | AMD EPYC 9V45, 4 processors | Apple M1 (Virtual), 3 processors |
| Memory | 16,366,604 kB | 17,174,360,064 bytes | 7,516,192,768 bytes |
| Linker | GNU ld 2.46, by `cc` 15.2.0 | MSVC 14.52.37025, SDK 10.0.26100.0 | ld-1267, by Apple clang 21.0.0, SDK 26.5 |
| Release harness archive, SHA-256 | `636fbe0d7bd5a6c1eb811337619266e9fe94027982de430a1bbaa9921e5500c5` | `34dc4671af3877fdacf6d1017163aba572d0e1537ce413a8a4510a4bfb1ce0ac` | `c698ff0168a0644207852467fd523510b0370227f8258ed1eef875540c5ff32a` |

Each with `rustc` 1.96.1 at `b4573888f`, whose frozen paths are those of the freeze
commit `e6c702e24`. The archive is in release. The tool is in dev, its own crates
unoptimized, as in step 17, so a build time is that of an unoptimized compiler.

## What the engine decides

Equal on the three targets, all 235 rows, those of each routine included.

| Program | Reductions | Allocations | Interpreter peak, bytes | Peak frames | Peak live, bytes | Bridge calls | Charged |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| start | 3 | 3 | 1,080 | 1 | 168 | 6 | 0 |
| effectful-walk | 54 | 24 | 2,553 | 2 | 1,120 | 286 | 43 |
| float-to-str | 31,017 | 3,003 | 6,376 | 4 | 800 | 97,039 | 17,452 |
| nested-value-5000 | 230,036 | 35,008 | 1,596,032 | 4 | 1,280,784 | 805,098 | 0 |
| array-fold | 16,015 | 1,005 | 50,008 | 3 | 49,640 | 64,061 | 527,510 |
| dict-insert | 409 | 5 | 15,600 | 3 | 29,184 | 51,355 | 51,822 |
| non-tail-depth | 1,100,016 | 3 | 68,961,072 | 100,003 | 18,400,424 | 2,800,037 | 0 |
| deep-tail-walk | 1,600,019 | 200,006 | 6,196 | 3 | 808 | 4,800,052 | 0 |
| m3-demo-tests | 1,600,620 | 200,107 | 11,431 | 7 | 4,176 | 4,802,782 | 600 |
| text-concat | 36,017 | 6,003 | 18,600 | 4 | 33,272 | 106,041 | 4,002,000 |
| tail-loop | 24,000,016 | 2,000,003 | 6,256 | 4 | 720 | 75,000,037 | 0 |

Reductions, allocations and the first peak are of the interpreter, the others of the
linked process. The calls are the sum over the routines.

## Object bytes

M4 changed the canonical VIBON embedded in the objects. We measured all three
targets with build_object at f554bf2f0 on Windows. All 22 Windows and Linux sizes
match the [hosted measurements](https://github.com/nahharris/vibra/actions/runs/52820703316).
The macOS sizes come from cross-compilation only. The timing samples remain from M2.

| Program | Windows | Linux | macOS |
| --- | ---: | ---: | ---: |
| start | 2,605 | 3,048 | 2,416 |
| effectful-walk | 89,243 | 94,752 | 85,128 |
| float-to-str | 22,174 | 22,816 | 20,256 |
| nested-value-5000 | 27,247 | 28,552 | 25,552 |
| array-fold | 295,356 | 327,632 | 301,400 |
| dict-insert | 158,836 | 157,280 | 143,016 |
| non-tail-depth | 10,831 | 11,040 | 9,640 |
| deep-tail-walk | 14,767 | 15,048 | 13,256 |
| m3-demo-tests | 264,214 | 284,800 | 257,088 |
| text-concat | 15,841 | 15,968 | 14,048 |
| tail-loop | 17,969 | 18,640 | 16,560 |

The object is COFF on Windows, ELF on Linux and Mach-O on macOS. The formats differ in
the size of a relocation and of a symbol, and the code in its calling convention
([bridge audit](../m1/bridge-audit.md)), that of macOS also in its instruction set. The
share of each was not measured. That the code does the same work is shown by the equal
calls, frames and units.

## Times

Milliseconds, each the median of eleven samples. `build` starts with the checked
program and includes the link. `run` starts a process, and for `start` it is a program
that returns at once.

| Program | Linux build | Linux run | Windows build | Windows run | macOS build | macOS run |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| start | 290.5 | 1.8 | 100.3 | 9.7 | 74.1 | 13.0 |
| effectful-walk | 310.5 | 20.5 | 120.7 | 22.0 | 99.4 | 34.9 |
| float-to-str | 295.5 | 8.0 | 107.8 | 18.4 | 86.1 | 10.8 |
| nested-value-5000 | 295.5 | 16.1 | 107.5 | 34.8 | 78.3 | 24.6 |
| array-fold | 396.0 | 52.4 | 179.5 | 54.8 | 170.8 | 63.3 |
| dict-insert | 325.4 | 32.2 | 123.4 | 34.4 | 107.3 | 29.7 |
| non-tail-depth | 292.2 | 72.6 | 101.9 | 74.5 | 85.0 | 69.9 |
| deep-tail-walk | 294.0 | 72.5 | 101.0 | 75.1 | 85.0 | 99.1 |
| m3-demo-tests | 351.5 | 92.8 | 147.2 | 95.3 | 131.9 | 116.9 |
| text-concat | 294.2 | 16.1 | 104.8 | 18.3 | 80.0 | 30.5 |
| tail-loop | 294.3 | 916.4 | 104.2 | 844.5 | 90.4 | 1175.5 |

They are of one run on hosted virtual machines that share their hardware with others.
The machines are not alike, so a column says nothing of another. They are no bound,
and no check reads them.

## Check

```text
cargo run --locked --offline -p vibra-conformance --bin baseline -- --check target/nexus-harness/debug/<archive>
```

In the sweep the check against the dev archive passed on each target after the write.
On Windows it passed before it too, against the set that step 17 had stored on another
machine with another linker: all 246 rows are the same.

CI compares the 246 rows of each target on every pull request.
