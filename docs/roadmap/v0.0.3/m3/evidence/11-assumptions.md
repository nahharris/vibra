# Review of M2 assumptions

This table revisits the [driver audit](../../m2/driver-audit.md#assumptions)
and the [remaining M2 questions](../../m2/exit.md#open-and-trusted).
The [candidate registration](11-registration.md) defines which runs
count. A scripted fault shows what the adapter does with that input.
It does not show how often an operating system will produce it.

## Link tools and executables

| Assumption | What the release checks | Remaining reliance |
| --- | --- | --- |
| Windows system directories | The [discovery tests](../../../../../crates/vibra-build/tests/it/discovery.rs) include substituted tools and the installer reports a missing linker. | Windows supplies the correct roots for registry and Visual Studio discovery. |
| Linux and macOS system tools | [Independent version checks](../../../../../.github/scripts/check-identity.sh) compare reports for the compiler, SDK or C library and linker. | The administrator controls the files and links in `/usr/bin`. |
| Linker behavior | Compare the entire executable and manifest from distinct offline checkouts. Check the system archive digest and reject a changed pin. | A version report cannot establish how a tool implements its options. The compiler, linker and SDK are trusted. |
| Apple developer directory | Check the selected SDK and reject the [alternate SDK](06-macos.md#signed-comparison-after-the-linker-change). | The machine selects the intended developer tools. |
| Missing SDK diagnostic | [The scripted clang test](../../../../../crates/vibra-build/tests/it/profile.rs) supplies the measured error message. | Apple can change the wording. Another message can change the diagnostic category. The build still fails. |
| Apple linker signature | The [offline comparison](../../../../../.github/scripts/reproduce.py) includes the signature and calls `codesign --verify --strict` on each relocated executable. | No distribution signing or notarization is exercised. |
| Launch of an edited image | Distribution checks compare the image with the manifest. The [identity tests](../../../../../crates/vibra-build/tests/it/identity.rs) include swapped pairs and damaged bytes. | No reliance on macOS refusing launch. Runtime admission checks embedded requirements and cannot authenticate arbitrary machine code. |
| Deployment minimum | Inspect the load commands and run the linked image on macOS 26. | 11.0 is the declared minimum. Execution on macOS 11 remains unmeasured. |
| Windows response-file interpretation | The [relative-path controls](11-paths.md) pass `@work` through both producer and installed CLI. | The low-level constructor still requires unambiguous arguments from its Rust caller. |

## Startup and host calls

| Assumption | What the release checks | Remaining reliance |
| --- | --- | --- |
| POSIX entry without Rust startup | [Launcher audit](../../m1/bridge-audit.md#the-start-on-posix), linked programs and harness processes. | Only the exercised library behavior is covered. |
| Argument access | [Smoke tests](../../../../../crates/vibra-build/tests/it/smoke.rs) for the three argument adapters and the independent Windows process trial. | The platform passes the arguments and environment as documented. |
| Closed pipe | The same smoke suite checks a write after the reader closes, including the POSIX signal control. | The platform reports the observed pipe error. |
| Main-thread stack overflow | The depth test puts 100,000 non-tail calls on the runtime heap. The stack budget check also uses an unoptimized build. | No deliberate overflow of the real main-thread stack. Its termination remains a host assumption. |
| Thread visibility | The harness stack control starts and joins a thread. | Rust supplies the ordering guarantees across start and join. |
| Missing standard stream | [Startup controls](../../../../../crates/vibra-build/tests/it/authority_startup.rs) acquire a directory first. The [Linux trial](11-streams.md) forces the random provider's file fallback. | The directory test requires a POSIX shell. Windows handle inheritance differs. |
| Monotonic clock | [Repeated process readings](../../../../../crates/vibra-host/tests/it/system.rs) check nondecreasing observations. | Taking the greater reading can mask a clock that went backward. |
| Wall clock | Programs read host time. | The audit has no independent time reference. |
| Randomness | Check reported availability and the lengths of actual draws. | The operating system supplies unpredictable bytes. |
| Individual device errors | Scripted driver vectors, `each_adapter_error_has_its_case`, [budget refunds](../../../../../crates/vibra-host/tests/it/broker.rs), closed pipes, denied paths and missing files. | The suite cannot force every partial I/O, clock or entropy failure in the real device. |
| Native bindings | Test the bridge on all three hosts and check exported symbols and audited unsafe sites. | The OS agrees with the `libc` and `windows-sys` layouts and signatures. |

## Files and publication

| Assumption | What the release checks | Remaining reliance |
| --- | --- | --- |
| Remote or nested volumes | [POSIX volume controls](../../../../../crates/vibra-fs-scope/tests/it/posix.rs), [Windows controls](../../../../../crates/vibra-fs-scope/tests/it/controls.rs) and scripted volume responses. | A real mount or remote filesystem can be tested only where available. Keep the reported omissions with the suite counts. |
| Flush and rename durability | [Durability call order](../../../../../crates/vibra-fs-scope/tests/it/seam.rs), interrupted publication, verified recovery and reader retirement. | No power-loss simulation. Filesystem persistence and Windows journal behavior remain trusted. |
| Rename without replacement | [Publication controls](../../../../../crates/vibra-fs-scope/tests/it/publish.rs) check the existing destination and resulting files. | A test of the outcome cannot prove atomicity for every interleaving on Windows and macOS. |
| Lock lifetime | The POSIX suite checks `atk_posix_lock_dies_with_process`. Publication also exercises held readers and interrupted retirement. | Results apply to the tested filesystems and lock primitives. |
