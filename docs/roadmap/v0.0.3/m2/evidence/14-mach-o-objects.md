# Step 14. Mach-O objects

[Guide](../steps/14.md) · [Native execution](../../../../spec/06-runtime.md#native-execution) ·
[Feasibility record](../../m1/feasibility.md)

## Contract

The generator emits for a third target, `aarch64-apple-darwin`
(`Target::MACOS_ARM64` in `crates/vibra-codegen/src/target.rs`): Mach-O, arm64,
the architecture's own baseline, Apple's C convention. It does so on every host.

An object is no support. `native_target()` is still an error on macOS, because no
profile links for it, and a build for macOS is `@tool.unsupportedTarget` and
writes nothing. `every_target_the_generator_emits_for_has_one_profile` names the
exception as `WITHOUT_A_PROFILE`. Step 03 removes it.

## What the object holds

| Fact | Mach-O | COFF and ELF, for comparison |
| --- | --- | --- |
| Header | `MH_OBJECT`, arm64, subtype "all", `MH_SUBSECTIONS_VIA_SYMBOLS` and no other flag | |
| Platform | `LC_BUILD_VERSION`: macOS, minimum system 0, SDK 0, no tools | |
| Sections | `__TEXT,__text` (align 4), `__TEXT,__const` (4), `__DATA,__const` (8) | `.text`, `.rdata`; `.text`, `.rodata`, `.data.rel.ro` |
| Symbols | The C name after one `_`. `_vibra_program` is the one exported definition, and the undefined ones are the routines the program needs | The C name |
| Relocations of code | `GOT_LOAD_PAGE21` and `GOT_LOAD_PAGEOFF12`, in pairs at `adrp` and `ldr` | `REL32` to `.refptr` slots; `GOTPCREL` |
| Relocations of data | `UNSIGNED`, 64-bit, 8-aligned, no addend | `ADDR64`; `64` |
| Unwind sections | None | None |

The guide expected branch, page and page offset relocations. There are none.
Cranelift reaches an imported routine, and a list of the object itself, through
the global offset table, as it does for ELF.

`unwind_info = true` makes Cranelift describe each frame, but `cranelift-object`
is not asked to write that down. So none of the three objects holds unwind data.
The comment in `target.rs` said that the Windows object did, and is corrected. No
setting changed.

## Tests

In `crates/vibra-codegen/tests/it`, over every program of the suite:

| Obligation | Test |
| --- | --- |
| Every program emits for three targets, twice with equal bytes, and in two processes | `emission_is_byte_identical_across_runs`, `emission_is_byte_identical_across_processes` |
| The undefined symbols are the bridge's routines, and an extra one is seen | `the_undefined_symbols_are_exactly_the_routines_the_program_needs`, `atk_native_imports_closed` |
| A Mach-O symbol without its `_` fails | `a_symbol_without_its_underscore_is_a_failure` |
| Relocation kinds by name, and an unknown one fails | `the_relocation_kinds_of_each_target_are_known`, `an_unknown_relocation_kind_is_a_failure` |
| Sections by name, none with unwind data | `the_sections_of_each_object_are_known_and_none_holds_unwind_data` |
| Header, platform, section types, symbol types, instruction pairs, order of relocations | `macho.rs` |
| Wide integers and pointers only, at most eight parameters | `the_routines_have_no_parameter_on_which_the_conventions_differ`, `every_signature_is_of_apples_convention_and_has_wide_integers` |
| The descriptor decodes to the program and is admitted | `the_descriptor_bytes_decode_to_the_program`, `the_emitted_descriptor_is_admitted` |
| A target states the facts of its ISA | `a_target_states_the_facts_of_its_isa` |

In `crates/vibra-build/tests/it`:

| Obligation | Test |
| --- | --- |
| A build for each target this host does not link for is refused, and writes nothing | `a_triple_this_host_does_not_link_is_unsupported_and_nothing_is_written` |
| Its code is `@tool.unsupportedTarget`, and an earlier output is gone | `a_triple_that_is_not_built_is_an_unsupported_target` |
| A host whose triple is known and has no profile links nothing | `a_host_links_for_its_own_profile_alone` |

## What was measured

The objects were emitted and read back on Windows x64. No Apple linker has read
one and nothing ran on macOS, so no inventory cell moves.