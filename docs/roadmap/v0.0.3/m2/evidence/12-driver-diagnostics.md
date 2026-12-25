# M2 12 · Driver diagnostics

Registered at 55c657308 for X3-21, C3.2, chapters 05 and 07.
The controlled corpus is separate from executable parity. This step
changes no inventory keys, CLI options, project fields or language forms.

## What the tests observe

The closed reader validates the entire directory before the first case
build. It rejects unknown fields and a matching but unknown selector.
Each case uses a fresh checked @app with no grants, a private harness
archive copy and a private output. The diagnostic must have the case code,
level @error, no source, an empty span at zero, the requested triple,
binary name and embedded toolchain record. The adapter restores only the
fault, links at the same paths and runs the fixed fixture at unbounded quota.

| Selector | Fault and required observation |
| --- | --- |
| unsupported-target | Unknown triple before discovery, @tool.unsupportedTarget |
| missing-linker | No installation or compiler driver, @tool.missingLinkTool |
| missing-sdk | No SDK root or absent startup input queried through the Linux driver, @tool.missingSdk |
| version-mismatch | Wrong SDK pin, @tool.incompatibleToolchain |
| file-io | Real unreadable archive, @tool.buildFileFailed |
| spawn-failure | Selected program gone, @tool.linkFailed without status |
| link-failure | Real linker rejects readable junk, @tool.linkFailed with nonzero status |
| incompatible-artifact | Older ABI word in the emitted descriptor, @tool.incompatibleArtifact |

For admission the adapter resolves the descriptor symbol, edits its first
word, links with the selected tools and requires one coded runtime ABI
line, no run document and the host's refused-admission status. It carries
the observed refusal into the build diagnostic with the original request
context. The launcher writes a line, not a diagnostic document.

The adjacent tests include SDK before compiler before linker pins,
a locked or mode-000 input before a wrong launcher profile, the wrong
profile before spawn, spawn before linker exit and exit before admission.
A separate private SDK probe checks a failed library open. A host that
can still read the protected file fails with NOT RUN and the reason.

MSVC supplies the toolset version for both tools. The C driver supplies
its own and its linker's version. The SDK query uses getconf GNU_LIBC_VERSION
on the native GNU/Linux host and xcrun against the selected macOS root.
Only the adapter supplies expected versions. No installation is changed.

## Windows verification

Implementation through 207750d3, x86_64-pc-windows-msvc, rustc 1.96.1,
MSVC 14.43.34808, SDK 10.0.22621.0. The existing debug harness archive
has SHA-256 4296D16678880A20F05697F16F719FFC7BF00086F7ED0A09EFD54897A65E8ED9.

~~~powershell
cargo test --locked --offline -p vibra-build --all-features --test it -- discovery:: refusal:: object::atk_native_object_deterministic profile::a_part_of_another_profile profile::a_missing_driver unsupported:: executable::atk_native_not_run_reason
cargo test --locked --offline -p vibra-build --all-features --lib -- contents::
cargo test --locked --offline --all-features -p vibra-conformance --test it -- driver:: differential::a_build_without_its_tools_is_a_failure ambient_reads::the_build_driver_reads_the_machine_in_one_module --nocapture
cargo check --locked --offline -p vibra-build -p vibra-conformance --all-targets --all-features
cargo clippy --locked --offline -p vibra-build -p vibra-conformance --all-targets --all-features -- -D warnings
cargo fmt --all --check
git diff --check 55c657308
~~~

The focused selections above passed (21 build integration, 4 archive
unit, 8 conformance integration including all eight selectors). No
controlled fault was unavailable. Check includes the baseline binary.

An earlier selection including profile::a_refused_link_is_followed_by_a_clean_one
exited 1 (17 passed, 1 failed). The pre-existing local system archive
exports no launcher profile. This test remains unverified with a fresh
system archive. The local scope excludes rebuilding archives. CI builds
both profiles for build tests and the harness for conformance. No workflow
change is needed. Linux, macOS, full suites and parity remain pending CI.
