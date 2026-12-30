//! Step 08: the `@claim.v2` record and its identity
//! (`docs/spec/05-tooling.md`, "Snapshot, claim and witness identity").

use vibra_workspace::identity::claim::{ClaimParts, ClaimRecord};

/// The placeholder identity of the chapter's vectors: the anchor of
/// `proc main` of module `@hello.main` of package `hello` `0.1.0`.
const HELLO_MAIN: &str =
    "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad";

/// The claim vector's signature record, written out of field order and
/// over several lines: the writer's bytes come from the schema.
fn vector_signature() -> String {
    format!(
        "{{typeInfo = {{effects = {{roots = []}} result = {{arguments = [] seed = \"{HELLO_MAIN}\"\n \
         path = @std.process.ExitCode kind = @declared}} labels = [=] parameters = [] kind = @proc}} \
         binders = []}}"
    )
}

/// The placeholder record of the chapter's claim vector, field by field.
fn vector_parts() -> ClaimParts {
    ClaimParts {
        declaration: HELLO_MAIN.to_owned(),
        kind: "@proc".to_owned(),
        access: "@public".to_owned(),
        signature: Some(vector_signature()),
        ..ClaimParts::default()
    }
}

/// `V2-TOOL-claim-vector`: 457 canonical bytes, their first and last bytes,
/// and the identity of the chapter. The vector is a `proc` and holds no
/// `representationAccess`, so renaming that field changed neither.
#[test]
fn the_claim_vector() {
    let record = ClaimRecord::new(&vector_parts()).expect("the vector is a claim");
    let bytes = record.canonical_bytes();
    assert_eq!(bytes.len(), 457, "{bytes}");
    assert!(
        bytes.starts_with("{format = @claim.v2 declaration = \"sha256:213e"),
        "{bytes}"
    );
    assert!(
        bytes.ends_with("implementations = [] targets = []}"),
        "{bytes}"
    );
    assert_eq!(
        record.identity(),
        "sha256:cb751abac030a18afb8628a850b862ce120c4b3b75ff79fa05334a9e5430505d"
    );
}

/// `ATK-claim-record-is-schema-typed`: a record written with its fields out
/// of order, on several lines, has the canonical bytes of the vector; a
/// record with a field the schema does not have, or with a field of the
/// wrong type, is refused.
#[test]
fn atk_claim_record_is_schema_typed() {
    let reversed = format!(
        "{{targets = []\n implementations = [] guards = [] defaults = [=] signature = {}\n \
         access = @public kind = @proc declaration = \"{HELLO_MAIN}\" format = @claim.v2}}",
        vector_signature()
    );
    let record = ClaimRecord::decode(reversed.as_bytes()).expect("the reversed record");
    assert_eq!(
        record.canonical_bytes(),
        ClaimRecord::new(&vector_parts())
            .expect("the vector")
            .canonical_bytes()
    );
    assert_eq!(
        record.identity(),
        "sha256:cb751abac030a18afb8628a850b862ce120c4b3b75ff79fa05334a9e5430505d"
    );
    let unknown = reversed.replace("guards = []", "guards = [] doc = \"d\"");
    assert!(ClaimRecord::decode(unknown.as_bytes()).is_err());
    let mistyped = reversed.replace("kind = @proc", "kind = \"proc\"");
    assert!(ClaimRecord::decode(mistyped.as_bytes()).is_err());
    let mut missing = vector_parts();
    missing.kind = "@impl".to_owned();
    assert!(ClaimRecord::new(&missing).is_err());
}

/// The trees of the corpus rows of step 08, each loaded, resolved, and
/// checked, and the relation its row states asserted between the claims of
/// its declarations.
mod corpus_claims {
    use std::path::{Path, PathBuf};

    use vibra_resolve::{Resolution, ResolveInput, ResolvedDeclaration, resolve};
    use vibra_workspace::identity::claim::{ClaimInputs, ClaimRecord, claim_of};
    use vibra_workspace::identity::{Identities, identities};
    use vibra_workspace::{
        Expectations, SourceSnapshot, WorkspaceCheck, check_snapshot, resolve_input,
        workspace_revision,
    };

    use crate::support::{TempDir, capture};

    /// The tree of the corpus case `case` of the `TOOL` section.
    pub(super) fn tree(case: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/cases/TOOL")
            .join(case)
            .join("tree")
    }

    /// One tree, captured, resolved, and checked.
    pub(super) struct Checked {
        pub(super) snapshot: SourceSnapshot,
        pub(super) input: ResolveInput,
        pub(super) resolution: Resolution,
        pub(super) check: WorkspaceCheck,
    }

    impl Checked {
        pub(super) fn of(root: &Path) -> Self {
            let snapshot = capture(root).expect("the tree captures");
            let input = resolve_input(&snapshot).expect("the library loads");
            let resolution = resolve(&input);
            let check = check_snapshot(&snapshot, None, &Expectations::default());
            assert!(!check.has_errors(), "{:?}", check.diagnostics());
            Self {
                snapshot,
                input,
                resolution,
                check,
            }
        }

        pub(super) fn identities(&self) -> Identities {
            identities(
                &self.snapshot,
                &self.input,
                &self.resolution,
                self.check.check(),
                self.check.entries(),
                self.check.covered(),
            )
            .expect("the tree is checked")
        }

        pub(super) fn revision(&self) -> String {
            workspace_revision(&self.snapshot.revision_records()).expect("a revision")
        }

        /// The declaration `name` owned by `owner` (empty for none) in the
        /// module `module`.
        pub(super) fn declaration(
            &self,
            module: &str,
            owner: &str,
            name: &str,
        ) -> &ResolvedDeclaration {
            self.resolution
                .declarations()
                .iter()
                .find(|declaration| {
                    let anchor = declaration.anchor();
                    anchor.module() == module
                        && anchor.owner() == owner
                        && anchor.name() == name
                })
                .unwrap_or_else(|| panic!("no declaration {module} {owner} {name}"))
        }

        /// The declaration identity of `name` in `@app.main`.
        pub(super) fn anchor(&self, owner: &str, name: &str) -> String {
            self.declaration("@app.main", owner, name)
                .identity()
                .as_str()
                .to_owned()
        }

        /// The claim identity of `name` in `@app.main`, through
        /// [`identities`].
        pub(super) fn claim(&self, owner: &str, name: &str) -> String {
            let identity = self.anchor(owner, name);
            let identities = self.identities();
            match identities
                .declarations
                .get(&identity)
                .map(|found| &found.claim)
            {
                Some(Ok(claim)) => claim.clone(),
                found => panic!("{owner}.{name} has no claim: {found:?}"),
            }
        }

        /// The claim record of `name` in `module`.
        pub(super) fn record(
            &self,
            module: &str,
            owner: &str,
            name: &str,
        ) -> ClaimRecord {
            let inputs = ClaimInputs::new(
                &self.snapshot,
                &self.resolution,
                self.check.check(),
                self.check.entries(),
            )
            .covering(self.check.covered());
            claim_of(self.declaration(module, owner, name), &inputs).expect("a claim")
        }
    }

    /// The rule's tree and its `-changed` tree.
    fn pair(rule: &str) -> (Checked, Checked) {
        (
            Checked::of(&tree(rule)),
            Checked::of(&tree(&format!("{rule}-changed"))),
        )
    }

    /// `V2-TOOL-claim-vector`, its second half: the real `hello` entry's
    /// record is the vector's but for the identity the vector's `ExitCode`
    /// seed holds as a placeholder, the access (the tooling chapter's index
    /// example gives the real `main` `access: @private`), and its `targets`.
    #[test]
    fn the_real_hello_entry_differs_from_the_vector_in_its_placeholders_and_targets() {
        let hello = Checked::of(&tree("V2-TOOL-claim-vector"));
        let real = hello.record("@hello.main", "", "main");
        let exit_code = real
            .document()
            .root()
            .get("signature")
            .and_then(|signature| signature.get("typeInfo"))
            .and_then(|type_info| type_info.get("result"))
            .and_then(|result| result.get("seed"))
            .and_then(|seed| seed.as_str())
            .expect("the result's seed")
            .to_owned();
        let vector = ClaimRecord::new(&super::vector_parts())
            .expect("the vector")
            .canonical_bytes();
        let expected = vector
            .replacen(
                &format!("seed = \"{}\"", super::HELLO_MAIN),
                &format!("seed = \"{exit_code}\""),
                1,
            )
            .replacen("access = @public", "access = @private", 1)
            .replace(
                "targets = []",
                "targets = [{target = @hello effects = [] bindings = []}]",
            );
        assert_eq!(real.canonical_bytes(), expected);
        assert_ne!(exit_code, super::HELLO_MAIN);
    }

    /// `V2-TOOL-claim-body-edit-same`.
    #[test]
    fn body_edit_same() {
        let (first, second) = pair("V2-TOOL-claim-body-edit-same");
        assert_eq!(first.anchor("", "main"), second.anchor("", "main"));
        assert_eq!(first.claim("", "main"), second.claim("", "main"));
    }

    /// A declaration's witness through [`identities`]: a body edit leaves
    /// the claim and changes the witness, which is the one step 13's
    /// witnesses give the declaration's group.
    #[test]
    fn identities_hold_each_declarations_witness() {
        let (first, second) = pair("V2-TOOL-claim-body-edit-same");
        let main = first.anchor("", "main");
        let (first, second) = (first.identities(), second.identities());
        let (before, after) = (
            first.declarations.get(&main).expect("main has identities"),
            second.declarations.get(&main).expect("main has identities"),
        );
        assert_eq!(before.claim, after.claim);
        assert_ne!(before.witness, after.witness);
        for (identities, held) in [(&first, before), (&second, after)] {
            assert_eq!(identities.witnesses.witness(&main), held.witness());
            assert_eq!(identities.witnesses.group(&main), held.group);
            assert!(
                held.witness()
                    .is_some_and(|witness| witness.starts_with("sha256:"))
            );
        }
    }

    /// `V2-TOOL-claim-comment-same`.
    #[test]
    fn comment_same() {
        let (first, second) = pair("V2-TOOL-claim-comment-same");
        assert_eq!(first.claim("", "f"), second.claim("", "f"));
    }

    /// `V2-TOOL-claim-layout-same`: a default and a guard are in both.
    #[test]
    fn layout_same() {
        let (first, second) = pair("V2-TOOL-claim-layout-same");
        assert_eq!(first.claim("", "f"), second.claim("", "f"));
        let bytes = first.record("@app.main", "", "f").canonical_bytes();
        assert!(
            bytes.contains(
                "defaults = [\"by\" = \"2i32\"] guards = [{kind = @requires predicate = \"Ordered.greater(x 0i32)\"}]"
            ),
            "{bytes}"
        );
    }

    /// `V2-TOOL-claim-signature-changes`.
    #[test]
    fn signature_changes() {
        let (first, second) = pair("V2-TOOL-claim-signature-changes");
        assert_ne!(first.claim("", "f"), second.claim("", "f"));
    }

    /// `V2-TOOL-claim-given-order-same`: a bound is written on its binder,
    /// so both trees list `T` then `U`, each with its bound, and their claims
    /// are equal.
    #[test]
    fn given_order_same() {
        let (first, second) = pair("V2-TOOL-claim-given-order-same");
        assert_eq!(first.claim("", "f"), second.claim("", "f"));
        for checked in [&first, &second] {
            let bytes = checked.record("@app.main", "", "f").canonical_bytes();
            let t = bytes
                .find("{name = \"T\" bound = {contract = {path = @std.core.Equatable");
            let u = bytes
                .find("{name = \"U\" bound = {contract = {path = @std.core.Ordered");
            assert!(t.is_some() && u.is_some() && t < u, "{bytes}");
        }
    }

    /// `V2-TOOL-claim-header-order-changes`: `fn f(T U)` against
    /// `fn f(U T)`; the binders follow the header, and `t: T` is binder 0 in
    /// the first and binder 1 in the second.
    #[test]
    fn header_order_changes() {
        let (first, second) = pair("V2-TOOL-claim-header-order-changes");
        assert_ne!(first.claim("", "f"), second.claim("", "f"));
        let first = first.record("@app.main", "", "f").canonical_bytes();
        let second = second.record("@app.main", "", "f").canonical_bytes();
        assert!(
            first.contains(
                "parameters = [{kind = @binder index = 0u64} {kind = @binder index = 1u64}]"
            ),
            "{first}"
        );
        assert!(
            second.contains(
                "parameters = [{kind = @binder index = 1u64} {kind = @binder index = 0u64}]"
            ),
            "{second}"
        );
        let u =
            second.find("{name = \"U\" bound = {contract = {path = @std.core.Ordered");
        let t = second
            .find("{name = \"T\" bound = {contract = {path = @std.core.Equatable");
        assert!(u.is_some() && t.is_some() && u < t, "{second}");
    }
    /// `V2-TOOL-claim-default-changes`.
    #[test]
    fn default_changes() {
        let (first, second) = pair("V2-TOOL-claim-default-changes");
        assert_ne!(first.claim("", "f"), second.claim("", "f"));
    }

    /// `V2-TOOL-claim-default-escape-changes`.
    #[test]
    fn default_escape_changes() {
        let (first, second) = pair("V2-TOOL-claim-default-escape-changes");
        assert_ne!(first.claim("", "f"), second.claim("", "f"));
    }

    /// `V2-TOOL-claim-guard-changes`.
    #[test]
    fn guard_changes() {
        let (first, second) = pair("V2-TOOL-claim-guard-changes");
        assert_ne!(first.claim("", "f"), second.claim("", "f"));
    }

    /// `V2-TOOL-claim-representation-changes`.
    #[test]
    fn representation_changes() {
        let (first, second) = pair("V2-TOOL-claim-representation-changes");
        assert_ne!(first.claim("", "Celsius"), second.claim("", "Celsius"));
    }

    /// `V2-TOOL-claim-impl-choice-changes`: the type's claim holds the
    /// implementation record, whose choice differs.
    #[test]
    fn impl_choice_changes() {
        let (first, second) = pair("V2-TOOL-claim-impl-choice-changes");
        assert_ne!(first.claim("", "Countdown"), second.claim("", "Countdown"));
        let bytes = first.record("@app.main", "", "Countdown").canonical_bytes();
        assert!(bytes.contains("choices = [\"Item\" = @u8]}]"), "{bytes}");
        let bytes = second
            .record("@app.main", "", "Countdown")
            .canonical_bytes();
        assert!(bytes.contains("choices = [\"Item\" = @u16]}]"), "{bytes}");
    }
    /// `V2-TOOL-claim-binding-changes`: the entry's claim differs and no
    /// other claim does.
    #[test]
    fn binding_changes() {
        let (first, second) = pair("V2-TOOL-claim-binding-changes");
        assert_ne!(first.claim("", "main"), second.claim("", "main"));
        let (mut first, mut second) = (first.identities(), second.identities());
        let main =
            Checked::of(&tree("V2-TOOL-claim-binding-changes")).anchor("", "main");
        first.declarations.remove(&main);
        second.declarations.remove(&main);
        assert!(!first.declarations.is_empty());
        assert_eq!(first, second);
    }

    /// `V2-TOOL-claim-rename-changes`.
    #[test]
    fn rename_changes() {
        let (first, second) = pair("V2-TOOL-claim-rename-changes");
        assert_ne!(first.anchor("", "f"), second.anchor("", "g"));
        assert_ne!(first.claim("", "f"), second.claim("", "g"));
    }

    /// `V2-TOOL-claim-move-changes`: `f`, moved from `@app.main` to
    /// `@app.other` with its text unchanged, has another identity and
    /// another claim; `g` and `h`, which stay, keep theirs.
    #[test]
    fn move_changes() {
        let (first, second) = pair("V2-TOOL-claim-move-changes");
        let identity = |checked: &Checked, module: &str, name: &str| {
            checked
                .declaration(module, "", name)
                .identity()
                .as_str()
                .to_owned()
        };
        let claim = |checked: &Checked, identity: &str| match checked
            .identities()
            .declarations
            .get(identity)
            .map(|found| &found.claim)
        {
            Some(Ok(claim)) => claim.clone(),
            found => panic!("{identity} has no claim: {found:?}"),
        };
        let before = identity(&first, "@app.main", "f");
        let after = identity(&second, "@app.other", "f");
        assert_ne!(before, after);
        assert_ne!(claim(&first, &before), claim(&second, &after));
        for (module, name) in [("@app.main", "g"), ("@app.other", "h")] {
            let kept = identity(&first, module, name);
            assert_eq!(kept, identity(&second, module, name), "{name}");
            assert_eq!(claim(&first, &kept), claim(&second, &kept), "{name}");
        }
    }

    /// `V2-TOOL-claim-doc-same`.
    #[test]
    fn doc_same() {
        let (first, second) = pair("V2-TOOL-claim-doc-same");
        assert_eq!(first.claim("", "f"), second.claim("", "f"));
    }

    /// `V2-TOOL-claim-omitted-row-equals-empty`.
    #[test]
    fn omitted_row_equals_empty() {
        let (first, second) = pair("V2-TOOL-claim-omitted-row-equals-empty");
        assert_eq!(first.claim("", "p"), second.claim("", "p"));
    }

    /// `V2-TOOL-claim-omitted-representation`.
    #[test]
    fn omitted_representation() {
        let (first, second) = pair("V2-TOOL-claim-omitted-representation");
        assert_eq!(first.claim("", "Celsius"), second.claim("", "Celsius"));
    }

    /// `V2-TOOL-claim-kind-type-where`: `kind: @type`, the resolved access
    /// of the representation, `typeInfo` `@i32`, one `@where` guard.
    #[test]
    fn kind_type_where() {
        let checked = Checked::of(&tree("V2-TOOL-claim-kind-type-where"));
        let record = checked.record("@app.main", "", "Positive");
        let root = record.document().root();
        assert_eq!(
            root.get("kind").and_then(|kind| kind.as_atom()),
            Some("@type")
        );
        assert_eq!(
            root.get("representationAccess")
                .and_then(|access| access.as_atom()),
            Some("@private")
        );
        assert_eq!(
            root.get("signature")
                .and_then(|signature| signature.get("typeInfo"))
                .and_then(|type_info| type_info.as_atom()),
            Some("@i32")
        );
        let bytes = record.canonical_bytes();
        assert!(
            bytes.contains("guards = [{kind = @where predicate = \"positive\"}]"),
            "{bytes}"
        );
    }
    /// `V2-TOOL-claim-kind-interface`: the interface's signature is its
    /// binders alone, `members` holds `render` with its claim, and
    /// `render` has its own claim with `receiver: 0u64`.
    #[test]
    fn kind_interface() {
        let checked = Checked::of(&tree("V2-TOOL-claim-kind-interface"));
        let render = checked.record("@app.main", "P", "render");
        let receiver = render
            .document()
            .root()
            .get("signature")
            .and_then(|signature| signature.get("receiver"))
            .and_then(|receiver| receiver.as_integer());
        assert_eq!(receiver, Some(0));
        let interface = checked.record("@app.main", "", "P");
        let root = interface.document().root();
        assert_eq!(
            root.get("kind").and_then(|kind| kind.as_atom()),
            Some("@interface")
        );
        let bytes = interface.canonical_bytes();
        assert!(
            bytes.contains("signature = {binders = []} defaults"),
            "{bytes}"
        );
        let members = root
            .get("members")
            .and_then(|members| members.as_list())
            .expect("members");
        assert_eq!(members.len(), 1, "{bytes}");
        let member = members.first().expect("render");
        assert_eq!(
            member.get("name").and_then(|name| name.as_str()),
            Some("render")
        );
        assert_eq!(
            member.get("claim").and_then(|claim| claim.as_str()),
            Some(render.identity().as_str())
        );
        let signature = "signature = {binders = [] receiver = 0u64 typeInfo = {kind = @fn parameters = [{kind = @self}] labels = [=] result = {kind = @declared path = @std.str.Str";
        let own = render.canonical_bytes();
        assert!(own.contains(signature), "{own}");
    }

    /// `V2-TOOL-claim-interface-bound-changes`: the binder `T` carries
    /// `Equatable` in the first tree and `Ordered` in the second.
    #[test]
    fn interface_bound_changes() {
        let (first, second) = pair("V2-TOOL-claim-interface-bound-changes");
        assert_ne!(first.claim("", "Q"), second.claim("", "Q"));
        let bytes = first.record("@app.main", "", "Q").canonical_bytes();
        assert!(
            bytes.contains("signature = {binders = [{name = \"T\" bound = {contract = {path = @std.core.Equatable"),
            "{bytes}"
        );
        let bytes = second.record("@app.main", "", "Q").canonical_bytes();
        assert!(
            bytes.contains("signature = {binders = [{name = \"T\" bound = {contract = {path = @std.core.Ordered"),
            "{bytes}"
        );
    }

    /// `V2-TOOL-claim-interface-member-added`.
    #[test]
    fn interface_member_added() {
        let (first, second) = pair("V2-TOOL-claim-interface-member-added");
        assert_ne!(first.claim("", "P"), second.claim("", "P"));
        assert_eq!(first.claim("P", "render"), second.claim("P", "render"));
    }

    /// `V2-TOOL-claim-interface-associated-added`: the interface's claim
    /// differs, and its `members` lists `Item` and `render` with their claims.
    #[test]
    fn interface_associated_added() {
        let (first, second) = pair("V2-TOOL-claim-interface-associated-added");
        assert_ne!(first.claim("", "P"), second.claim("", "P"));
        let bytes = second.record("@app.main", "", "P").canonical_bytes();
        assert!(
            bytes.contains(&format!(
                "members = [{{name = \"Item\" claim = \"{}\"}} {{name = \"render\" claim = \"{}\"}}]",
                second.claim("P", "Item"),
                second.claim("P", "render")
            )),
            "{bytes}"
        );
        let item = second.record("@app.main", "P", "Item").canonical_bytes();
        assert!(
            item.contains("kind = @associatedType access = @private defaults"),
            "{item}"
        );
    }

    /// `V2-TOOL-claim-interface-default-body-same`: the interface's claim
    /// and both members' claims are equal.
    #[test]
    fn interface_default_body_same() {
        let (first, second) = pair("V2-TOOL-claim-interface-default-body-same");
        assert_eq!(first.claim("", "P"), second.claim("", "P"));
        assert_eq!(first.claim("P", "label"), second.claim("P", "label"));
        assert_eq!(first.claim("P", "render"), second.claim("P", "render"));
    }
    /// `V2-TOOL-claim-type-member-added`.
    #[test]
    fn type_member_added() {
        let (first, second) = pair("V2-TOOL-claim-type-member-added");
        assert_ne!(first.claim("", "User"), second.claim("", "User"));
        assert_eq!(
            first.claim("User", "nameLength"),
            second.claim("User", "nameLength")
        );
    }

    /// `V2-TOOL-claim-type-case-added`: a variant type's signature is its
    /// binders alone, and its `members` lists its cases.
    #[test]
    fn type_case_added() {
        let (first, second) = pair("V2-TOOL-claim-type-case-added");
        assert_ne!(first.claim("", "Shape"), second.claim("", "Shape"));
        assert_eq!(
            first.claim("Shape", "circle"),
            second.claim("Shape", "circle")
        );
        let bytes = second.record("@app.main", "", "Shape").canonical_bytes();
        assert!(
            bytes.contains("kind = @type access = @private representationAccess = @private signature = {binders = []} order = [\"circle\" \"empty\"] defaults"),
            "{bytes}"
        );
        assert!(
            bytes.contains(&format!(
                "members = [{{name = \"circle\" claim = \"{}\"}} {{name = \"empty\" claim = \"{}\"}}]",
                second.claim("Shape", "circle"),
                second.claim("Shape", "empty")
            )),
            "{bytes}"
        );
    }
    /// `V2-TOOL-claim-type-member-signature-changes`.
    #[test]
    fn type_member_signature_changes() {
        let (first, second) = pair("V2-TOOL-claim-type-member-signature-changes");
        assert_ne!(first.claim("", "User"), second.claim("", "User"));
        assert_ne!(
            first.claim("User", "nameLength"),
            second.claim("User", "nameLength")
        );
    }

    /// `V2-TOOL-claim-type-member-body-same`.
    #[test]
    fn type_member_body_same() {
        let (first, second) = pair("V2-TOOL-claim-type-member-body-same");
        assert_eq!(first.claim("", "User"), second.claim("", "User"));
        assert_eq!(
            first.claim("User", "nameLength"),
            second.claim("User", "nameLength")
        );
    }

    /// `V2-TOOL-claim-kind-case`.
    #[test]
    fn kind_case() {
        let checked = Checked::of(&tree("V2-TOOL-claim-kind-case"));
        let circle = checked
            .record("@app.main", "Shape", "circle")
            .canonical_bytes();
        assert!(
            circle.contains(
                "kind = @case access = @private signature = {binders = [] typeInfo = {kind = @record fields = {radius = @f64}}}"
            ),
            "{circle}"
        );
        let empty = checked
            .record("@app.main", "Shape", "empty")
            .canonical_bytes();
        assert!(
            empty.contains(
                "signature = {binders = [] typeInfo = {kind = @tuple arguments = []}}"
            ),
            "{empty}"
        );
    }

    /// `V2-TOOL-claim-kind-case-generic`: each case of `type Lookup(T)` has
    /// its owner's binder, and a field of type `T` is binder 0.
    #[test]
    fn kind_case_generic() {
        let checked = Checked::of(&tree("V2-TOOL-claim-kind-case-generic"));
        let found = checked
            .record("@app.main", "Lookup", "found")
            .canonical_bytes();
        assert!(
            found.contains(
                "kind = @case access = @private signature = {binders = [{name = \"T\"}] typeInfo = {kind = @record fields = {value = {kind = @binder index = 0u64}}}}"
            ),
            "{found}"
        );
        let lookup = checked.record("@app.main", "", "Lookup").canonical_bytes();
        assert!(
            lookup.contains(
                "signature = {binders = [{name = \"T\"}]} order = [\"found\" \"missing\"] defaults"
            ),
            "{lookup}"
        );
        assert!(
            lookup.contains(&format!(
                "members = [{{name = \"found\" claim = \"{}\"}} {{name = \"missing\" claim = \"{}\"}}]",
                checked.claim("Lookup", "found"),
                checked.claim("Lookup", "missing")
            )),
            "{lookup}"
        );
        let missing = checked
            .record("@app.main", "Lookup", "missing")
            .canonical_bytes();
        assert!(
            missing.contains(
                "signature = {binders = [{name = \"T\"}] typeInfo = {kind = @tuple arguments = []}}"
            ),
            "{missing}"
        );
    }
    /// `V2-TOOL-claim-kind-module-value`.
    #[test]
    fn kind_module_value() {
        let checked = Checked::of(&tree("V2-TOOL-claim-kind-module-value"));
        let bytes = checked.record("@app.main", "", "n").canonical_bytes();
        assert!(
            bytes.contains(
                "kind = @value access = @private signature = {binders = [] typeInfo = @i32}"
            ),
            "{bytes}"
        );
    }

    /// `V2-TOOL-claim-kind-test`: a test is described as the procedure
    /// `{kind: @proc parameters: [TestWorld] labels: [:] result: @void
    /// effects: {TestWorld}}`, with no binders, no guards, no defaults.
    #[test]
    fn kind_test() {
        let checked = Checked::of(&tree("V2-TOOL-claim-kind-test"));
        let record = checked.record("@tests.main", "", "t");
        let root = record.document().root();
        assert_eq!(
            root.get("kind").and_then(|kind| kind.as_atom()),
            Some("@test")
        );
        let bytes = record.canonical_bytes();
        assert!(bytes.contains("defaults = [=] guards = []"), "{bytes}");
        let signature = root.get("signature").expect("a signature");
        assert_eq!(
            signature
                .get("binders")
                .and_then(|binders| binders.as_list())
                .map(<[_]>::len),
            Some(0),
            "{bytes}"
        );
        let procedure = signature.get("typeInfo").expect("a type");
        assert_eq!(
            procedure.get("kind").and_then(|kind| kind.as_atom()),
            Some("@proc")
        );
        assert_eq!(
            procedure.get("result").and_then(|result| result.as_atom()),
            Some("@void")
        );
        fn world(node: Option<&vibra_syntax::TypedNode>) -> Vec<String> {
            node.and_then(vibra_syntax::TypedNode::as_list)
                .unwrap_or_default()
                .iter()
                .filter_map(|item| item.get("path").and_then(|path| path.as_atom()))
                .map(str::to_owned)
                .collect()
        }
        assert_eq!(
            world(procedure.get("parameters")),
            ["@std.test.TestWorld"],
            "{bytes}"
        );
        assert_eq!(
            world(
                procedure
                    .get("effects")
                    .and_then(|effects| effects.get("roots"))
            ),
            ["@std.test.TestWorld"],
            "{bytes}"
        );
        // `@std.test.TestWorld` is an interface, so 06 encodes the
        // parameter as an interface type.
        assert_eq!(
            procedure
                .get("parameters")
                .and_then(vibra_syntax::TypedNode::as_list)
                .and_then(<[_]>::first)
                .and_then(|world| world.get("kind"))
                .and_then(|kind| kind.as_atom()),
            Some("@interface"),
            "{bytes}"
        );
        let identities = checked.identities();
        let test = checked
            .declaration("@tests.main", "", "t")
            .identity()
            .as_str();
        assert!(identities.claim(test).is_some(), "{identities:?}");
    }
    /// `V2-TOOL-revision-crlf-differs` and `ATK-identity-crlf-same-claim`:
    /// the revisions differ and every declaration's claim is equal.
    #[test]
    fn atk_identity_crlf_same_claim() {
        let (first, second) = pair("V2-TOOL-revision-crlf-differs");
        assert_ne!(first.revision(), second.revision());
        let (first, second) = (first.identities(), second.identities());
        assert_eq!(first.declarations.len(), 2, "{first:?}");
        assert_eq!(first, second);
    }

    /// No declaration of any claim tree lacks an identity: none has a
    /// checker error, and every module has a canonical form, so every
    /// declaration of every kind has a claim and a witness.
    #[test]
    fn every_declaration_of_the_claim_trees_has_a_claim() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL");
        let mut trees = std::fs::read_dir(&root)
            .expect("the TOOL cases")
            .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
            .filter_map(|name| name.to_str().map(str::to_owned))
            .filter(|name| {
                name.starts_with("V2-TOOL-claim-")
                    || name.starts_with("V2-TOOL-revision-crlf-")
            })
            .collect::<Vec<_>>();
        trees.sort();
        assert_eq!(trees.len(), 59);
        for name in trees {
            let identities = Checked::of(&tree(&name)).identities();
            let lacking = identities
                .declarations
                .iter()
                .filter(|(_, found)| found.claim.is_err() || found.witness.is_err())
                .collect::<Vec<_>>();
            assert!(lacking.is_empty(), "{name}: {lacking:?}");
            assert!(!identities.declarations.is_empty(), "{name}");
        }
    }
    /// Copies the files of `from` under `to`.
    fn copy_tree(from: &Path, to: &Path) {
        let mut pending = vec![PathBuf::new()];
        while let Some(relative) = pending.pop() {
            for entry in std::fs::read_dir(from.join(&relative)).expect("a directory") {
                let entry = entry.expect("an entry");
                let name = relative.join(entry.file_name());
                if entry.file_type().expect("a type").is_dir() {
                    std::fs::create_dir_all(to.join(&name)).expect("a directory");
                    pending.push(name);
                } else {
                    std::fs::copy(entry.path(), to.join(&name)).expect("a copy");
                }
            }
        }
    }

    /// `ATK-identity-path-independent`: one tree captured at two absolute
    /// paths, one with a space and a non-ASCII name, gives equal claims and
    /// an equal revision.
    #[test]
    fn atk_identity_path_independent() {
        let source = tree("V2-TOOL-claim-binding-changes");
        let plain = TempDir::new("claim-path");
        let odd = TempDir::new("claim path");
        let odd_root = odd.join("árbol ü");
        std::fs::create_dir_all(&odd_root).expect("the directory");
        copy_tree(&source, plain.path());
        copy_tree(&source, &odd_root);
        let (first, second) = (Checked::of(plain.path()), Checked::of(&odd_root));
        assert_eq!(first.revision(), second.revision());
        let (first, second) = (first.identities(), second.identities());
        assert_eq!(first.declarations.len(), 2, "{first:?}");
        assert_eq!(first, second);
    }
}

/// The rows of step 24 (`evidence/fix-identity.md`), each on trees the test
/// writes: what a claim holds by the first rule of the step's rulings, "a
/// claim tells apart what a client can tell apart".
mod fix_identity {
    use vibra_workspace::edit::plan::{AtomText, Operation, PostconditionKind};
    use vibra_workspace::edit::{Planned, plan};
    use vibra_workspace::{Discovery, WorkspaceCapture};

    use super::corpus_claims::Checked;
    use crate::support::{LIBRARY, TempDir};

    /// The library tree with `module` as `src/app/main.vib`, checked clean.
    fn tree(label: &str, module: &str) -> (TempDir, Checked) {
        let directory =
            TempDir::project(label, LIBRARY, &[("src/app/main.vib", module)]);
        let checked = Checked::of(directory.path());
        (directory, checked)
    }

    /// The interface of RI-01, with `block` written in it.
    fn source(block: &str) -> String {
        format!(
            "interface Source\n  type Item endtype\n  \
             fn size takes {{value: Self}} returns n: I32 endfn\n{block}endinterface\n"
        )
    }

    /// An `impl` of `Source` for `receiver` that chooses `item`.
    fn block(receiver: &str, item: &str) -> String {
        format!(
            "  impl {receiver}\n    type Item of {item} endtype\n    \
             fn size takes {{value: Self}} returns n: I32 do return 1i32 endfn\n  endimpl\n"
        )
    }

    /// The nine receivers of the review's probe 40: builtins with no
    /// declaration, declared types of the library, and applied types.
    const RECEIVERS: [&str; 9] = [
        "I32",
        "U8",
        "Char",
        "F64",
        "List(I32)",
        "Bool",
        "Str",
        "Bytes",
        "Option(I32)",
    ];

    /// RI-01, `V2-TOOL-fix-identity-impl-receivers`: for each receiver, the
    /// interface's claim with no block, with the block choosing `U8`, and
    /// with it choosing `U16` are three claims: `implementations` holds
    /// every implementation written in the declaration, whatever the
    /// receiver.
    #[test]
    fn ri01_every_implementation_written_in_an_interface_is_in_its_claim() {
        let (_none, none) = tree("ri01-none", &source(""));
        let without = none.claim("", "Source");
        for (at, receiver) in RECEIVERS.iter().enumerate() {
            let (_a, small) =
                tree(&format!("ri01-{at}-u8"), &source(&block(receiver, "U8")));
            let (_b, large) =
                tree(&format!("ri01-{at}-u16"), &source(&block(receiver, "U16")));
            let (small, large) = (small.claim("", "Source"), large.claim("", "Source"));
            assert_ne!(small, large, "{receiver}: the choice");
            assert_ne!(without, small, "{receiver}: the block added");
            assert_ne!(without, large, "{receiver}: the block added");
        }
    }

    /// RI-01, `ATK-fix-identity-impl-choice-plan`: for each receiver, a
    /// plan that changes the choice of the block states a `@claim`
    /// postcondition for the interface, with both sides decided and
    /// different.
    #[test]
    fn ri01_a_plan_that_changes_a_choice_states_the_claim() {
        for (at, receiver) in RECEIVERS.iter().enumerate() {
            let directory = TempDir::project(
                &format!("ri01-plan-{at}"),
                LIBRARY,
                &[("src/app/main.vib", &source(&block(receiver, "U8")))],
            );
            let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
            let operation = Operation::Replace {
                subject: AtomText::parse("@app.main.Source").expect("an atom"),
                text: source(&block(receiver, "U16")).trim_end().to_owned(),
            };
            let proposal = match plan(&capture, &[operation]).expect("an answer") {
                Planned::Plan(proposal) => proposal,
                other => panic!("{receiver}: not a plan: {other:?}"),
            };
            let interface = Checked::of(directory.path()).anchor("", "Source");
            let claims = proposal
                .plan
                .postconditions
                .iter()
                .filter(|postcondition| {
                    postcondition.kind == PostconditionKind::Claim
                        && postcondition.declaration == interface
                })
                .collect::<Vec<_>>();
            let [claim] = claims.as_slice() else {
                panic!("{receiver}: {:?}", proposal.plan.postconditions);
            };
            assert!(
                claim
                    .before
                    .as_deref()
                    .is_some_and(|before| before.starts_with("sha256:"))
                    && claim
                        .after
                        .as_deref()
                        .is_some_and(|after| after.starts_with("sha256:"))
                    && claim.before != claim.after,
                "{receiver}: {claim:?}"
            );
        }
    }

    /// RI-01, the form written in a type, `V2-TOOL-fix-identity-impl-in-type`:
    /// a type's claim holds the implementation written in it, whose choice
    /// changes it; the interface's claim does not hold it.
    #[test]
    fn ri01_a_types_claim_holds_the_implementations_written_in_it() {
        let module = |in_type: &str| {
            format!(
                "type Box of I32\n  visibility @public\n{in_type}endtype\n\n{}",
                source("")
            )
        };
        let nested = |item: &str| block("Source", item);
        let (_a, plain) = tree("ri01-type-plain", &module(""));
        let (_b, small) = tree("ri01-type-u8", &module(&nested("U8")));
        let (_c, large) = tree("ri01-type-u16", &module(&nested("U16")));
        assert_ne!(small.claim("", "Box"), large.claim("", "Box"));
        assert_ne!(plain.claim("", "Box"), small.claim("", "Box"));
        assert_eq!(plain.claim("", "Source"), small.claim("", "Source"));
    }

    /// RI-10, `V2-TOOL-fix-identity-field-order`: a declared type keeps its
    /// declaration order for fields, which fixes rendering and comparison,
    /// so the record's fields reordered give another claim, and the claim
    /// states them in declaration order.
    #[test]
    fn ri10_the_order_of_a_types_fields_is_in_its_claim() {
        let user = |fields: &str| {
            format!("type User of {fields} visibility @public endtype\n")
        };
        let (_a, first) = tree("ri10-fields-a", &user("{name: Str id: I32}"));
        let (_b, second) = tree("ri10-fields-b", &user("{id: I32 name: Str}"));
        assert_ne!(first.claim("", "User"), second.claim("", "User"));
        let bytes = first.record("@app.main", "", "User").canonical_bytes();
        assert!(bytes.contains("order = [\"name\" \"id\"]"), "{bytes}");
        let bytes = second.record("@app.main", "", "User").canonical_bytes();
        assert!(bytes.contains("order = [\"id\" \"name\"]"), "{bytes}");
    }

    /// RI-10, `V2-TOOL-fix-identity-case-order`: the order of the cases
    /// fixes discriminants, rendering, and comparison, so two cases
    /// exchanged give the type another claim, while each case keeps its
    /// own; the fields of a case reordered give the case, and so its owner,
    /// another claim.
    #[test]
    fn ri10_the_order_of_cases_and_of_a_cases_fields_is_in_the_claim() {
        let shape = |cases: &str| format!("type Shape\n{cases}endtype\n");
        let circle = "  case circle {radius: F64}\n";
        let square = "  case square {side: F64 tag: I32}\n";
        let swapped = "  case square {tag: I32 side: F64}\n";
        let (_a, first) = tree("ri10-cases-a", &shape(&format!("{circle}{square}")));
        let (_b, second) = tree("ri10-cases-b", &shape(&format!("{square}{circle}")));
        let (_c, third) = tree("ri10-cases-c", &shape(&format!("{circle}{swapped}")));
        assert_ne!(first.claim("", "Shape"), second.claim("", "Shape"));
        assert_eq!(
            first.claim("Shape", "circle"),
            second.claim("Shape", "circle")
        );
        assert_eq!(
            first.claim("Shape", "square"),
            second.claim("Shape", "square")
        );
        assert_ne!(
            first.claim("Shape", "square"),
            third.claim("Shape", "square")
        );
        assert_ne!(first.claim("", "Shape"), third.claim("", "Shape"));
        let bytes = first.record("@app.main", "", "Shape").canonical_bytes();
        assert!(bytes.contains("order = [\"circle\" \"square\"]"), "{bytes}");
        let bytes = first
            .record("@app.main", "Shape", "square")
            .canonical_bytes();
        assert!(bytes.contains("order = [\"side\" \"tag\"]"), "{bytes}");
    }

    /// The type of RI-11 with the member `scale` written with `default`,
    /// `guard`, and `body`.
    fn boxed(default: &str, guard: &str, body: &str) -> String {
        format!(
            "type Box of {{n: I32}}\n  visibility @public\n  \
             fn scale takes {{self: Self}} labelled {{by: I32 be {default}}} returns r: I32 \
             {guard}visibility @public do return {body} endfn\nendtype\n"
        )
    }

    /// The witness of `name` owned by `owner` in `@app.main`.
    fn witness(checked: &Checked, owner: &str, name: &str) -> Option<String> {
        checked
            .identities()
            .witness(&checked.anchor(owner, name))
            .map(str::to_owned)
    }

    /// RI-11, `V2-TOOL-fix-identity-member-claims`: an owner's claim changes
    /// with every member's claim. A member's default changed (`be 2i32`
    /// against `be 3i32`) and a member's guard changed each change the
    /// member's claim and the owner's; a member's body changed leaves both
    /// claims and changes the owner's witness. The owner's `members` entry
    /// is the member's name and claim identity.
    #[test]
    fn ri11_an_owners_claim_changes_with_every_members_claim() {
        let guard = "requires Ordered.greater(by 0i32) ";
        let other = "requires Ordered.greater(by 1i32) ";
        let (_a, base) = tree("ri11-base", &boxed("2i32", guard, "by"));
        let (_b, default) = tree("ri11-default", &boxed("3i32", guard, "by"));
        let (_c, guarded) = tree("ri11-guard", &boxed("2i32", other, "by"));
        let (_d, body) = tree("ri11-body", &boxed("2i32", guard, "I32.add(by 1i32)"));
        for (changed, what) in [(&default, "default"), (&guarded, "guard")] {
            assert_ne!(
                base.claim("Box", "scale"),
                changed.claim("Box", "scale"),
                "{what}"
            );
            assert_ne!(base.claim("", "Box"), changed.claim("", "Box"), "{what}");
        }
        assert_eq!(base.claim("Box", "scale"), body.claim("Box", "scale"));
        assert_eq!(base.claim("", "Box"), body.claim("", "Box"));
        assert!(witness(&base, "", "Box").is_some());
        assert_ne!(witness(&base, "", "Box"), witness(&body, "", "Box"));
        let bytes = base.record("@app.main", "", "Box").canonical_bytes();
        let entry = format!(
            "members = [{{name = \"scale\" claim = \"{}\"}}]",
            base.claim("Box", "scale")
        );
        assert!(bytes.contains(&entry), "{bytes}");
    }

    /// The corpus pair of `rule`: its tree and its `-changed` tree.
    fn corpus(rule: &str) -> (Checked, Checked) {
        (
            Checked::of(&super::corpus_claims::tree(rule)),
            Checked::of(&super::corpus_claims::tree(&format!("{rule}-changed"))),
        )
    }

    /// The corpus rows of RI-01: an `impl` of `I32` written in an interface
    /// that chooses `U8`, then `U16`, gives the interface two claims; one
    /// written in a type gives the type two claims and the interface one.
    #[test]
    fn ri01_the_corpus_pairs_of_the_implementations_written_in_a_declaration() {
        let (first, second) = corpus("V2-TOOL-fix-identity-impl-receivers");
        assert_ne!(first.claim("", "Source"), second.claim("", "Source"));
        let (first, second) = corpus("V2-TOOL-fix-identity-impl-in-type");
        assert_ne!(first.claim("", "Box"), second.claim("", "Box"));
        assert_eq!(first.claim("", "Source"), second.claim("", "Source"));
    }

    /// The corpus rows of RI-10 and RI-11: the fields of a record reordered
    /// and the cases of a type exchanged each give the type another claim,
    /// each case keeping its own; a member's default changed gives the
    /// member and its owner other claims.
    #[test]
    fn ri10_ri11_the_corpus_pairs_of_order_and_member_claims() {
        let (first, second) = corpus("V2-TOOL-fix-identity-field-order");
        assert_ne!(first.claim("", "User"), second.claim("", "User"));
        let (first, second) = corpus("V2-TOOL-fix-identity-case-order");
        assert_ne!(first.claim("", "Shape"), second.claim("", "Shape"));
        for case in ["circle", "square"] {
            assert_eq!(first.claim("Shape", case), second.claim("Shape", case));
        }
        let (first, second) = corpus("V2-TOOL-fix-identity-member-claims");
        assert_ne!(first.claim("Box", "scale"), second.claim("Box", "scale"));
        assert_ne!(first.claim("", "Box"), second.claim("", "Box"));
    }

    /// Q65: a choice of an `impl` is a declaration, a member of its block
    /// with the block's identity, `.`, and its name. Resolution pairs it
    /// with the interface's associated type once, and the checker's facts
    /// carry that pairing both ways. Each choice has a claim and a witness;
    /// it is no member of its owner, whose claim holds it through the
    /// implementation record.
    #[test]
    fn q65_a_choice_is_a_declaration_paired_with_its_associated_type() {
        let checked = Checked::of(&super::corpus_claims::tree(
            "V2-TOOL-edit-rename-associated-type",
        ));
        let associated = checked.declaration("@app.source", "Source", "Item");
        let mut choices = checked
            .resolution
            .declarations()
            .iter()
            .filter(|declaration| {
                declaration.anchor().kind().as_atom() == "@associatedType"
                    && declaration.implementation().is_some()
            })
            .map(|declaration| declaration.identity().as_str().to_owned())
            .collect::<Vec<_>>();
        choices.sort();
        assert_eq!(choices.len(), 2, "{choices:?}");
        let facts = checked
            .check
            .check()
            .map(vibra_types::CheckResult::facts)
            .expect("the facts");
        for choice in &choices {
            assert!(choice.ends_with(".Item"), "{choice}");
            assert_eq!(
                checked.resolution.chooses(choice),
                Some(associated.identity())
            );
            assert_eq!(
                facts.implemented(choice),
                Some(associated.identity().as_str())
            );
            let identities = checked.identities();
            let found = identities.declarations.get(choice).expect("identities");
            assert!(found.claim.is_ok() && found.witness.is_ok(), "{found:?}");
        }
        let mut implementers = facts.implementers(associated.identity().as_str());
        implementers.sort_unstable();
        assert_eq!(implementers, choices);
        let square = checked
            .record("@app.square", "", "Square")
            .canonical_bytes();
        assert!(!square.contains("members:"), "{square}");
    }
}
