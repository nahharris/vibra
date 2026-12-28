# Common mistakes

| Symptom | Check |
| --- | --- |
| The reader stops at a declaration | Use `fn`, `proc` or `type` and a matching typed closer. Put comments after `//`. |
| A call fails to parse | Use `f(a b)` with no comma. For named fields, write `name: value`. |
| An import is invisible | Confirm the target root, exact case of the module path, public visibility and permitted unit dependencies. |
| A selector is rejected | Quote the entire selector, e.g. `vibra test '@tests.count."an empty line has no words"'`. |
| A value has no inferred conversion | Give the enclosing expression an expected type or use a typed helper. |
| A binding can fail | Match the enum exhaustively or use a refutable `let` with an early-return `else`. |
| A host call appears to do nothing | The procedure produces a plan. Execute it with `await` inside a procedure. |
| A file cannot be opened | Check the supplied directory, policy root, allowed action and filename. Do not broaden the grant to silence a denial. |
| A native build is refused | Check the host triple and packaged runtime, compiler, SDK and linker versions. Run `vibra-install --requirements` from the matching package. |

Start from the first diagnostic and its span. Retain the user's exact
input bytes until you understand how a formatting change affects the
workspace revision and any approval.
