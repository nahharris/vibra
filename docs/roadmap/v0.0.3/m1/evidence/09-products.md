# Step 09 products

The [step guide](../steps/09.md) covers tuples and records under X3-11.
Integration base `0cc42c92`, branch `m1/09-products`.

## Expected behavior and probes

- [Declared types](../../../../spec/02-type-system.md#declared-types) and
  [Evaluation](../../../../spec/06-runtime.md#evaluation) fix the order of
  storage and the order of effects. A tuple is stored by index, a structural
  record in the canonical order of its names and a declared record in the
  order of its declaration. Operands run once in written order and are then
  bound to their cells.
- `the_empty_tuple_is_no_void` builds a `TUPLE` object of no cells, where
  `void` is the scalar zero. `a_record_is_stored_by_its_type_and_not_as_written`
  compares a declared record written in reverse with its structural
  counterpart. `a_generic_record_is_stored_as_declared` and `products_nest`
  cover instantiated and nested types.
- `operands_run_in_written_order_and_land_in_their_cells` records the order
  in which the operand functions are entered and reads the cells back.
  `an_operand_that_returns_ends_the_product_early` leaves no live object.
  `a_binding_read_twice_fills_two_cells` checks that a value in two cells is
  held twice. Each program runs at quota one and unbounded.
- `the_operands_of_a_product_are_its_cells_one_for_one` refuses a missing
  field, a duplicate field, an unknown field and a wrong arity before
  emission. The verifier case of `Inst::Build` with one slot in two cells
  fails with `ConsumedTwice`.
- `a_constant_product_is_built_in_storage_order` covers a literal product,
  nested in a list.
- `product_roots_match_their_documents_on_the_stepper` and
  `product_roots_match_on_native_code_at_both_quotas` compare seven roots
  with hand-written values at the checked type, including a declared tuple,
  a declared record and a generic record.
  `a_product_of_the_wrong_kind_or_arity_is_a_named_failure` rejects a tree of
  another kind, variant word or number of cells, at the root or inside it.

## Partial capability

`Construction::Tuple` and `Construction::Record` are in the slice. Two
residual forms keep a refused name and a row of their own in
`conformance/native-gaps.tsv`:

| Refused form | Predicate | Owner |
| --- | --- | --- |
| `product with invariant` | The type of the tuple or record states an invariant, with or without a consequence. | 15, 16 |
| `plan held in a product` | A cell of the product can hold a plan, directly or through a list or a declared type it names. | 55 |

`a_product_with_an_invariant_is_refused_by_name`, `a_stored_plan_is_refused`
and `a_product_is_supported_and_its_residue_is_refused_by_name` probe both
sides of each predicate and the four cells of the rows. A constant of a
product type that states an invariant stays `other literal`. Destructuring
stays `other pattern`.

## Accounting

No object layout, ABI, frame, registry, diagnostic or public schema changes.
The rendering of step 10 gains a shape for each product kind in its index of
types.

Stepper and Windows each move from 40/374 to 42/374 matches:
`V2-TYPE-NOMINAL-empty-tuple` and `V2-TYPE-GENERIC-depth-guard-within`. The
second builds no product. It matched once the constant of its guard lowered.
Linux and macOS remain pending. The other cases the guide names construct
their products from integers and stay pending for 04.

## Local verification

Tested merge `610053396c08fb2fbbeb8abca78650f6eb772899`. Windows
x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb).

| Command | Exit |
| --- | ---: |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 101 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| `cargo clippy ... --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 |

Build tests passed 48, differential 41 and coverage 27. The workspace passed
3,762 tests across 45 targets with six ignored and one failure:
`test_root::the_types_the_process_compares_are_the_types_it_renders` fails at
`List(U8)`. Step 62 holds that a test compares exactly the types the
rendering converts, and step 10 renders lists and variants that the
comparison does not take. The failure is on the integration base and no
product reaches it.

The independent corpus passed 1,766 cases with zero failed, unknown or
unavailable. Of the 373 executable cases the interpreter matched all, and the
stepper and Windows each matched 42 with 331 unavailable and no failures.
Integration review and CI remain pending.

SHA-256 for the system and harness bridge archives, respectively

```
ED9CBF5F6ED2E7386182E5787FDD296AD1D225D2A1F26BD6827F2D2B1B097B23
D1CCAF7F6878F1DF856BD88F1F269485766FC04DD111BCBD92A7ABA685FACBA8
```
