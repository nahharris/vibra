//! The type table: one index for one type, the type an index resolves to,
//! and rule VT1.
//!
//! The vectors are those of `docs/roadmap/v0.0.3/m1/design/descriptors.md`,
//! "Test vectors", written from the type chapter and never from a table an
//! executor made.

use std::collections::BTreeSet;

use vibra_exec::{
    InstKind, MAX_RESOLVED_NODES, MAX_TYPE_DEPTH, MAX_TYPE_PARAMS, Program, RULES,
    ResolveError, TypeForm, TypeHead, TypeInterner, TypeNode, TypeRef, VerifyErrorKind,
    resolve_type, verify,
};
use vibra_ir::{
    EntityRef, FnType, IntentType, NamedTypes, ProcType, Row, Type, TypeId,
};

use super::{block, entry, ret, scalar};

pub(crate) fn entity(path: &str, digit: char) -> EntityRef {
    let seed = format!("sha256:{}", digit.to_string().repeat(64));
    EntityRef::new(path, seed).unwrap()
}

fn declared(path: &str, digit: char, arguments: Vec<Type>) -> Type {
    Type::Declared(TypeId::from(entity(path, digit)), arguments)
}

fn text() -> Type {
    declared("std.str.Str", '1', Vec::new())
}

fn option(of: Type) -> Type {
    declared("std.option.Option", '2', vec![of])
}

fn iter(item: Type) -> Type {
    Type::Interface(
        TypeId::from(entity("std.iter.Iter", '3')),
        Vec::new(),
        NamedTypes::new([("Item".to_owned(), item)]).unwrap(),
    )
}

fn row(path: &str, digit: char) -> Row {
    Row::new([entity(path, digit)]).unwrap()
}

fn intent(effects: Row) -> Type {
    Type::Intent(Box::new(IntentType {
        result: Type::Void,
        effects,
    }))
}

fn record(fields: &[(&str, Type)]) -> Type {
    Type::record(
        fields
            .iter()
            .map(|(name, ty)| ((*name).to_owned(), ty.clone())),
    )
    .unwrap()
}

fn node(form: TypeForm, head: u32, components: &[u32]) -> TypeNode {
    TypeNode {
        form,
        head,
        components: components.iter().copied().map(TypeRef).collect(),
    }
}

/// A program that verifies but for its type table.
pub(crate) fn with_table(nodes: Vec<TypeNode>, heads: Vec<TypeHead>) -> Program {
    entry(1, vec![block(vec![scalar(0, 0)], ret(0))]).with_types(nodes, heads)
}

/// Every type of the identity vectors.
fn vectors() -> Vec<Type> {
    let function = FnType::new(vec![Type::I32], Type::I32);
    let labelled = FnType {
        parameters: vec![Type::U8],
        labels: NamedTypes::new([
            ("to".to_owned(), text()),
            ("from".to_owned(), Type::Char),
        ])
        .unwrap(),
        result: Type::Void,
    };
    vec![
        Type::list(Type::I32),
        Type::list(Type::I64),
        record(&[("a", Type::U8), ("b", text())]),
        option(Type::I32),
        option(Type::U8),
        iter(Type::U8),
        iter(text()),
        Type::function(function),
        Type::function(labelled),
        Type::Proc(Box::new(ProcType {
            parameters: vec![Type::I32],
            labels: NamedTypes::empty(),
            result: Type::I32,
            effects: Row::empty(),
        })),
        intent(row("std.io.Io", '4')),
        intent(row("std.fs.Fs", '5')),
        Type::AtomSingleton("a".to_owned()),
        Type::AtomSingleton("b".to_owned()),
        Type::Tuple(Vec::new()),
        Type::Tuple(vec![Type::Tuple(Vec::new())]),
        Type::Tuple(vec![Type::list(Type::I32), Type::list(Type::I32)]),
        Type::Any,
        Type::Never,
        Type::F64,
        Type::list(Type::Binder(1)),
    ]
}

#[test]
fn a_repeated_type_is_one_index_and_distinct_types_differ() {
    let mut interner = TypeInterner::new();
    let mut index = |ty: &Type| interner.intern(ty).unwrap();

    let list = index(&Type::list(Type::I32));
    assert_eq!(index(&Type::list(Type::I32)), list);
    assert_ne!(index(&Type::list(Type::I64)), list);

    // A record compares its fields as a set.
    let ab = record(&[("a", Type::U8), ("b", text())]);
    let ba = record(&[("b", text()), ("a", Type::U8)]);
    assert_eq!(index(&ab), index(&ba));

    assert_ne!(index(&option(Type::I32)), index(&option(Type::U8)));
    assert_ne!(index(&iter(Type::U8)), index(&iter(text())));

    let function = Type::function(FnType::new(vec![Type::I32], Type::I32));
    let procedure = Type::Proc(Box::new(ProcType {
        parameters: vec![Type::I32],
        labels: NamedTypes::empty(),
        result: Type::I32,
        effects: Row::empty(),
    }));
    assert_ne!(index(&function), index(&procedure));
    assert_ne!(
        index(&intent(row("std.io.Io", '4'))),
        index(&intent(row("std.fs.Fs", '5')))
    );
    // One path under two identities is two types.
    assert_ne!(
        index(&declared("app.T", '6', Vec::new())),
        index(&declared("app.T", '7', Vec::new()))
    );

    let a = Type::AtomSingleton("a".to_owned());
    let b = Type::AtomSingleton("b".to_owned());
    assert_ne!(index(&a), index(&b));
    assert_ne!(index(&a), index(&Type::Atom));

    let unit = Type::Tuple(Vec::new());
    assert_ne!(index(&unit), index(&Type::Tuple(vec![unit.clone()])));

    // Every pair of the vectors: equal types are one index, and no others.
    let types = vectors();
    let indices: Vec<TypeRef> = types.iter().map(&mut index).collect();
    for (left, left_index) in types.iter().zip(&indices) {
        for (right, right_index) in types.iter().zip(&indices) {
            assert_eq!(left == right, left_index == right_index, "{left} {right}");
        }
    }
}

#[test]
fn a_tuple_of_one_list_twice_adds_three_nodes() {
    let mut interner = TypeInterner::new();
    let pair = Type::Tuple(vec![Type::list(Type::I32), Type::list(Type::I32)]);
    assert_eq!(interner.intern(&pair), Ok(TypeRef(2)));
    assert_eq!(
        interner.nodes(),
        [
            node(TypeForm::I32, 0, &[]),
            node(TypeForm::List, 0, &[0]),
            node(TypeForm::Tuple, 2, &[1, 1]),
        ]
    );
    assert!(interner.heads().is_empty());
    assert_eq!(interner.intern(&pair), Ok(TypeRef(2)));
    assert_eq!(interner.nodes().len(), 3);
}

#[test]
fn every_interned_type_resolves_to_the_type_it_came_from() {
    let mut interner = TypeInterner::new();
    let types = vectors();
    let indices: Vec<TypeRef> = types
        .iter()
        .map(|ty| interner.intern(ty).unwrap())
        .collect();
    let (nodes, heads) = interner.finish();
    for (ty, index) in types.iter().zip(&indices) {
        let resolved = resolve_type(*index, |id| nodes.get(id.index()), &heads);
        assert_eq!(resolved.as_ref(), Ok(ty), "{ty}");
    }

    // The table the interner built is a table the verifier takes, and the
    // program resolves through it.
    let program = with_table(nodes, heads);
    assert_eq!(verify(&program), Ok(()), "{program}");
    assert!(program.kinds().contains(&InstKind::Types));
    for (ty, index) in types.iter().zip(&indices) {
        assert_eq!(program.resolve_type(*index).as_ref(), Ok(ty));
    }
    let past = TypeRef(u32::try_from(program.types.len()).unwrap());
    assert_eq!(
        program.resolve_type(past),
        Err(ResolveError::UnknownNode(past))
    );
}

#[test]
fn the_head_rows_stand_once_and_hold_what_names_a_type() {
    let mut interner = TypeInterner::new();
    interner
        .intern(&record(&[("a", Type::U8), ("b", text())]))
        .unwrap();
    interner
        .intern(&record(&[("b", Type::I64), ("a", Type::I64)]))
        .unwrap();
    interner.intern(&option(Type::I32)).unwrap();
    interner.intern(&option(Type::U8)).unwrap();
    assert_eq!(
        interner.heads(),
        [
            TypeHead::Declared {
                entity: entity("std.str.Str", '1'),
                arguments: 0
            },
            TypeHead::Record(vec!["a".to_owned(), "b".to_owned()]),
            TypeHead::Declared {
                entity: entity("std.option.Option", '2'),
                arguments: 1
            },
        ]
    );
    for head in interner.heads() {
        assert!(head.is_canonical(), "{head:?}");
    }
}

#[test]
fn the_interner_builds_no_table_the_verifier_refuses() {
    let mut interner = TypeInterner::new();
    interner.intern(&Type::list(Type::I32)).unwrap();
    let before = interner.nodes().to_vec();

    // `Self` and an association slot have a position only in an activation.
    assert!(interner.intern(&Type::list(Type::SelfType)).is_err());
    let slot = Type::Associated("Item".to_owned());
    assert!(interner.intern(&slot).is_err());
    // A position a frame cannot hold.
    let last = usize::try_from(MAX_TYPE_PARAMS).unwrap() - 1;
    assert!(interner.intern(&Type::Binder(last + 1)).is_err());
    // 65 levels: the limit of the type chapter is 64.
    let mut deep = Type::I32;
    for _ in 0..MAX_TYPE_DEPTH {
        deep = Type::list(deep);
    }
    assert!(interner.intern(&deep).is_err());
    assert!(interner.intern(&Type::Record(NamedTypes::empty())).is_err());
    assert!(
        interner
            .intern(&Type::AtomSingleton("9".to_owned()))
            .is_err()
    );
    assert_eq!(interner.nodes(), before, "a refused type leaves no node");

    // At the limits both are taken.
    assert!(interner.intern(&Type::Binder(last)).is_ok());
    let mut deepest = Type::I32;
    for _ in 1..MAX_TYPE_DEPTH {
        deepest = Type::list(deepest);
    }
    let index = interner.intern(&deepest).unwrap();
    let (nodes, heads) = interner.finish();
    let program = with_table(nodes, heads);
    assert_eq!(verify(&program), Ok(()));
    assert_eq!(program.resolve_type(index), Ok(deepest));
}

/// `I32` under `lists` nested lists.
fn chain(lists: u32) -> Vec<TypeNode> {
    let mut nodes = vec![node(TypeForm::I32, 0, &[])];
    for below in 0..lists {
        nodes.push(node(TypeForm::List, 0, &[below]));
    }
    nodes
}

/// A table and the one violation of VT1 it is refused with, by a name for
/// the vector.
pub(crate) type Refused = (&'static str, Vec<TypeNode>, Vec<TypeHead>, VerifyErrorKind);

/// The rejection vectors of the design, and one for each further violation.
pub(crate) fn refused_tables() -> Vec<Refused> {
    let i32_node = || node(TypeForm::I32, 0, &[]);
    let fields = || TypeHead::Record(vec!["a".to_owned(), "b".to_owned()]);
    let atom = || TypeHead::AtomSingleton("a".to_owned());
    vec![
        (
            "a component past the table",
            vec![i32_node(), node(TypeForm::List, 0, &[5])],
            Vec::new(),
            VerifyErrorKind::UnknownTypeComponent {
                node: TypeRef(1),
                component: TypeRef(5),
            },
        ),
        (
            "a head row past the table",
            vec![node(TypeForm::AtomSingleton, 0, &[])],
            Vec::new(),
            VerifyErrorKind::UnknownTypeHead {
                node: TypeRef(0),
                head: 0,
            },
        ),
        (
            "field names out of canonical order",
            Vec::new(),
            vec![TypeHead::Record(vec!["b".to_owned(), "a".to_owned()])],
            VerifyErrorKind::InvalidTypeHead { head: 0 },
        ),
        (
            "a record without a field",
            Vec::new(),
            vec![atom(), TypeHead::Record(Vec::new())],
            VerifyErrorKind::InvalidTypeHead { head: 1 },
        ),
        (
            "a label named twice",
            Vec::new(),
            vec![TypeHead::Fn {
                positional: 0,
                labels: vec!["x".to_owned(), "x".to_owned()],
            }],
            VerifyErrorKind::InvalidTypeHead { head: 0 },
        ),
        (
            "an atom that is not spelled as one",
            Vec::new(),
            vec![TypeHead::AtomSingleton("9".to_owned())],
            VerifyErrorKind::InvalidTypeHead { head: 0 },
        ),
        (
            "a row out of canonical order",
            Vec::new(),
            vec![TypeHead::Intent {
                effects: vec![entity("std.io.Io", '4'), entity("std.fs.Fs", '5')],
            }],
            VerifyErrorKind::InvalidTypeHead { head: 0 },
        ),
        (
            "two equal head rows",
            Vec::new(),
            vec![atom(), fields(), atom()],
            VerifyErrorKind::DuplicateTypeHead { head: 2, first: 0 },
        ),
        (
            "a node whose component is itself",
            vec![node(TypeForm::List, 0, &[0])],
            Vec::new(),
            VerifyErrorKind::ForwardTypeComponent {
                node: TypeRef(0),
                component: TypeRef(0),
            },
        ),
        (
            "a node whose component follows it",
            vec![node(TypeForm::List, 0, &[1]), i32_node()],
            Vec::new(),
            VerifyErrorKind::ForwardTypeComponent {
                node: TypeRef(0),
                component: TypeRef(1),
            },
        ),
        (
            "a list with two components",
            vec![i32_node(), node(TypeForm::List, 0, &[0, 0])],
            Vec::new(),
            VerifyErrorKind::TypeComponentCount {
                node: TypeRef(1),
                expected: 1,
                found: 2,
            },
        ),
        (
            "a scalar with a component",
            vec![i32_node(), node(TypeForm::U8, 0, &[0])],
            Vec::new(),
            VerifyErrorKind::TypeComponentCount {
                node: TypeRef(1),
                expected: 0,
                found: 1,
            },
        ),
        (
            "a tuple whose head is not its count",
            vec![i32_node(), node(TypeForm::Tuple, 3, &[0])],
            Vec::new(),
            VerifyErrorKind::TypeHeadNumber {
                node: TypeRef(1),
                expected: 1,
                found: 3,
            },
        ),
        (
            "a scalar with a head",
            vec![node(TypeForm::I32, 1, &[])],
            Vec::new(),
            VerifyErrorKind::TypeHeadNumber {
                node: TypeRef(0),
                expected: 0,
                found: 1,
            },
        ),
        (
            "a list with a head",
            vec![i32_node(), node(TypeForm::List, 7, &[0])],
            Vec::new(),
            VerifyErrorKind::TypeHeadNumber {
                node: TypeRef(1),
                expected: 0,
                found: 7,
            },
        ),
        (
            "one head row at two counts",
            vec![
                i32_node(),
                node(TypeForm::Record, 0, &[0, 0]),
                node(TypeForm::Record, 0, &[0]),
            ],
            vec![fields()],
            VerifyErrorKind::TypeHeadMismatch {
                node: TypeRef(2),
                head: 0,
            },
        ),
        (
            "one head row at two forms",
            vec![node(TypeForm::Declared, 0, &[])],
            vec![atom()],
            VerifyErrorKind::TypeHeadMismatch {
                node: TypeRef(0),
                head: 0,
            },
        ),
        (
            "a parameter past the frame bound",
            vec![node(TypeForm::Param, MAX_TYPE_PARAMS, &[])],
            Vec::new(),
            VerifyErrorKind::TypeParamPosition {
                node: TypeRef(0),
                position: MAX_TYPE_PARAMS,
            },
        ),
        (
            "65 levels",
            chain(MAX_TYPE_DEPTH),
            Vec::new(),
            VerifyErrorKind::TypeTooDeep {
                node: TypeRef(MAX_TYPE_DEPTH),
            },
        ),
        (
            "a chain of 65 nested lists",
            chain(MAX_TYPE_DEPTH + 1),
            Vec::new(),
            VerifyErrorKind::TypeTooDeep {
                node: TypeRef(MAX_TYPE_DEPTH),
            },
        ),
        (
            "two equal nodes",
            vec![i32_node(), node(TypeForm::List, 0, &[0]), i32_node()],
            Vec::new(),
            VerifyErrorKind::DuplicateType {
                node: TypeRef(2),
                first: TypeRef(0),
            },
        ),
    ]
}

#[test]
fn the_verifier_refuses_each_rejection_vector_by_its_own_rule() {
    let mut reached = BTreeSet::new();
    for (name, nodes, heads, expected) in refused_tables() {
        let program = with_table(nodes, heads);
        let error = verify(&program).expect_err(name);
        assert_eq!(error.kind, expected, "{name}:\n{program}");
        // The table is no part of a function.
        assert_eq!((error.function, error.block), (None, None), "{name}");
        reached.insert(expected.name());
    }
    let rule = RULES
        .iter()
        .find(|(kind, _)| *kind == InstKind::Types)
        .map(|(_, rejections)| rejections.iter().copied().collect::<BTreeSet<_>>())
        .unwrap();
    assert_eq!(reached, rule);
}

#[test]
fn the_table_is_held_before_any_function() {
    // A table that breaks VT1 in a program whose only function breaks V2 and
    // would need the largest frame state: the table is what is reported.
    for (name, nodes, heads, expected) in refused_tables() {
        let mut program = with_table(nodes, heads);
        program.functions[0].slots = u32::MAX;
        assert_eq!(verify(&program).unwrap_err().kind, expected, "{name}");
        program.functions[0].blocks.clear();
        assert_eq!(verify(&program).unwrap_err().kind, expected, "{name}");
    }
    // Bounds come first: a table with an equal pair and a component past it
    // is refused for the component.
    let program = with_table(
        vec![
            node(TypeForm::I32, 0, &[]),
            node(TypeForm::I32, 0, &[]),
            node(TypeForm::List, 0, &[9]),
        ],
        Vec::new(),
    );
    assert_eq!(
        verify(&program).unwrap_err().kind,
        VerifyErrorKind::UnknownTypeComponent {
            node: TypeRef(2),
            component: TypeRef(9)
        }
    );
}

#[test]
fn the_limits_of_the_table_are_accepted_at_the_bound() {
    // 64 levels, and the last position of a frame.
    let mut nodes = chain(MAX_TYPE_DEPTH - 1);
    nodes.push(node(TypeForm::Param, MAX_TYPE_PARAMS - 1, &[]));
    // A parameter is open, and nests as any other leaf.
    nodes.push(node(TypeForm::List, 0, &[MAX_TYPE_DEPTH]));
    let program = with_table(nodes, Vec::new());
    assert_eq!(verify(&program), Ok(()));
    assert_eq!(MAX_TYPE_DEPTH, u32::try_from(Type::MAX_DEPTH).unwrap());
    assert_eq!(MAX_TYPE_PARAMS, vibra_exec::MAX_SLOTS);
}

#[test]
fn a_form_has_the_code_of_the_design() {
    let names = [
        "i8",
        "i16",
        "i32",
        "i64",
        "u8",
        "u16",
        "u32",
        "u64",
        "f32",
        "f64",
        "char",
        "atom",
        "void",
        "never",
        "any",
        "atomSingleton",
        "list",
        "tuple",
        "record",
        "fn",
        "proc",
        "intent",
        "declared",
        "interface",
        "param",
    ];
    assert_eq!(TypeForm::ALL.len(), names.len());
    for ((code, form), name) in (0_u32..).zip(TypeForm::ALL).zip(names) {
        assert_eq!(form.code(), code);
        assert_eq!(form.name(), name);
        assert_eq!(TypeForm::from_code(code), Some(form));
    }
    assert_eq!(TypeForm::from_code(25), None);
    assert_eq!(TypeForm::from_code(u32::MAX), None);
    let rows: Vec<&str> = TypeForm::ALL
        .into_iter()
        .filter(|form| form.has_head_row())
        .map(TypeForm::name)
        .collect();
    assert_eq!(
        rows,
        [
            "atomSingleton",
            "record",
            "fn",
            "proc",
            "intent",
            "declared",
            "interface"
        ]
    );
}

#[test]
fn resolving_refuses_what_is_no_table() {
    let heads = [TypeHead::Record(vec!["a".to_owned()])];
    let resolve = |nodes: &[TypeNode], index: u32| {
        resolve_type(TypeRef(index), |id| nodes.get(id.index()), &heads)
    };
    // A cycle, which a lookup that was never verified may hold.
    let cycle = [node(TypeForm::List, 0, &[1]), node(TypeForm::List, 0, &[0])];
    assert_eq!(
        resolve(&cycle, 1),
        Err(ResolveError::ForwardComponent {
            node: TypeRef(0),
            component: TypeRef(1)
        })
    );
    assert_eq!(
        resolve(&[node(TypeForm::List, 0, &[0])], 0),
        Err(ResolveError::ForwardComponent {
            node: TypeRef(0),
            component: TypeRef(0)
        })
    );
    assert_eq!(resolve(&[], 0), Err(ResolveError::UnknownNode(TypeRef(0))));
    let wrong = [
        node(TypeForm::I32, 0, &[]),
        node(TypeForm::Record, 0, &[0, 0]),
        node(TypeForm::Record, 4, &[0]),
        node(TypeForm::Tuple, 2, &[0]),
        node(TypeForm::Record, 0, &[0]),
    ];
    assert_eq!(resolve(&wrong, 1), Err(ResolveError::Head(TypeRef(1))));
    assert_eq!(resolve(&wrong, 2), Err(ResolveError::Head(TypeRef(2))));
    assert_eq!(resolve(&wrong, 3), Err(ResolveError::Head(TypeRef(3))));
    assert_eq!(resolve(&wrong, 4), Ok(record(&[("a", Type::I32)])));

    // A table of 40 nodes describes a type of 2^40: it is refused, and no
    // such type is built.
    let mut doubling = vec![node(TypeForm::I32, 0, &[])];
    for below in 0..40 {
        doubling.push(node(TypeForm::Tuple, 2, &[below, below]));
    }
    assert_eq!(verify(&with_table(doubling.clone(), Vec::new())), Ok(()));
    let refused = resolve(&doubling, 40).unwrap_err();
    assert!(matches!(refused, ResolveError::TooLarge(_)), "{refused}");
    const { assert!(MAX_RESOLVED_NODES < 1 << 40) };
    assert!(resolve(&doubling, 10).is_ok());
}
