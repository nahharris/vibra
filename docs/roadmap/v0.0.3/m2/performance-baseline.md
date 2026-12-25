# Performance baseline

**Draft: the macOS cells wait for its job.** The numbers that the tool of
[step 17](evidence/17-baseline-tool.md) measured in the [sweep](exit.md#the-sweep) of
M2. No threshold is set and no speedup is claimed. That document says what each
program does and what each number counts.

The whole sets are [Linux](evidence/baseline-x86_64-unknown-linux-gnu.tsv) and
[Windows](evidence/baseline-x86_64-pc-windows-msvc.tsv). The Windows set replaces that
of step 17, whose times were taken beside other builds and were not for publication.

## Where

| | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Image | `ubuntu26` 20261214.36.1 | `win25-vs2026` 20261213.340.1 | waiting |
| System | Linux 7.0.0-1024-azure, glibc 2.43 | Windows NT 10.0.26100.0 | waiting |
| Processor | AMD EPYC 9V74, 4 processors | AMD EPYC 9V45, 4 processors | waiting |
| Memory | 16,366,604 kB | 17,174,360,064 bytes | waiting |
| Linker | GNU ld 2.46, by `cc` 15.2.0 | MSVC 14.52.37025, SDK 10.0.26100.0 | waiting |
| Release harness archive, SHA-256 | `636fbe0d7bd5a6c1eb811337619266e9fe94027982de430a1bbaa9921e5500c5` | `34dc4671af3877fdacf6d1017163aba572d0e1537ce413a8a4510a4bfb1ce0ac` | waiting |

Each with `rustc` 1.96.1 at `b4573888f`, whose frozen paths are those of the freeze
commit `e6c702e24`. The archive is in release. The tool is in dev, its own crates
unoptimized, as in step 17, so a build time is that of an unoptimized compiler.

## What the engine decides

Equal on Linux and Windows, all 235 rows, those of each routine included. macOS waits.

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

The one metric that differs, in all eleven programs.

| Program | Windows | Linux | macOS |
| --- | ---: | ---: | ---: |
| start | 2,573 | 3,016 | waiting |
| effectful-walk | 87,147 | 92,664 | waiting |
| float-to-str | 21,734 | 22,376 | waiting |
| nested-value-5000 | 26,663 | 27,968 | waiting |
| array-fold | 287,228 | 319,512 | waiting |
| dict-insert | 155,300 | 153,744 | waiting |
| non-tail-depth | 10,647 | 10,856 | waiting |
| deep-tail-walk | 14,487 | 14,768 | waiting |
| m3-demo-tests | 258,110 | 278,704 | waiting |
| text-concat | 15,553 | 15,680 | waiting |
| tail-loop | 17,601 | 18,272 | waiting |

The object is COFF on Windows and ELF on Linux. The two differ in the size of a
relocation and of a symbol, and the code in its calling convention
([bridge audit](../m1/bridge-audit.md)). The share of each was not measured. That the
code does the same work is shown by the equal calls, frames and units.

## Times

Milliseconds, each the median of eleven samples. `build` starts with the checked
program and includes the link. `run` starts a process, and for `start` it is a program
that returns at once.

| Program | Linux build | Linux run | Windows build | Windows run | macOS build | macOS run |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| start | 290.5 | 1.8 | 100.3 | 9.7 | waiting | waiting |
| effectful-walk | 310.5 | 20.5 | 120.7 | 22.0 | waiting | waiting |
| float-to-str | 295.5 | 8.0 | 107.8 | 18.4 | waiting | waiting |
| nested-value-5000 | 295.5 | 16.1 | 107.5 | 34.8 | waiting | waiting |
| array-fold | 396.0 | 52.4 | 179.5 | 54.8 | waiting | waiting |
| dict-insert | 325.4 | 32.2 | 123.4 | 34.4 | waiting | waiting |
| non-tail-depth | 292.2 | 72.6 | 101.9 | 74.5 | waiting | waiting |
| deep-tail-walk | 294.0 | 72.5 | 101.0 | 75.1 | waiting | waiting |
| m3-demo-tests | 351.5 | 92.8 | 147.2 | 95.3 | waiting | waiting |
| text-concat | 294.2 | 16.1 | 104.8 | 18.3 | waiting | waiting |
| tail-loop | 294.3 | 916.4 | 104.2 | 844.5 | waiting | waiting |

They are of one run on hosted virtual machines that share their hardware with others.
The machines are not alike, so a column says nothing of another. They are no bound,
and no check reads them.

## Check

```text
cargo run --locked --offline -p vibra-conformance --bin baseline -- --check target/nexus-harness/debug/<archive>
```

In the sweep the check against the dev archive passed on both targets after the write.
On Windows it passed before it too, against the set that step 17 had stored on another
machine with another linker: all 246 rows are the same.
