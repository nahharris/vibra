//! The expression root: the function of an `interpret` case, run by an
//! executor other than the interpreter and observed as `@value.v2`.
//!
//! Every such executor says what the run did in one frame
//! ([`vibra_host::root_data::Frame`]): the stepper makes its own here
//! ([`stepper_frame`]), and the linked process writes one, which
//! [`crate::differential::run_native_root`] reads. [`frame_observation`] is
//! the one reading of a frame, whoever made it.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation". The root is the checked program of the case, the one the
//! interpreter runs. It lowers and verifies as any program, and Nexus hands
//! its result cell back ([`vibra_nexus::entry::Root`]). A stored value carries
//! no nominal identity, so the result is read in two steps:
//!
//! 1. [`vibra_nexus::tree::walk`] gives the structural tree of the cell, which
//!    says what the store holds; and
//! 2. a [`Rendering`] converts the tree at the checked result type of the root
//!    to the neutral value, and writes the `@value.v2` document with the
//!    encoder the interpreter uses.
//!
//! The types a [`Rendering`] converts are decided before anything runs, so a
//! root of another type is unavailable whole, by the name of its type, and no
//! value is ever guessed. A tree that does not fit its type is a failure of
//! the harness and no observation, and so is a result of more nodes than a
//! frame holds ([`NODE_LIMIT`]), which is no error of the language.
//!
//! The root has no host: it is given one that refuses every request.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_exec::{FuncId, TypeForm, TypeHead, TypeNode, TypeRef, verified};
use vibra_host::root_data::{
    Frame, FrameDiagnostic, FrameFailure, NoHost, RootCounters, RootEnding, RootKind,
    TestEnding, TestInput, TestReport, TestTable,
};
use vibra_interp::MemoryBudget;
use vibra_ir::arena::tree::TypeRow;
use vibra_ir::arena::{class, kind};
use vibra_ir::external::{FloatType, IntegerType};
use vibra_ir::{
    CheckedModuleSet, CheckedProgram, Library, ObservedValue, Trap, Type, TypeBody,
    Value,
};
use vibra_lower::{LowerError, Refusal, lower_root};
use vibra_nexus::Context;
use vibra_nexus::entry::{Root, Rooted};
use vibra_nexus::tree::{NODE_LIMIT, Node, Tree, WalkError, walk};
use vibra_nexus_eval::Evaluator;

use crate::differential::{Observation, Turns};
use crate::interpret::check_verdict;
use crate::manifest::Verdict;

/// Why a root has no observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootError {
    /// A representation limit prevented lowering the checked program.
    BuildLimit(String),
    /// The lowering refused the program; the refusal names the form. The root
    /// is unavailable.
    Refused(Refusal),
    /// A type no [`Rendering`] converts yet. Of the checked result type of
    /// the root, it is found before anything runs. Of the type an interface
    /// value of the result holds, it is found when the result is converted,
    /// since only the value names it. Either way the root is unavailable.
    NotObserved(Type),
    /// A well-typed tree holds a sealed value with no canonical encoding.
    UnsupportedValue,
    /// A test of a test table is unavailable by the check of its selection,
    /// which the text names: the case is unavailable whole, and nothing of it
    /// ran.
    Unavailable(String),
    /// The result has more nodes than a frame holds ([`NODE_LIMIT`]): a
    /// failure of the harness and no error of the language.
    Limit,
    /// The frame of the run is not one of this root, or says what no run of
    /// an expression root does; the text says what.
    Frame(String),
    /// The tree of the result does not fit the checked result type: a failure
    /// of the harness.
    Misfit {
        /// The checked result type.
        expected: Type,
        /// What the store held instead.
        found: String,
    },
    /// The lowering accepted the program and what it produced cannot be
    /// stepped, or the run left the store in a state it must not: a defect of
    /// the toolchain, which the text describes.
    Defect(String),
}

impl RootError {
    /// Whether the executor has no observation of the root and is not at
    /// fault: the lowering refused it or a test of it is unavailable, before
    /// any of it ran, or a type of its result is not converted yet. The answer
    /// is unavailable, and every other is a failure.
    #[must_use]
    pub const fn is_unavailable(&self) -> bool {
        matches!(
            self,
            Self::Refused(_) | Self::NotObserved(_) | Self::Unavailable(_)
        )
    }
}

impl fmt::Display for RootError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(formatter),
            Self::UnsupportedValue => formatter.write_str("the value has no encoding"),
            Self::NotObserved(ty) => {
                write!(formatter, "not observed: a result of type {ty}")
            }
            Self::Unavailable(reason) => formatter.write_str(reason),
            Self::Limit => write!(
                formatter,
                "the result has more than {NODE_LIMIT} nodes, which no frame holds"
            ),
            Self::Frame(reason) => {
                write!(formatter, "the frame is not the root's: {reason}")
            }
            Self::Misfit { expected, found } => write!(
                formatter,
                "the result does not fit its checked type: expected a value of \
                 {expected}, and the store holds {found}"
            ),
            Self::BuildLimit(reason) | Self::Defect(reason) => {
                formatter.write_str(reason)
            }
        }
    }
}

impl std::error::Error for RootError {}

/// How a tree is read at one checked type.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    /// Only the kind crosses the harness boundary.
    Opaque(u8),
    /// A scalar of an integer type: an `I32` cell holding the value sign- or
    /// zero-extended for a type of at most 32 bits, an `I64` cell for one of 64.
    Integer(IntegerType),
    /// A scalar of a float type: an `F32` cell holding the IEEE bits in its
    /// low 32 bits, or an `F64` cell holding its 64 bits.
    Float(FloatType),
    /// A `Char`: an `I32` cell holding its Unicode scalar value.
    Char,
    /// The scalar zero.
    Void,
    /// A scalar of the 32-bit slot: the index of the case, whose names these
    /// are in declared order.
    Bool(Vec<String>),
    Variant(Vec<vibra_ir::Case>),
    List(Type),
    /// An object of the kind `LIST` whose cells are the entries in key
    /// order, each a `TUPLE` of the key and the value: the `List({K V})` a
    /// `Dict(K V)` is held as.
    Dict(Type, Type),
    Wrapper(Type),
    Atom,
    /// Text of the kind `STR`.
    Str,
    Bytes,
    /// An object of the kind `TUPLE` with one cell for each component, in
    /// order: a structural tuple or a declared one.
    Tuple(Vec<Type>),
    /// An object of the kind `RECORD` with one cell for each field, in the
    /// order the store keeps them: the canonical order of the names for a
    /// structural record, and the order of its declaration for a declared one.
    Record(Vec<(String, Type)>),
    /// An object of the kind `INTERFACE` with two cells: the held value, and
    /// the descriptor leaf of its type. The held type is the node the leaf
    /// names, so it is known only where the value is.
    Interface,
}

/// Adds to `shapes` how a tree is read at `root` and at every type a value
/// of it holds by its type.
///
/// # Errors
///
/// [`RootError::NotObserved`], of `root`, if any of them lacks a rendering.
fn index(
    set: &CheckedModuleSet,
    root: &Type,
    shapes: &mut HashMap<Type, Shape>,
) -> Result<(), RootError> {
    // Index closed types once. A list can refer back to a variant
    // already visited, even though the stored result is finite.
    let mut pending = vec![root.clone()];
    while let Some(ty) = pending.pop() {
        if shapes.contains_key(&ty) {
            continue;
        }
        let unsupported = || RootError::NotObserved(root.clone());
        ty.check_depth().map_err(|_| unsupported())?;
        let shape = match &ty {
            Type::I8 => Shape::Integer(IntegerType::I8),
            Type::I16 => Shape::Integer(IntegerType::I16),
            Type::I32 => Shape::Integer(IntegerType::I32),
            Type::I64 => Shape::Integer(IntegerType::I64),
            Type::U8 => Shape::Integer(IntegerType::U8),
            Type::U16 => Shape::Integer(IntegerType::U16),
            Type::U32 => Shape::Integer(IntegerType::U32),
            Type::U64 => Shape::Integer(IntegerType::U64),
            Type::F32 => Shape::Float(FloatType::F32),
            Type::F64 => Shape::Float(FloatType::F64),
            Type::Char => Shape::Char,
            Type::Void => Shape::Void,
            Type::Atom | Type::AtomSingleton(_) => Shape::Atom,
            Type::Fn(_) | Type::Proc(_) => Shape::Opaque(kind::FUNCTION),
            Type::Intent(_) => Shape::Opaque(kind::PLAN),
            Type::Interface(id, ..)
                if set.interfaces().get(id).is_some_and(|interface| {
                    interface.members().iter().any(|member| {
                        matches!(member.signature.type_info(), Type::Proc(_))
                    })
                }) =>
            {
                Shape::Opaque(kind::GRANT)
            }
            Type::Any | Type::Interface(..) => Shape::Interface,
            Type::List(element) => {
                pending.push(element.as_ref().clone());
                Shape::List(element.as_ref().clone())
            }
            Type::Declared(id, args) => match set.library().library_of(id) {
                Some(Library::Str) => Shape::Str,
                Some(Library::Bytes) => Shape::Bytes,
                Some(Library::Dict) => {
                    let [key, value] = args.as_slice() else {
                        return Err(unsupported());
                    };
                    pending.extend([key.clone(), value.clone()]);
                    Shape::Dict(key.clone(), value.clone())
                }
                Some(Library::Bool) => {
                    Shape::Bool(bool_cases(set, &ty).ok_or_else(unsupported)?)
                }
                _ => {
                    let definition =
                        set.types().definition(id).ok_or_else(unsupported)?;
                    // A value of a type with an invariant is its
                    // representation: a bare `where` was proved where it was
                    // built, and a `where … else` value exists only where its
                    // predicate held.
                    if args.len() != definition.parameters().len() {
                        return Err(unsupported());
                    }
                    match definition.body() {
                        TypeBody::Variant(cases) => {
                            let mut cases = cases.clone();
                            for case in &mut cases {
                                for (_, field) in &mut case.fields {
                                    *field = field.instantiate(args);
                                    pending.push(field.clone());
                                }
                            }
                            Shape::Variant(cases)
                        }
                        TypeBody::Tuple(types) => {
                            let types: Vec<Type> =
                                types.iter().map(|ty| ty.instantiate(args)).collect();
                            pending.extend(types.iter().cloned());
                            Shape::Tuple(types)
                        }
                        TypeBody::Record(fields) => {
                            let fields: Vec<(String, Type)> = fields
                                .iter()
                                .map(|(name, ty)| (name.clone(), ty.instantiate(args)))
                                .collect();
                            pending.extend(fields.iter().map(|(_, ty)| ty.clone()));
                            Shape::Record(fields)
                        }
                        TypeBody::Wrapper(inner) => {
                            let inner = inner.instantiate(args);
                            pending.push(inner.clone());
                            Shape::Wrapper(inner)
                        }
                    }
                }
            },
            Type::Tuple(types) => {
                pending.extend(types.iter().cloned());
                Shape::Tuple(types.clone())
            }
            Type::Record(fields) => {
                pending.extend(fields.entries().iter().map(|(_, ty)| ty.clone()));
                Shape::Record(fields.entries().to_vec())
            }
            _ => return Err(unsupported()),
        };
        shapes.insert(ty, shape);
    }
    Ok(())
}

/// The conversion of a structural tree at one checked type, which is closed
/// and fixed before the value exists.
#[derive(Clone, Debug)]
pub struct Rendering<'s> {
    set: &'s CheckedModuleSet,
    origin: Option<&'s vibra_ir::SourceOrigin>,
    value_type: Type,
    shapes: HashMap<Type, Shape>,
    /// The type table of the lowered program whose results are converted,
    /// and its head rows: what a descriptor leaf of a tree names a node of.
    /// Empty until [`Rendering::over`].
    types: Vec<TypeNode>,
    heads: Vec<TypeHead>,
}

impl<'s> Rendering<'s> {
    /// The conversion at `value_type`, whose declared types are those of
    /// `set`.
    ///
    /// # Errors
    ///
    /// [`RootError::NotObserved`] if any reachable field type lacks a rendering.
    pub fn at(set: &'s CheckedModuleSet, value_type: &Type) -> Result<Self, RootError> {
        let mut shapes = HashMap::new();
        index(set, value_type, &mut shapes)?;
        Ok(Self {
            set,
            origin: None,
            value_type: value_type.clone(),
            shapes,
            types: Vec::new(),
            heads: Vec::new(),
        })
    }

    /// This conversion, of the results of `lowered`: a descriptor leaf of a
    /// tree names a node of the type table of `lowered`.
    #[must_use]
    pub fn over(mut self, lowered: &vibra_exec::Program) -> Self {
        self.types.clone_from(&lowered.types);
        self.heads.clone_from(&lowered.type_heads);
        self
    }

    /// The type each descriptor leaf of `tree` names, in the order of the
    /// nodes of `tree`, by the table of the program this conversion is
    /// [over](Rendering::over) and the nodes `rows` its frame carries.
    ///
    /// # Errors
    ///
    /// As [`leaves`].
    pub fn leaves(
        &self,
        tree: &Tree,
        rows: &[TypeRow],
    ) -> Result<Vec<(u32, Type)>, RootError> {
        leaves(tree, &self.types, &self.heads, rows)
    }

    /// The conversion at the result type of the entry of `program`.
    ///
    /// # Errors
    ///
    /// As [`Rendering::at`], and [`RootError::Defect`] for an entry that is no
    /// function with a result.
    pub fn of_entry(program: &'s CheckedProgram) -> Result<Self, RootError> {
        let mut rendering = Self::at(program.module_set(), result_type(program)?)?;
        rendering.origin = program
            .module_set()
            .functions()
            .get(program.entry())
            .map(|root| &root.origin);
        Ok(rendering)
    }

    /// The type the conversion is at.
    #[must_use]
    pub const fn value_type(&self) -> &Type {
        &self.value_type
    }

    /// The neutral value `tree` is at the type of this conversion.
    ///
    /// # Errors
    ///
    /// [`RootError::UnsupportedValue`] for a sealed leaf of the right kind,
    /// [`RootError::Misfit`] for a tree that is no value of the type. A
    /// descriptor leaf is a value of no type: only an interface node holds
    /// one, as its second cell, and the node is converted at the type the
    /// leaf names. As [`leaves`] for a leaf that names no closed type of the
    /// table this conversion is [over](Rendering::over), and
    /// [`RootError::NotObserved`], of the held type, for an interface value
    /// that holds a value of a type that is not converted: the held type is
    /// known only where the value is. `rows` are the nodes the frame of
    /// `tree` carries: the types its context interned.
    pub fn value(&self, tree: &Tree, rows: &[TypeRow]) -> Result<Value, RootError> {
        enum Read<'a> {
            At(usize, &'a Type),
            /// The held value is read: the interface value of this held type.
            Interface(&'a Type),
            Variant(&'a vibra_ir::Case),
            List(usize),
            Dict(usize),
            Wrapper,
            Tuple(usize),
            Record(&'a [(String, Type)]),
        }
        // The type each leaf names, and how a tree is read at it: a held
        // type is a type of the table and of no declaration of the result.
        let held: HashMap<u32, Type> = self.leaves(tree, rows)?.into_iter().collect();
        let mut held_shapes = HashMap::new();
        for ty in held.values() {
            index(self.set, ty, &mut held_shapes)?;
        }
        let mut pending = vec![Read::At(Tree::ROOT, &self.value_type)];
        let mut values = Vec::new();
        let mut sealed = false;
        while let Some(task) = pending.pop() {
            let (place, ty) = match task {
                Read::At(place, ty) => (place, ty),
                // Still check every sibling against its descriptor. Once a
                // sealed leaf is found no enclosing value can be built.
                _ if sealed => continue,
                Read::Variant(case) => {
                    let start = values.len() - case.fields.len();
                    let fields = case
                        .fields
                        .iter()
                        .zip(values.drain(start..))
                        .map(|((name, _), value)| (name.clone(), value))
                        .collect();
                    values.push(Value::Variant {
                        case: case.name.clone(),
                        fields,
                    });
                    continue;
                }
                Read::Interface(held_type) => {
                    let held = values
                        .pop()
                        .ok_or_else(|| RootError::Defect("empty interface".into()))?;
                    values.push(Value::Interface {
                        held_type: held_type.clone(),
                        held: Box::new(held),
                    });
                    continue;
                }
                Read::Wrapper => {
                    let inner = values
                        .pop()
                        .ok_or_else(|| RootError::Defect("empty wrapper".into()))?;
                    values.push(Value::Wrapper(Box::new(inner)));
                    continue;
                }
                Read::List(count) => {
                    let items = values.split_off(values.len() - count);
                    values.push(Value::List(items));
                    continue;
                }
                Read::Tuple(count) => {
                    let items = values.split_off(values.len() - count);
                    values.push(Value::Tuple(items));
                    continue;
                }
                Read::Dict(count) => {
                    let mut items =
                        values.split_off(values.len() - 2 * count).into_iter();
                    let mut entries = Vec::with_capacity(count);
                    while let (Some(key), Some(value)) = (items.next(), items.next()) {
                        entries.push((key, value));
                    }
                    values.push(Value::Dict(entries));
                    continue;
                }
                Read::Record(fields) => {
                    let start = values.len() - fields.len();
                    let fields = fields
                        .iter()
                        .zip(values.drain(start..))
                        .map(|((name, _), value)| (name.clone(), value))
                        .collect();
                    values.push(Value::Record(fields));
                    continue;
                }
            };
            let node = tree.node(place);
            let misfit = || RootError::Misfit {
                expected: ty.clone(),
                found: node.map_or_else(|| "nothing".to_owned(), described),
            };
            let small = |limit: u64| match node {
                Some(Node::Scalar { class, bits })
                    if *class == class::I32 && *bits <= limit =>
                {
                    Some(*bits)
                }
                _ => None,
            };
            let shape = self.shapes.get(ty).or_else(|| held_shapes.get(ty));
            let value = match shape.ok_or_else(misfit)? {
                Shape::Opaque(expected) => {
                    if !matches!(node, Some(Node::Opaque { kind }) if kind == expected)
                    {
                        return Err(misfit());
                    }
                    sealed = true;
                    continue;
                }
                Shape::Interface => {
                    let Some(Node::Object {
                        kind: kind::INTERFACE,
                        variant: 0,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    if cells.len() != 2 {
                        return Err(misfit());
                    }
                    let Some(Node::Type { index }) = tree.node(cells.start + 1) else {
                        return Err(misfit());
                    };
                    let held_type = held.get(index).ok_or_else(misfit)?;
                    pending.push(Read::Interface(held_type));
                    pending.push(Read::At(cells.start, held_type));
                    continue;
                }
                Shape::Variant(cases) => {
                    let Some(Node::Object {
                        kind: kind::VARIANT,
                        variant,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    let case = cases
                        .get(*variant as usize)
                        .filter(|case| case.fields.len() == cells.len())
                        .ok_or_else(misfit)?;
                    pending.push(Read::Variant(case));
                    pending.extend(
                        cells
                            .clone()
                            .zip(&case.fields)
                            .rev()
                            .map(|(index, (_, field))| Read::At(index, field)),
                    );
                    continue;
                }
                Shape::Atom => match node {
                    Some(Node::Text {
                        kind: kind::ATOM,
                        text,
                    }) if !matches!(ty, Type::AtomSingleton(name) if name != text) => {
                        Some(Value::Atom(text.clone()))
                    }
                    _ => None,
                },
                Shape::Wrapper(inner) => {
                    let Some(Node::Object {
                        kind: kind::WRAPPER,
                        variant: 0,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    if cells.len() != 1 {
                        return Err(misfit());
                    }
                    pending.push(Read::Wrapper);
                    pending.push(Read::At(cells.start, inner));
                    continue;
                }
                Shape::List(element) => {
                    let Some(Node::Object {
                        kind: kind::LIST,
                        variant: 0,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    pending.push(Read::List(cells.len()));
                    pending.extend(
                        cells.clone().rev().map(|index| Read::At(index, element)),
                    );
                    continue;
                }
                Shape::Dict(key, value) => {
                    let Some(Node::Object {
                        kind: kind::LIST,
                        variant: 0,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    pending.push(Read::Dict(cells.len()));
                    // Each entry is read as the tuple of its key and value.
                    for entry in cells.clone().rev() {
                        let Some(Node::Object {
                            kind: kind::TUPLE,
                            variant: 0,
                            cells: pair,
                        }) = tree.node(entry)
                        else {
                            return Err(misfit());
                        };
                        if pair.len() != 2 {
                            return Err(misfit());
                        }
                        pending.push(Read::At(pair.start + 1, value));
                        pending.push(Read::At(pair.start, key));
                    }
                    continue;
                }
                Shape::Integer(integer) => match node {
                    Some(Node::Scalar { class, bits }) => {
                        integer_value(*integer, *class, *bits)
                    }
                    _ => None,
                },
                Shape::Float(float) => match (float, node) {
                    (FloatType::F32, Some(Node::Scalar { class, bits }))
                        if *class == class::F32 =>
                    {
                        u32::try_from(*bits).ok().map(Value::F32)
                    }
                    (FloatType::F64, Some(Node::Scalar { class, bits }))
                        if *class == class::F64 =>
                    {
                        Some(Value::F64(*bits))
                    }
                    _ => None,
                },
                // A product is an object of its kind with one cell for each
                // component, in the order the store keeps them.
                Shape::Tuple(types) => {
                    let Some(Node::Object {
                        kind: kind::TUPLE,
                        variant: 0,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    if cells.len() != types.len() {
                        return Err(misfit());
                    }
                    pending.push(Read::Tuple(types.len()));
                    pending.extend(
                        cells
                            .clone()
                            .zip(types)
                            .rev()
                            .map(|(index, ty)| Read::At(index, ty)),
                    );
                    continue;
                }
                Shape::Record(fields) => {
                    let Some(Node::Object {
                        kind: kind::RECORD,
                        variant: 0,
                        cells,
                    }) = node
                    else {
                        return Err(misfit());
                    };
                    if cells.len() != fields.len() {
                        return Err(misfit());
                    }
                    pending.push(Read::Record(fields));
                    pending.extend(
                        cells
                            .clone()
                            .zip(fields)
                            .rev()
                            .map(|(index, (_, ty))| Read::At(index, ty)),
                    );
                    continue;
                }
                Shape::Void => small(0).map(|_| Value::Void),
                Shape::Char => small(u64::from(u32::MAX))
                    .and_then(|bits| char::from_u32(u32::try_from(bits).ok()?))
                    .map(Value::Char),
                Shape::Bool(cases) => small(u64::from(u32::MAX))
                    .and_then(|index| cases.get(usize::try_from(index).ok()?))
                    .map(|case| Value::Variant {
                        case: case.clone(),
                        fields: Vec::new(),
                    }),
                Shape::Bytes => match node {
                    Some(Node::Bytes { kind, bytes }) if *kind == kind::BYTES => {
                        Some(Value::Bytes(bytes.clone()))
                    }
                    _ => None,
                },
                Shape::Str => match node {
                    Some(Node::Text { kind, text }) if *kind == kind::STR => {
                        Some(Value::Str(text.clone()))
                    }
                    _ => None,
                },
            };
            values.push(value.ok_or_else(misfit)?);
        }
        if sealed {
            return Err(RootError::UnsupportedValue);
        }
        values
            .pop()
            .ok_or_else(|| RootError::Defect("empty rendering".into()))
    }

    /// The canonical bytes of the `@value.v2` document of `tree` at the type
    /// of this conversion, written by the encoder the interpreter uses, with
    /// the nodes `rows` the frame of `tree` carries.
    ///
    /// # Errors
    ///
    /// As [`Rendering::value`].
    pub fn document(&self, tree: &Tree, rows: &[TypeRow]) -> Result<String, RootError> {
        let value = self.value(tree, rows)?;
        ObservedValue::new(self.value_type.clone(), value)
            .encode(self.set.types())
            .map_err(|error| RootError::Misfit {
                expected: self.value_type.clone(),
                found: error.to_string(),
            })
    }
}

/// The checked result type of the entry of `program`, the root of an
/// expression.
///
/// # Errors
///
/// [`RootError::Defect`] for an entry that is no function with a result.
pub fn result_type(program: &CheckedProgram) -> Result<&Type, RootError> {
    let signature = program
        .module_set()
        .functions()
        .get(program.entry())
        .map(|function| function.signature.type_info());
    match signature {
        Some(Type::Fn(signature)) => Ok(&signature.result),
        _ => Err(RootError::Defect(
            "the root is no function with a result".to_owned(),
        )),
    }
}

/// The names of the cases of the type playing `@bool`, in declared order, when
/// none of them has a field.
fn bool_cases(set: &CheckedModuleSet, ty: &Type) -> Option<Vec<String>> {
    let Type::Declared(id, _) = ty else {
        return None;
    };
    let TypeBody::Variant(cases) = set.types().definition(id)?.body() else {
        return None;
    };
    cases
        .iter()
        .map(|case| case.fields.is_empty().then(|| case.name.clone()))
        .collect()
}

/// The value of `integer` a scalar of `class` holding `bits` is, or `None` when
/// the scalar is no value of the type: another class, or bits that are not
/// the value extended as the type's layout says.
fn integer_value(integer: IntegerType, class: u8, bits: u64) -> Option<Value> {
    let wide = integer.bits() == 64;
    let exact = match (wide, integer.is_signed()) {
        (true, true) if class == class::I64 => i128::from(bits.cast_signed()),
        (true, false) if class == class::I64 => i128::from(bits),
        (false, true) if class == class::I32 => {
            i128::from(u32::try_from(bits).ok()?.cast_signed())
        }
        (false, false) if class == class::I32 => i128::from(u32::try_from(bits).ok()?),
        _ => return None,
    };
    Some(match integer {
        IntegerType::I8 => Value::I8(i8::try_from(exact).ok()?),
        IntegerType::I16 => Value::I16(i16::try_from(exact).ok()?),
        IntegerType::I32 => Value::I32(i32::try_from(exact).ok()?),
        IntegerType::I64 => Value::I64(i64::try_from(exact).ok()?),
        IntegerType::U8 => Value::U8(u8::try_from(exact).ok()?),
        IntegerType::U16 => Value::U16(u16::try_from(exact).ok()?),
        IntegerType::U32 => Value::U32(u32::try_from(exact).ok()?),
        IntegerType::U64 => Value::U64(u64::try_from(exact).ok()?),
    })
}

/// What a node is, for a person: its layout, and no more of its content than
/// tells it from another.
fn described(node: &Node) -> String {
    match node {
        Node::Scalar { class, bits } => {
            format!("a scalar of class {class} with the bits {bits:#x}")
        }
        Node::Object {
            kind,
            variant,
            cells,
        } => format!(
            "an object of kind {kind}, variant {variant}, with {} cells",
            cells.len()
        ),
        Node::Text { kind, text } => {
            format!("text of kind {kind} of {} scalars", text.chars().count())
        }
        Node::Bytes { kind, bytes } => {
            format!("bytes of kind {kind}, {} of them", bytes.len())
        }
        Node::Opaque { kind } => format!("a sealed value of kind {kind}"),
        Node::Type { index } => format!("the descriptor of the type {index}"),
    }
}

/// The type each descriptor leaf of `tree` names, in the order of the nodes
/// of `tree`. The node of an index is the one `types` holds there, the type
/// table of the program that ran, or the one of `rows` with that index: a
/// node the context of the run interned, which the frame carries. Every node
/// resolves with the head rows `heads`: an instantiation makes no head.
///
/// # Errors
///
/// [`RootError::Frame`] for rows that are not what a run over `types`
/// leaves: a row at an index of the program, out of index order, of no form,
/// that names a node neither the program nor an earlier row holds, that is
/// a node the program or an earlier row already holds, or that no leaf
/// reaches. And for a leaf whose index neither holds, whose node is open, or
/// whose node does not resolve: the frame of another program, or of a
/// runtime that wrote a descriptor it never checked.
pub fn leaves(
    tree: &Tree,
    types: &[TypeNode],
    heads: &[TypeHead],
    rows: &[TypeRow],
) -> Result<Vec<(u32, Type)>, RootError> {
    let refused = |row: &TypeRow, why: &str| {
        RootError::Frame(format!("the type node {} of the frame {why}", row.index))
    };
    let mut held: HashSet<&TypeNode> = types.iter().collect();
    let mut interned: Vec<(TypeRef, TypeNode)> = Vec::with_capacity(rows.len());
    for row in rows {
        let id = TypeRef(row.index);
        if id.index() < types.len() {
            return Err(refused(row, "has an index of the program"));
        }
        if interned.last().is_some_and(|(last, _)| *last >= id) {
            return Err(refused(row, "is out of index order"));
        }
        let Some(form) = TypeForm::from_code(row.form) else {
            return Err(refused(row, "has no form"));
        };
        let known = |below: &u32| {
            let below = TypeRef(*below);
            below.index() < types.len()
                || interned.binary_search_by_key(&below, |(at, _)| *at).is_ok()
        };
        if !row.components.iter().all(known) {
            return Err(refused(
                row,
                "names a node neither it nor the program holds",
            ));
        }
        let node = TypeNode {
            form,
            head: row.head,
            components: row.components.iter().copied().map(TypeRef).collect(),
        };
        if held.contains(&node) || interned.iter().any(|(_, other)| *other == node) {
            return Err(refused(row, "is a node already held"));
        }
        interned.push((id, node));
    }
    held.clear();
    let lookup = |id: TypeRef| {
        types.get(id.index()).or_else(|| {
            interned
                .binary_search_by_key(&id, |(at, _)| *at)
                .ok()
                .and_then(|place| interned.get(place))
                .map(|(_, node)| node)
        })
    };
    let mut found = Vec::new();
    let mut reached: BTreeSet<TypeRef> = BTreeSet::new();
    for node in tree.nodes() {
        let Node::Type { index } = node else {
            continue;
        };
        let id = TypeRef(*index);
        if lookup(id).is_none() {
            return Err(RootError::Frame(format!(
                "a leaf names the type {index}, and the program holds {} types and the frame {} more",
                types.len(),
                rows.len()
            )));
        }
        let ty = vibra_exec::resolve_type(id, lookup, heads).map_err(|error| {
            RootError::Frame(format!(
                "a leaf names the type {index}, which does not resolve: {error:?}"
            ))
        })?;
        if !ty.is_closed() {
            return Err(RootError::Frame(format!(
                "a leaf names the type {index}, which is open"
            )));
        }
        let mut pending = vec![id];
        while let Some(next) = pending.pop() {
            if next.index() >= types.len() && reached.insert(next) {
                pending
                    .extend(lookup(next).into_iter().flat_map(|node| &node.components));
            }
        }
        found.push((*index, ty));
    }
    if let Some(row) = rows
        .iter()
        .find(|row| !reached.contains(&TypeRef(row.index)))
    {
        return Err(refused(row, "is reached by no leaf"));
    }
    Ok(found)
}
/// Holds node `index` of the type table of `lowered` to `expected`, the
/// checked result type of the root `lowered` was lowered from: the node
/// resolves, and to that type.
///
/// # Errors
///
/// [`RootError::Defect`] otherwise: the table is not the program's.
pub fn held_to(
    lowered: &vibra_exec::Program,
    index: TypeRef,
    expected: &Type,
) -> Result<(), RootError> {
    match lowered.resolve_type(index) {
        Ok(found) if found == *expected => Ok(()),
        Ok(found) => Err(RootError::Defect(format!(
            "the root's interned result type resolves to `{found}`, and its checked result type is `{expected}`"
        ))),
        Err(error) => Err(RootError::Defect(format!(
            "the root's interned result type does not resolve: {error:?}"
        ))),
    }
}

/// How the run of one root function ended, as a frame reports it.
enum Ending {
    Invalid(FrameDiagnostic),
    Returned(Tree, Vec<TypeRow>),
    Failed(FrameFailure),
    Trap(FrameDiagnostic),
    MemoryExhausted,
    Reductions,
}

/// Runs `root` in a fresh context that admits the bytes of `budget`, on a host
/// that refuses every request, and answers how it ended and what its context
/// counted, as the harness archive runs one.
fn run_root(
    root: &Root<'_>,
    budget: MemoryBudget,
) -> Result<(Ending, RootCounters), RootError> {
    run_with_host(root, budget, &mut NoHost, None)
}

fn run_with_host(
    root: &Root<'_>,
    budget: MemoryBudget,
    host: &mut dyn vibra_ir::authority::HostContext,
    token: Option<vibra_ir::authority::GrantToken>,
) -> Result<(Ending, RootCounters), RootError> {
    let globals = usize::try_from(root.globals).unwrap_or(usize::MAX);
    let mut ctx = Context::new(budget.bytes, globals, host);
    if let Some(token) = token {
        ctx.bind_world(token);
    }
    let ending = match root.enter_in(&mut ctx) {
        Rooted::Returned(cell) => {
            let tree = walk(ctx.store(), cell, NODE_LIMIT);
            let dropped = ctx.store().drop_cell(cell);
            match (tree, dropped) {
                (Ok(tree), Ok(())) => {
                    let leaves = tree.nodes().iter().filter_map(|node| match node {
                        Node::Type { index } => Some(*index),
                        _ => None,
                    });
                    let rows = ctx.types().reached(leaves);
                    Ending::Returned(tree, rows)
                }
                (Err(WalkError::Limit), _) => return Err(RootError::Limit),
                _ => {
                    return Err(RootError::Defect(
                        "the result is no value of the store".to_owned(),
                    ));
                }
            }
        }
        Rooted::Invalid(origin) => Ending::Invalid(FrameDiagnostic::conflict(origin)),
        Rooted::Failed {
            row,
            origin,
            operands,
        } => {
            let leaves = operands
                .iter()
                .flat_map(|(expected, actual)| [expected, actual])
                .flat_map(Tree::nodes)
                .filter_map(|node| match node {
                    Node::Type { index } => Some(*index),
                    _ => None,
                });
            let types = ctx.types().reached(leaves);
            Ending::Failed(FrameFailure {
                row,
                origin,
                operands,
                types,
            })
        }
        Rooted::Trap { trap, origin, .. } => {
            Ending::Trap(FrameDiagnostic::trap(trap, origin))
        }
        Rooted::Reductions => Ending::Reductions,
        Rooted::MemoryExhausted => Ending::MemoryExhausted,
    };
    let stats = ctx.stats();
    let retained = ctx.retained().map_err(|_| {
        RootError::Defect("the module values of the run cannot be measured".to_owned())
    })?;
    let counters = RootCounters {
        yields: stats.yields,
        peak_frames: u64::try_from(stats.max_depth).unwrap_or(u64::MAX),
        tail_transfers: stats.tail_transfers,
        peak_live: ctx.peak_size(),
        live: ctx.live_size(),
        retained: retained.saturating_add(stats.type_bytes),
    };
    Ok((ending, counters))
}

/// What the run of a root did, as the frame of a harness process says it:
/// `root` entered in a fresh context that admits the bytes of `budget`, on a
/// host that refuses every request. The stepper has no process, so its frame
/// is made here, of the same parts and by the same walk as the one the
/// harness archive writes. An assertion runs only in the body of a test: in an
/// expression root it is a defect, as the interpreter decides.
///
/// # Errors
///
/// [`RootError::Limit`] for a result of more nodes than
/// [`NODE_LIMIT`], and [`RootError::Defect`] for a result the store does not
/// hold and for module values that cannot be measured.
pub fn stepper_frame(
    root: &Root<'_>,
    budget: MemoryBudget,
) -> Result<Frame, RootError> {
    let (ending, counters) = run_root(root, budget)?;
    let (ending, diagnostics, payload, types) = match ending {
        Ending::Returned(tree, rows) => {
            (RootEnding::Returned, Vec::new(), Some(tree), rows)
        }
        Ending::Reductions | Ending::Invalid(_) => {
            return Err(RootError::Defect("test-only ending outside test".into()));
        }
        Ending::Failed(FrameFailure { origin, .. }) => (
            RootEnding::Trap,
            vec![FrameDiagnostic::trap(Trap::InvalidCheckedProgram, origin)],
            None,
            Vec::new(),
        ),
        Ending::Trap(diagnostic) => {
            (RootEnding::Trap, vec![diagnostic], None, Vec::new())
        }
        Ending::MemoryExhausted => (
            RootEnding::MemoryExhausted,
            vec![FrameDiagnostic::memory_exhausted()],
            None,
            Vec::new(),
        ),
    };
    Ok(Frame {
        root: RootKind::Expression,
        ending,
        diagnostics,
        counters,
        dispatches: Vec::new(),
        payload,
        types,
        tests: None,
    })
}

/// The frame of the test table `code` holds, run on the stepper as the
/// harness archive runs one: each of the tests `table` names, in its order,
/// in a fresh context of its own that admits the bytes of `budget`, with
/// `quota` checkpoints for one call of the dispatcher, whatever the test
/// before it did.
///
/// # Errors
///
/// [`RootError::Defect`] for a test the program does not have or that takes
/// a parameter, and as [`stepper_frame`] for each test.
pub fn stepper_test_frame(
    code: &Evaluator,
    table: &[u32],
    quota: u64,
    budget: MemoryBudget,
) -> Result<Frame, RootError> {
    stepper_tests_in(code, table, quota, budget, &TestInput::default())
}

pub(crate) fn stepper_tests_in(
    code: &Evaluator,
    table: &[u32],
    quota: u64,
    budget: MemoryBudget,
    input: &TestInput,
) -> Result<Frame, RootError> {
    let mut reports = Vec::with_capacity(table.len());
    for test in table {
        let root = code.root_at(FuncId(*test), quota).ok_or_else(|| {
            RootError::Defect(format!("the test function {test} is no root"))
        })?;
        reports.push(input.run(
            |broker| broker.test_root(),
            RootError::Defect,
            |host, token| {
                let (ending, counters) =
                    run_with_host(&root, budget, host, Some(token))?;
                let (ending, diagnostics, failure) = match ending {
                    Ending::Invalid(diagnostic) => {
                        (TestEnding::Invalid, vec![diagnostic], None)
                    }
                    Ending::Returned(..) => (TestEnding::Passed, Vec::new(), None),
                    Ending::Failed(failure) => {
                        (TestEnding::Failed, Vec::new(), Some(failure))
                    }
                    Ending::Trap(diagnostic) => {
                        (TestEnding::Trap, vec![diagnostic], None)
                    }
                    Ending::Reductions => (
                        TestEnding::Reductions,
                        vec![FrameDiagnostic::reductions()],
                        None,
                    ),
                    Ending::MemoryExhausted => (
                        TestEnding::MemoryExhausted,
                        vec![FrameDiagnostic::memory_exhausted()],
                        None,
                    ),
                };
                Ok(TestReport {
                    trace: None,
                    ending,
                    diagnostics,
                    counters,
                    dispatches: Vec::new(),
                    failure,
                })
            },
        )?);
    }
    Ok(Frame {
        root: RootKind::Test,
        ending: RootEnding::Returned,
        diagnostics: Vec::new(),
        counters: RootCounters::default(),
        dispatches: Vec::new(),
        payload: None,
        types: Vec::new(),
        tests: Some(TestTable {
            table: table.to_vec(),
            reports,
        }),
    })
}
/// The diagnostic of the conformance harness for one of a frame: its code at
/// its origin, or at no location for one without. A frame carries no message,
/// and no comparison reads one.
pub(crate) fn frame_diagnostic(diagnostic: &FrameDiagnostic) -> Diagnostic {
    let message = "the run of the root ended here";
    match &diagnostic.origin {
        Some(origin) => Diagnostic::new(diagnostic.code, origin.span(), message)
            .with_source_id(origin.source_id()),
        None => Diagnostic::new(diagnostic.code, ByteSpan::empty_at(0), message),
    }
}

/// Reads the frame of an expression root as the `interpret` handler reads the
/// interpreter's run, for every executor that has a frame:
///
/// - a root that returned observes the `@value.v2` document of its tree,
///   rendered by `rendering`, with the verdict of the check;
/// - memory exhaustion is the host event, with verdict `unknown`, its
///   diagnostic after `diagnostics`, and no document; and
/// - a trap is a failure without a value: verdict `unknown`, the diagnostic
///   of the trap after `diagnostics`, no host event, and no document.
///
/// `diagnostics` are those of the check, which the observation reports first.
///
/// # Errors
///
/// [`RootError::Frame`] for a frame of another root, one that holds a
/// dispatch, and one whose run left more live than its module values and the
/// types it interned keep;
/// [`RootError::Misfit`] for a tree that is no value of the type of
/// `rendering`.
pub fn frame_observation(
    frame: &Frame,
    rendering: &Rendering<'_>,
    mut diagnostics: Vec<Diagnostic>,
) -> Result<Observation, RootError> {
    if frame.root != RootKind::Expression {
        return Err(RootError::Frame(format!(
            "it is the frame of the root `{}`, and the case has an expression root",
            frame.root.as_atom()
        )));
    }
    if let Some(dispatch) = frame.dispatches.first() {
        return Err(RootError::Frame(format!(
            "it holds a dispatch of `{}`, and an expression root has no host",
            dispatch.symbol
        )));
    }
    // A run that did not return abandons the frames it held, so only one that
    // returned is held to releasing all but its module values.
    let RootCounters { live, retained, .. } = frame.counters;
    if frame.ending == RootEnding::Returned && live != retained {
        return Err(RootError::Frame(format!(
            "the run left {live} bytes live, and its module values and interned types keep {retained}"
        )));
    }
    let checked = check_verdict(&diagnostics);
    let document = match (&frame.ending, &frame.payload) {
        (RootEnding::Returned, Some(tree)) => {
            match rendering.document(tree, &frame.types) {
                Ok(document) => Some(document),
                Err(RootError::UnsupportedValue) => {
                    let origin = rendering.origin.ok_or_else(|| {
                        RootError::Defect("missing root declaration".into())
                    })?;
                    let error = vibra_interp::RuntimeError::UnsupportedValue {
                        value_type: rendering.value_type.clone(),
                    };
                    diagnostics.push(crate::interpret::unshowable(&error, origin));
                    None
                }
                Err(error) => return Err(error),
            }
        }
        _ => None,
    };
    let (verdict, host_event) = match frame.ending {
        RootEnding::Returned => (checked, None),
        RootEnding::Trap => (Verdict::Unknown, None),
        RootEnding::MemoryExhausted => (
            Verdict::Unknown,
            Some(DiagnosticCode::RuntimeMemoryExhausted),
        ),
    };
    diagnostics.extend(frame.diagnostics.iter().map(frame_diagnostic));
    Ok(Observation {
        verdict,
        host_event,
        diagnostics: Some(diagnostics),
        document,
        dispatches: None,
        turns: Some(Turns::of_root(&frame.counters, frame.dispatches.len())),
        process: None,
    })
}

/// [`stepper_frame`], then [`frame_observation`].
///
/// # Errors
///
/// As the two.
pub fn observe_root(
    root: &Root<'_>,
    rendering: &Rendering<'_>,
    budget: MemoryBudget,
    diagnostics: Vec<Diagnostic>,
) -> Result<Observation, RootError> {
    frame_observation(&stepper_frame(root, budget)?, rendering, diagnostics)
}

/// Lowers `program`, the checked program of an `interpret` case, for an
/// executor, after the decision that every such executor makes first and in
/// this order: a lowering that refuses the program, then a result type that is
/// not converted. Nothing runs. The type table of the lowered program holds
/// the checked result type of the root, and the index the lowering answers
/// for it is held to that type ([`held_to`]) before any tree is converted.
///
/// # Errors
///
/// [`RootError::Refused`] and [`RootError::NotObserved`], and
/// [`RootError::Defect`] for a lowering that fails otherwise and for an
/// interned result type that is not the checked one.
pub fn lowered_root(
    program: &CheckedProgram,
) -> Result<(vibra_exec::Program, Rendering<'_>), RootError> {
    let (lowered, index) = lower_root(program).map_err(|error| match error {
        LowerError::Refused(refusal, _) => RootError::Refused(refusal),
        LowerError::FrameTooLarge | LowerError::IndexTooLarge => {
            RootError::BuildLimit(error.to_string())
        }
        LowerError::LeafCount { .. }
        | LowerError::LeafName { .. }
        | LowerError::Malformed(_) => {
            RootError::Defect(format!("the lowering failed: {error}"))
        }
    })?;
    held_to(&lowered, index, result_type(program)?)?;
    let rendering = Rendering::of_entry(program)?.over(&lowered);
    Ok((lowered, rendering))
}

/// Lowers and verifies `program`, the checked program of an `interpret` case,
/// and runs its entry as a root on the stepper, with `quota` checkpoints for
/// one call of the dispatcher and under `budget`. `diagnostics` are those of
/// the check, which the observation reports first.
///
/// # Errors
///
/// [`RootError::Refused`] when the lowering refuses the program and
/// [`RootError::NotObserved`] when its result type is not converted: nothing
/// ran. Otherwise as [`observe_root`], and [`RootError::Defect`] for a lowered
/// program that cannot be stepped.
pub fn run_stepper_root(
    program: &CheckedProgram,
    quota: u64,
    budget: MemoryBudget,
    diagnostics: Vec<Diagnostic>,
) -> Result<Observation, RootError> {
    let (lowered, rendering) = lowered_root(program)?;
    let lowered = verified(&lowered).map_err(|error| {
        RootError::Defect(format!("the lowered program does not verify: {error:?}"))
    })?;
    let code = Evaluator::from_verified(lowered).map_err(|error| {
        RootError::Defect(format!("the stepper rejects the program: {error:?}"))
    })?;
    let root = code.root(quota).ok_or_else(|| {
        RootError::Defect(
            "the root takes a parameter, which only a launch fills".into(),
        )
    })?;
    observe_root(&root, &rendering, budget, diagnostics)
}
