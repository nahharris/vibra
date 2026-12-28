## Windows paths passed to the linker

The [M2 finding](../../m2/driver-audit.md#findings) concerns a relative
object or archive name starting with `@`. MSVC can interpret that argument
as the name of a response file. The public build path addresses this
before constructing any linker argument.

- The [driver](../../../../../crates/vibra-build/src/system.rs) allocates
  its own staging root. `BuildFiles::fresh_dir` resolves the requested
  directory with `std::path::absolute` before creating it.
- The [producer](../../../../../crates/vibra-build/src/pair.rs) stages
  the verified archive, object and executable under that absolute root.
  The [link pipeline](../../../../../crates/vibra-build/src/pipeline.rs)
  passes those paths to the toolchain. The relative workspace selector
  never becomes a bare linker argument.
- The low-level [command constructor](../../../../../crates/vibra-build/src/link.rs)
  still accepts arbitrary paths from its Rust caller. The evidence covers
  the shipped CLI and producer. Callers of the raw constructor must still
  provide unambiguous paths.

The Windows [step 02 host job](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161269024236)
passed both checks at `b10c49212`. Repeat them on the release candidate
and record the resulting job and commit here.

1. [`pair::pinned_pair`](../../../../../crates/vibra-build/tests/it/pair.rs)
   passes the relative staging name `@work`. Both paths are absolute,
   the manifest omits the staging name and root, and the program exits 7.
2. [`installed_build::installed_build_selects_both_entries_and_retires_after_release`](../../../../../crates/vibra-cli/tests/it/installed_build.rs)
   passes `--workspace @work` to the installed command from the parent
   directory. The two selected entries retain distinct slots. Their
   relocated executables exit 0 and 7 with empty streams.
