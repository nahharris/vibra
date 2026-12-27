# Filesystem audit

Scope is every `unsafe` site of
[vibra-fs-scope](../../../../crates/vibra-fs-scope/src): the real calls of
`sys.rs` for Linux and macOS, and `windows.rs`. `posix.rs`, `other.rs`,
`name.rs` and `lib.rs` have none. The contract the crate serves, and what the
systems document of each call, is in the text of
[lib.rs](../../../../crates/vibra-fs-scope/src/lib.rs).

`every_unsafe_site_has_an_audit_row` in
[audit.rs](../../../../crates/vibra-fs-scope/tests/it/audit.rs) compares the sites
below with the sources, in order and with the function that holds each, and
`every_audit_row_names_tests_that_exist` finds each test. A site numbers the
word `unsafe` in its file from one. A changed argument at the same site is not
seen by the check and needs a reader.

## What every site relies on

- **D, the descriptor or handle.** Each is owned (`Owned`, `OwnedHandle`,
  `File`) or borrowed from its owner for the call, and closed by that owner once.
  A closed or a wrong number is an error of the system, not undefined behaviour,
  but it could name another file. So the owners matter for confinement, and no
  function takes a number from a caller outside the crate.
- **N, the name.** One component after `check_name`, in a `CString` that lives
  until the call returns. On Windows it is a `UNICODE_STRING` over a live buffer
  with its exact length.
- **O, the buffer the system writes.** A local of the type the call documents, or
  an allocation whose size in bytes is passed. It is read only after the call
  succeeded, and a structure as a whole only where the system writes the whole.
- **L, the layouts and signatures.** They come from `libc` 0.2.189 and
  `windows-sys`, for the target compiled. They are trusted.
- **One thread.** The seam is thread-local and an operation holds its descriptors
  alone. The crate has no atomic, no static with interior mutability and no
  shared buffer.

## Architectures and conventions

- **Memory ordering.** No site publishes data to another thread, so the weaker
  order of arm64 changes nothing. No test could show it.
- **Alignment.** Every buffer is a typed local, or a vector of `u64`, or of `u32`
  for `FILE_NAME_INFORMATION`, whose alignment is four. The records in a buffer of
  names are read as bytes, never through a typed reference.
- **Variadic calls.** `open`, `openat` and `fcntl` are variadic in C. Apple's
  convention for arm64 passes the variable arguments on the stack, where the
  System V convention uses registers. `libc` declares the three as variadic, so
  the compiler does it. Declared otherwise, a created file would get a mode from
  whatever the stack held: `a_created_entry_has_the_mode_the_call_passes` would
  fail, and for `fcntl` `an_open_never_takes_the_number_of_a_closed_stream`. The
  other calls have fixed parameters.
- **Windows x64.** `windows-sys` declares each function with the system's
  convention. None is variadic.
- **Page size.** The crate maps no memory and asks for no page. The 64 KiB buffer
  of a listing is a size of ours, not of the system's.

## The sites

| Site | Function and call | Precondition, and who guarantees it | Relies on | Tests |
| --- | --- | --- | --- | --- |
| `sys.rs#1` | `into_file`: `File::from_raw_fd` | the number is open and has no other owner: `Owned::into_raw` gave it up without a close | D | `a_created_file_is_written_in_its_parent`, `no_handle_kept` |
| `sys.rs#2` | `drop`: `closedir` | the stream is open and this value owns it: `closedir` of the seam takes the stream out of a value whose drop never runs | D | `no_handle_kept`: a close refused by the seam leaves the stream to its drop |
| `sys.rs#3` | `clear_errno`: write through `__errno_location` or `__error` | the address is this thread's `errno`, valid for its life: the C library | L | `list_a_subdirectory`: its end is told from a failure. A stale value would show only after an earlier error |
| `sys.rs#4` | `above_the_streams`: `fcntl` `F_DUPFD_CLOEXEC` | the number was just opened by the caller; the least number is an `int`, passed as a variable argument | D | `an_open_never_takes_the_number_of_a_closed_stream` |
| `sys.rs#5` | `open`: `open` | the path is a `CString`; no mode is due, since no flag creates | N | `an_open_never_takes_the_number_of_a_closed_stream`, `read_a_file` |
| `sys.rs#6` | `lstat`: `lstat` | the path is a `CString`; the buffer is a `stat` | N, O, L | `atk_posix_root_is_link` |
| `sys.rs#7` | `lstat`: `assume_init_ref` | the call succeeded, and it writes the whole `stat` | O | `atk_posix_root_is_link` |
| `sys.rs#8` | `openat`: `openat` | the directory is held; the mode is passed always, as an `unsigned int`, and read only when the flags create | D, N | `a_created_entry_has_the_mode_the_call_passes`, `atk_posix_no_follow` |
| `sys.rs#9` | `fstat`: `fstat` | the descriptor is open; the buffer is a `stat` | D, O, L | `stat_a_file`, `link_count_two` |
| `sys.rs#10` | `fstat`: `assume_init_ref` | the call succeeded, and it writes the whole `stat` | O | `stat_a_file`, `link_count_two` |
| `sys.rs#11` | `fstatat`: `fstatat` | the directory is held; the buffer is a `stat` | D, N, O, L | `atk_posix_hard_link_refused`, `atk_publish_lock_identity` |
| `sys.rs#12` | `fstatat`: `assume_init_ref` | the call succeeded, and it writes the whole `stat` | O | `atk_posix_hard_link_refused`, `atk_publish_lock_identity` |
| `sys.rs#13` | `statx`: `statx`, Linux | the directory is held; the buffer is a `statx` | D, N, O, L | `opens_nested_directories_to_depth_three`, `atk_posix_mount_crossing_refused` |
| `sys.rs#14` | `statx`: `assume_init_ref`, Linux | the call succeeded; the buffer began as zeros, and the mask says whether the mount identifier is there | O | `opens_nested_directories_to_depth_three`, `atk_posix_uncertain_name_fails_closed` |
| `sys.rs#15` | `fstatfs`: `fstatfs`, Linux | the descriptor is open; the buffer is a `statfs` | D, O, L | `read_a_file`, whose root passes the check; `atk_posix_remote_volume_refused` |
| `sys.rs#16` | `fstatfs`: `assume_init_ref`, Linux | the call succeeded; the buffer began as zeros, a valid value | O | `read_a_file`, `atk_posix_remote_volume_refused` |
| `sys.rs#17` | `fstatfs`: `fstatfs`, macOS | the descriptor is open; the buffer is a `statfs` of 64-bit inodes, the only one on arm64 | D, O, L | `read_a_file`, `atk_posix_remote_volume_refused` |
| `sys.rs#18` | `fstatfs`: `assume_init_ref`, macOS | the call succeeded; the name of the type is read to its first zero within the array | O | `read_a_file`, `atk_posix_remote_volume_refused` |
| `sys.rs#19` | `fdopendir`: `fdopendir` | the number is an open directory whose owner gave it up; on failure the caller owns it again | D | `list_a_subdirectory`, `no_handle_kept` |
| `sys.rs#20` | `readdir`: `readdir` | the stream is borrowed exclusively, so no other call moves its record | D | `list_a_subdirectory`, `atk_posix_independent_scan` |
| `sys.rs#21` | `readdir`: read of `d_name` and `d_ino` | the entry is not null and lives until the next call on the stream; the name ends in a zero inside the record. The record has `d_reclen` bytes, fewer than the structure declares, so the two fields are read through raw pointers and no reference to the whole is made | L | `list_a_subdirectory`, `a_listing_longer_than_a_buffer_is_whole` |
| `sys.rs#22` | `closedir`: `closedir` | the stream is taken by value and its drop never runs | D | `no_handle_kept` |
| `sys.rs#23` | `renameat`: `renameat` | the directory is held, once for both names | D, N | `atk_posix_rename_replaces` |
| `sys.rs#24` | `rename_exclusive`: `renameat2`, Linux | the same, and a flag the call documents | D, N | `atk_posix_create_no_replace`, `atk_publish_rename_no_replace` |
| `sys.rs#25` | `rename_exclusive`: `renameatx_np`, macOS | the same, and a flag the call documents | D, N | `atk_posix_create_no_replace`, `atk_publish_rename_no_replace` |
| `sys.rs#26` | `unlinkat`: `unlinkat` | the parent is held. Flags zero exclude directories and `AT_REMOVEDIR` removes only an empty directory | D, N | `reserved_name_exists`, `atk_posix_remove_swapped_entry`, `atk_posix_remove_empty_branches` |
| `sys.rs#27` | `mkdirat`: `mkdirat` | the directory is held; the mode is a fixed parameter of type `mode_t`, which is 16 bits on macOS | D, N | `a_created_entry_has_the_mode_the_call_passes`, `atk_publish_directory_created_once` |
| `sys.rs#28` | `fsync`: `fsync` | the descriptor is open | D | `atk_posix_durability_calls`: the order of the calls, not durability |
| `sys.rs#29` | `full_fsync`: `fcntl` `F_FULLFSYNC`, macOS | the descriptor is open; the command takes no third argument | D | `atk_posix_durability_calls`: the order of the calls, not durability |
| `sys.rs#30` | `flock`: `flock` | the descriptor is open | D | `atk_posix_lock_dies_with_process`, `atk_publish_lock_shared_exclusive` |
| `sys.rs#31` | `close`: `close` | the caller owned the number and gave it up; a failed close is not tried again, since the number may be another's by then | D | `no_handle_kept` |
| `sys.rs#32` | `an_open_never_takes_the_number_of_a_closed_stream`: `close` | nothing else in the child process uses standard input | D | `an_open_never_takes_the_number_of_a_closed_stream` |
| `sys.rs#33` | `an_open_never_takes_the_number_of_a_closed_stream`: `open` | the path is a C literal | N | `an_open_never_takes_the_number_of_a_closed_stream` |
| `windows.rs#1` | `dispose`: `SetFileInformationByHandle` | the caller owns the handle opened with `DELETE` and passes the structure and size of its class | D, L | `reserved_name_exists`, `atk_publish_remove_follows_no_link`, `atk_retire_remove_empty`, `atk_retire_remove_held`, `atk_retire_locked_manifest` |
| `windows.rs#2` | `flush`: `FlushFileBuffers` | the handle is owned by the file | D | `directory_flush`, `publish_replaces`: that the call succeeds, not durability |
| `windows.rs#3` | `rename_into`: `NtSetInformationFile` | the file and the directory are held; the buffer is aligned to eight bytes and holds the name with its length | D, N, L | `publish_replaces`, `atk_publish_rename_no_replace` |
| `windows.rs#4` | `lock`: `LockFileEx` | the handle is synchronous, so the system is done with `OVERLAPPED` when the call returns | D, O | `atk_publish_lock_shared_exclusive` |
| `windows.rs#5` | `file_id`: `GetFileInformationByHandleEx` | the handle is borrowed; the structure is that of the class, with its size | D, O, L | `atk_publish_lock_identity` |
| `windows.rs#6` | `entries`: `NtQueryDirectoryFile` | the handle is synchronous and owned; the buffer has the size passed; the names are then read as bytes with every offset checked | D, O | `list_a_subdirectory`, `a_listing_longer_than_a_buffer_is_whole` |
| `windows.rs#7` | `nt_open`: `NtCreateFile` | the parent is borrowed; the attributes, the name and its buffer live until the call returns | D, N, O | `opens_nested_directories_to_depth_three`, `atk_fs_swapped_junction` |
| `windows.rs#8` | `nt_open`: `OwnedHandle::from_raw_handle` | the call succeeded, so the handle is new and has no other owner | D | `no_handle_kept` |
| `windows.rs#9` | `attributes`: `NtQueryInformationFile` | the handle is borrowed; the structure has the layout of the class, with its size | D, O, L | `atk_fs_junction` |
| `windows.rs#10` | `standard`: `NtQueryInformationFile` | the same | D, O, L | `link_count_two`, `stat_a_file` |
| `windows.rs#11` | `real_name`: `NtQueryInformationFile` | the buffer has the size passed and the alignment of `FILE_NAME_INFORMATION`; the length in it is checked before the name is read | D, O | `atk_fs_case_alias`, `atk_fs_short_name` |
| `windows.rs#12` | `device_characteristics`: `NtQueryVolumeInformationFile` | the handle is borrowed; the structure is that of the class, with its size | D, O, L | `read_a_file`, whose root passes the check; `a_root_on_a_remote_volume_is_unsupported` |
| `windows.rs#13` | `close`: `CloseHandle` | `into_raw_handle` gave up the file, so nothing closes it again | D | `reserved_name_exists`: the name goes when this handle closes |
| `windows.rs#14` | `is_regular_file`: `GetFileType` | the handle is borrowed | D | `a_pipe_has_no_known_size`, `a_regular_file_reports_what_remains` |
| `windows.rs#15` | `inheritable`: `GetHandleInformation` | the handle is borrowed; the flags are a local | D, O | `no_handle_is_inheritable` |

## What the tests do not show

- A test shows that a call does its work, not that its memory argument holds. A
  buffer that is too small by a field, or a handle closed twice, can pass. The
  sizes are written as `size_of` of the type passed.
- `atk_posix_mount_crossing_refused` needs a mount and
  `atk_posix_remote_volume_refused` and `a_root_on_a_remote_volume_is_unsupported`
  need a remote one. Without it they print `NOT RUN`, which is no pass. The
  scripted seam covers their branches, not their calls.
- `list_sorted` and the rows of a case alias print `NOT RUN` where the volume
  does not have the case sensitivity they need. No row above rests on them alone,
  except `atk_fs_case_alias` and `atk_fs_short_name` together for `real_name`.
- The rows of `sys.rs` run on Linux and on macOS in their own jobs. From Windows
  the code is only type-checked.

## Findings

- **Repaired.** `readdir` made a reference to a whole `dirent`. The record is
  shorter than the structure on both systems (`d_reclen`), so the reference
  covered bytes nobody promised. The two fields are now read through raw
  pointers. No test failed before: the memory after the record was readable in
  practice.
- **Repaired.** `closedir` kept the stream from its drop by forgetting its box,
  so each scan of a directory lost the eight bytes of the box. The value is now
  moved out and the box freed. No test counts allocations, so none failed before.
- **Repaired, a gap of tests.** Nothing drove `Dir::drop`, the variadic mode of
  `openat`, or a listing longer than one buffer. The tests are in the rows
  `sys.rs#2`, `sys.rs#8` and `windows.rs#6`.
- **Open, trusted.** Between an `open` that gives the number of a closed standard
  stream and the copy above it, the number names our directory. Another thread
  that wrote to the stream then would write to it. The runtime opens on one
  thread and nothing else writes in that window.
- **Open, trusted.** What the documentation of the systems does not state is
  listed in lib.rs under "What the platforms document" and "What the release
  assumes". It is in the [assumptions](driver-audit.md#assumptions).
