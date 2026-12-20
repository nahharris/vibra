# Step 33 • Default members

[Guide](../steps/33.md) · [Descriptor layout](../design/descriptors.md#selection-and-dynamic-dispatch) · [Raw logs](33-logs.zip)

## Handback

- v0.0.3 M1, step 33, X3-15, branch `m1/33-default-members`.
  Integration base `51304b2e`. Tested implementation and inventory
  `1c1d29f8abdcf8ebedef523425291f41d544ac9e`. Manual and design notes
  `e22cbadfe81e391efce4150b9eb177cb90d68873`. No push or PR.
- 02 Generics, Functions as values, Application, Interfaces and Substitution,
  06 Generic instantiation and Tail calls, 07 diagnostic registry.
  The corrected guide follows the existing rules. No new language spelling,
  diagnostic, schema, instruction, ABI, routine, status or capability key.
- Windows x86_64 MSVC, rustc 1.96.1. Each supported stepper and Windows
  execution runs unbounded and at quota one. Linux lint only. No macOS run.
  System then harness archive SHA-256 at verification start:

```text
F4246B13913D7EAAAA7D97BED941E8A866465C81F5506457F76E09F87626183D
972719E4D4A22778BB9A7F52156CFA89044C9DB57F6CC0AA63A3728C1621C8CD
```

## Observations

The new `V2-TYPE-INTERFACE-default-selected` inherits one body twice.
The first call scores (4 + 1) + 10 + 2 = 17. The second scores
20 + (6 + 1) + 2 = 29. The sum is 46. Nested calls on the receiver
and the fresh member binder select opposite `Item` choices. Formatting
twice gave identical text. The formatted source passed the focused run.
The controls `V2-TYPE-INTERFACE-default-override` and
`V2-TYPE-INTERFACE-missing-member` check the registered errors,
primary spans and related locations. A host probe checks each rejection
with a valid following function.

The nine `vibra-lower` selection tests include preflight of a refused
literal in an inherited body called only on a dead branch. Checked
reachability already visits every possible default and its guards.
A guarded generic default returns 3 or 9. A selected procedure fills
its omitted list label once and two awaits return 7 each. Its plan
owns the selected entry and complete operands. The test checks both quotas.
The new selection and preflight tests originally stopped at
`non-static contract call` (red.log).

For each backend the focused run went from 7 matches and 4 unavailable
to 9 matches and 2 unavailable. The two new agreements were
`V2-TYPE-INTERFACE-default-selected` and
`V2-CONTRACT-member-requires-open-default`. The latter selects a
supplied abstract member and checks both omission and an explicit label.
The other seven matches were the labelled default, member value default,
open item default, and both open Self and associated label pairs from
the guide. See probe-red.log, selected.log and selected-after.log.
Both structural `Ordered` cases (`default-member`, `ordered-defaults`)
remain pending. Their nested comparisons need structural dispatch.
Keep `non-static contract call` for residual selection through 31 and 56.
No Linux or macOS promotion.

## Verification

The implementation and case were frozen before the sweep. The final
commands used locked offline dependencies and warnings as errors.
Both archive builds and the final checks exited 0. The build tests
passed 48, differential 44, coverage 31 and boundaries 46. Workspace
tests passed 3,966 across 46 targets with zero failures and six ignored.
The workspace log separately records the platform exclusions and two
filesystem probes Windows prevented while handles were open.

An early selection command used the wrong test target. The corrected
command used `--test it selection::`. The standalone focused corpus
used the 13 guide and control cases with their own filtered inventory.
The first subset setup retained unrelated inventory rows, then missed
the header. The corrected baseline is probe-red.log. The full
pre-change run was interrupted after it held Cargo's executable open.
Windows refused replacement during an initial focused build and the
first differential and boundary commands (101). Eight runner launches
in the first workspace attempt failed while the executable was being
replaced (file not found, workspace exit 101). The rebuilt runner passed
all eight on the full retry. No expectation changed. See results.txt
and the retry logs in the archive.

Review, CI and integration SHA are pending. Row 33 is conditional on
integration. Step 52 retains guard coverage. The selection entries
transfer to the existing checked function, including its guard path.

The full corpus passed 1,851 cases with zero failed, unknown or
unavailable at the profile level. Interpreter 451 matched. Stepper and
Windows each matched 254 with 197 unavailable, zero pending agreements
and zero failures. The inventory at the integration base held 252
matches and 198 pending cells per column. One existing cell and one
new case now match in each column. No observation differed.
