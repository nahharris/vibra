//! The type table of a [`Program`](crate::Program): closed and open type
//! descriptions as nodes that share their components.
//!
//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "The type table", is the
//! design. A [`TypeNode`] is a form, a head and the indices of its components,
//! which precede it, and no two nodes of a table are equal. A type is
//! therefore one index ([`TypeRef`]), two indices of one table name the same
//! type exactly when they are equal, and a cycle cannot be written.
//!
//! What names a type and is no component (an atom's text, field names, an
//! entity reference, a row) is a [`TypeHead`]: a row of
//! [`Program::type_heads`](crate::Program::type_heads), which a node names by
//! position. The runtime and the object never see a head row. To them a head
//! is a number two nodes share or do not.
//!
//! [`TypeInterner`] builds a table that satisfies the canonical rules, rule
//! VT1 of [`verify`](crate::verify) holds any table to them, and
//! [`resolve_type`] turns an index back into the [`vibra_ir::Type`] it
//! describes.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use vibra_ir::{
    EntityRef, FnType, IntentType, IrError, NamedTypes, OpenScope, ProcType, Row, Type,
    TypeId,
};

/// A node of a type table, by position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeRef(pub u32);

impl TypeRef {
    /// The index as a `usize`, or `usize::MAX` where it cannot fit.
    #[must_use]
    pub fn index(self) -> usize {
        usize::try_from(self.0).unwrap_or(usize::MAX)
    }
}

/// The deepest a node of a program's type table nests: the limit of the type
/// chapter's "Structural types", [`Type::MAX_DEPTH`].
pub const MAX_TYPE_DEPTH: u32 = 64;

/// The positions a [`TypeForm::Param`] may name: those of a frame's slots,
/// [`crate::MAX_SLOTS`].
pub const MAX_TYPE_PARAMS: u32 = crate::MAX_SLOTS;

/// The form of a [`TypeNode`]: the case of [`vibra_ir::Type`] it describes.
/// The code of a form is its number in the object and in the runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeForm {
    /// `I8`.
    I8,
    /// `I16`.
    I16,
    /// `I32`.
    I32,
    /// `I64`.
    I64,
    /// `U8`.
    U8,
    /// `U16`.
    U16,
    /// `U32`.
    U32,
    /// `U64`.
    U64,
    /// `F32`.
    F32,
    /// `F64`.
    F64,
    /// `Char`.
    Char,
    /// `Atom`.
    Atom,
    /// `Void`.
    Void,
    /// `Never`.
    Never,
    /// `Any`.
    Any,
    /// The singleton type of one atom. Its head row holds the atom's text.
    AtomSingleton,
    /// `List(T)`: one component, the element.
    List,
    /// A structural tuple. Its head is its component count.
    Tuple,
    /// A structural record. Its head row holds the field names, and its
    /// components are the field types in canonical name order.
    Record,
    /// `Fn`. Its components are the positional parameters, the labelled
    /// parameters in canonical label order, then the result.
    Fn,
    /// `Proc`, with the components of a `Fn`.
    Proc,
    /// `Intent`: one component, the result.
    Intent,
    /// A declared type. Its components are its arguments in parameter order.
    Declared,
    /// An interface value type. Its components are the positional arguments,
    /// then the choices in canonical name order.
    Interface,
    /// The one open form: the type argument at the position its head gives,
    /// of the activation that instantiates the node.
    Param,
}

impl TypeForm {
    /// Every form, in the order of the codes.
    pub const ALL: [Self; 25] = [
        Self::I8,
        Self::I16,
        Self::I32,
        Self::I64,
        Self::U8,
        Self::U16,
        Self::U32,
        Self::U64,
        Self::F32,
        Self::F64,
        Self::Char,
        Self::Atom,
        Self::Void,
        Self::Never,
        Self::Any,
        Self::AtomSingleton,
        Self::List,
        Self::Tuple,
        Self::Record,
        Self::Fn,
        Self::Proc,
        Self::Intent,
        Self::Declared,
        Self::Interface,
        Self::Param,
    ];

    /// The form's code: its position in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::I8 => 0,
            Self::I16 => 1,
            Self::I32 => 2,
            Self::I64 => 3,
            Self::U8 => 4,
            Self::U16 => 5,
            Self::U32 => 6,
            Self::U64 => 7,
            Self::F32 => 8,
            Self::F64 => 9,
            Self::Char => 10,
            Self::Atom => 11,
            Self::Void => 12,
            Self::Never => 13,
            Self::Any => 14,
            Self::AtomSingleton => 15,
            Self::List => 16,
            Self::Tuple => 17,
            Self::Record => 18,
            Self::Fn => 19,
            Self::Proc => 20,
            Self::Intent => 21,
            Self::Declared => 22,
            Self::Interface => 23,
            Self::Param => 24,
        }
    }

    /// The form a code names, and `None` for a code no form has.
    #[must_use]
    pub fn from_code(code: u32) -> Option<Self> {
        Self::ALL.get(usize::try_from(code).ok()?).copied()
    }

    /// The form's name in the text form of a program.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::Char => "char",
            Self::Atom => "atom",
            Self::Void => "void",
            Self::Never => "never",
            Self::Any => "any",
            Self::AtomSingleton => "atomSingleton",
            Self::List => "list",
            Self::Tuple => "tuple",
            Self::Record => "record",
            Self::Fn => "fn",
            Self::Proc => "proc",
            Self::Intent => "intent",
            Self::Declared => "declared",
            Self::Interface => "interface",
            Self::Param => "param",
        }
    }

    /// Whether the head of a node of this form names a row of
    /// [`Program::type_heads`](crate::Program::type_heads). The head of any
    /// other form is a number: a tuple's count, a parameter's position, and
    /// zero for the rest.
    #[must_use]
    pub const fn has_head_row(self) -> bool {
        matches!(
            self,
            Self::AtomSingleton
                | Self::Record
                | Self::Fn
                | Self::Proc
                | Self::Intent
                | Self::Declared
                | Self::Interface
        )
    }

    /// The component count the form fixes, and `None` for a form whose count
    /// its head gives.
    const fn fixed_components(self) -> Option<usize> {
        match self {
            Self::List | Self::Intent => Some(1),
            Self::Tuple
            | Self::Record
            | Self::Fn
            | Self::Proc
            | Self::Declared
            | Self::Interface => None,
            _ => Some(0),
        }
    }
}

/// One node of a type table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TypeNode {
    /// The form.
    pub form: TypeForm,
    /// The head: a row of [`Program::type_heads`](crate::Program::type_heads)
    /// for a form that [has one](TypeForm::has_head_row), the component count
    /// of a tuple, the position of a parameter, and zero for any other form.
    pub head: u32,
    /// The components, each a node before this one.
    pub components: Vec<TypeRef>,
}

/// A head row: what names a type and is no component of it. A row fixes the
/// form and the component count of every node that names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TypeHead {
    /// The text of an atom, without its `@`.
    AtomSingleton(String),
    /// The field names of a record, in canonical name order.
    Record(Vec<String>),
    /// A `Fn`.
    Fn {
        /// The number of positional parameters.
        positional: u32,
        /// The label names, in canonical order.
        labels: Vec<String>,
    },
    /// A `Proc`.
    Proc {
        /// The number of positional parameters.
        positional: u32,
        /// The label names, in canonical order.
        labels: Vec<String>,
        /// The entity references of the row, in canonical order.
        effects: Vec<EntityRef>,
    },
    /// An `Intent`.
    Intent {
        /// The entity references of the row, in canonical order.
        effects: Vec<EntityRef>,
    },
    /// A declared type.
    Declared {
        /// The type's entity reference.
        entity: EntityRef,
        /// The number of arguments.
        arguments: u32,
    },
    /// An interface value type.
    Interface {
        /// The interface's entity reference.
        entity: EntityRef,
        /// The number of positional arguments.
        positional: u32,
        /// The associated type names, in canonical order.
        associated: Vec<String>,
    },
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn wide(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

impl TypeHead {
    /// The form of every node that names this row.
    #[must_use]
    pub const fn form(&self) -> TypeForm {
        match self {
            Self::AtomSingleton(_) => TypeForm::AtomSingleton,
            Self::Record(_) => TypeForm::Record,
            Self::Fn { .. } => TypeForm::Fn,
            Self::Proc { .. } => TypeForm::Proc,
            Self::Intent { .. } => TypeForm::Intent,
            Self::Declared { .. } => TypeForm::Declared,
            Self::Interface { .. } => TypeForm::Interface,
        }
    }

    /// The component count of every node that names this row.
    #[must_use]
    pub fn components(&self) -> usize {
        match self {
            Self::AtomSingleton(_) => 0,
            Self::Record(names) => names.len(),
            Self::Fn { positional, labels }
            | Self::Proc {
                positional, labels, ..
            } => wide(*positional)
                .saturating_add(labels.len())
                .saturating_add(1),
            Self::Intent { .. } => 1,
            Self::Declared { arguments, .. } => wide(*arguments),
            Self::Interface {
                positional,
                associated,
                ..
            } => wide(*positional).saturating_add(associated.len()),
        }
    }

    /// Whether the row is one [`TypeInterner`] writes: an atom spelled as
    /// one, a record with a field, names that are identifiers in canonical
    /// order with none repeated, and a row in canonical order.
    #[must_use]
    pub fn is_canonical(&self) -> bool {
        let names = |names: &[String]| {
            NamedTypes::new(names.iter().map(|name| (name.clone(), Type::Void)))
                .is_ok_and(|sorted| sorted.names().eq(names.iter().map(String::as_str)))
        };
        let row = |effects: &[EntityRef]| {
            Row::new(effects.iter().cloned()).is_ok_and(|row| row.roots() == effects)
        };
        match self {
            Self::AtomSingleton(text) => Type::AtomSingleton(text.clone())
                .validate(OpenScope::Closed)
                .is_ok(),
            Self::Record(fields) => !fields.is_empty() && names(fields),
            Self::Fn { labels, .. } => names(labels),
            Self::Proc {
                labels, effects, ..
            } => names(labels) && row(effects),
            Self::Intent { effects } => row(effects),
            Self::Declared { .. } => true,
            Self::Interface { associated, .. } => names(associated),
        }
    }
}

/// Builds a type table that satisfies the canonical rules: one index for one
/// type, and one head row for one datum.
#[derive(Clone, Debug, Default)]
pub struct TypeInterner {
    nodes: Vec<TypeNode>,
    heads: Vec<TypeHead>,
    node_ids: HashMap<TypeNode, TypeRef>,
    head_ids: HashMap<TypeHead, u32>,
}

/// A step of [`TypeInterner::intern`]'s work list.
enum Task<'t> {
    /// Interns the components of the type, then the type.
    Enter(&'t Type),
    /// Interns the type, whose components are the last interned.
    Leave(&'t Type),
}

impl TypeInterner {
    /// An interner of an empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The nodes interned so far, in index order.
    #[must_use]
    pub fn nodes(&self) -> &[TypeNode] {
        &self.nodes
    }

    /// The head rows interned so far, in index order.
    #[must_use]
    pub fn heads(&self) -> &[TypeHead] {
        &self.heads
    }

    /// The table: the nodes and the head rows, for
    /// [`Program::with_types`](crate::Program::with_types).
    #[must_use]
    pub fn finish(self) -> (Vec<TypeNode>, Vec<TypeHead>) {
        (self.nodes, self.heads)
    }

    /// The index of `ty`, which is the index every equal type answers. A
    /// [`Type::Binder`] is the parameter of its position.
    ///
    /// The type is walked with a work list, so the host stack does not grow
    /// with its depth.
    ///
    /// # Errors
    ///
    /// The type nests more than [`MAX_TYPE_DEPTH`] levels, holds a `Self` or
    /// an association slot, which have a position only in an activation, a
    /// binder at or past [`MAX_TYPE_PARAMS`], a record without a field, or an
    /// atom that is not spelled as one. The table is then unchanged.
    pub fn intern(&mut self, ty: &Type) -> Result<TypeRef, IrError> {
        ty.validate(OpenScope::Binders(wide(MAX_TYPE_PARAMS)))?;
        let mut tasks = vec![Task::Enter(ty)];
        let mut done: Vec<TypeRef> = Vec::new();
        while let Some(task) = tasks.pop() {
            match task {
                Task::Enter(ty) => {
                    tasks.push(Task::Leave(ty));
                    tasks.extend(ty.components().into_iter().rev().map(Task::Enter));
                }
                Task::Leave(ty) => {
                    let first = done.len().saturating_sub(ty.components().len());
                    let components = done.split_off(first);
                    let node = self.node(ty, components)?;
                    done.push(node);
                }
            }
        }
        done.pop()
            .ok_or_else(|| IrError::InvalidType("a type without a node".to_owned()))
    }

    fn head(&mut self, head: TypeHead) -> Result<u32, IrError> {
        if let Some(id) = self.head_ids.get(&head) {
            return Ok(*id);
        }
        let id = u32::try_from(self.heads.len())
            .map_err(|_| IrError::InvalidType("too many head rows".to_owned()))?;
        self.heads.push(head.clone());
        self.head_ids.insert(head, id);
        Ok(id)
    }

    fn node(
        &mut self,
        ty: &Type,
        components: Vec<TypeRef>,
    ) -> Result<TypeRef, IrError> {
        let names =
            |named: &NamedTypes| named.names().map(str::to_owned).collect::<Vec<_>>();
        let (form, head) = match ty {
            Type::I8 => (TypeForm::I8, 0),
            Type::I16 => (TypeForm::I16, 0),
            Type::I32 => (TypeForm::I32, 0),
            Type::I64 => (TypeForm::I64, 0),
            Type::U8 => (TypeForm::U8, 0),
            Type::U16 => (TypeForm::U16, 0),
            Type::U32 => (TypeForm::U32, 0),
            Type::U64 => (TypeForm::U64, 0),
            Type::F32 => (TypeForm::F32, 0),
            Type::F64 => (TypeForm::F64, 0),
            Type::Char => (TypeForm::Char, 0),
            Type::Atom => (TypeForm::Atom, 0),
            Type::Void => (TypeForm::Void, 0),
            Type::Never => (TypeForm::Never, 0),
            Type::Any => (TypeForm::Any, 0),
            Type::AtomSingleton(text) => (
                TypeForm::AtomSingleton,
                self.head(TypeHead::AtomSingleton(text.clone()))?,
            ),
            Type::List(_) => (TypeForm::List, 0),
            Type::Tuple(values) => (TypeForm::Tuple, count(values.len())),
            Type::Record(fields) => (
                TypeForm::Record,
                self.head(TypeHead::Record(names(fields)))?,
            ),
            Type::Fn(signature) => (
                TypeForm::Fn,
                self.head(TypeHead::Fn {
                    positional: count(signature.parameters.len()),
                    labels: names(&signature.labels),
                })?,
            ),
            Type::Proc(signature) => (
                TypeForm::Proc,
                self.head(TypeHead::Proc {
                    positional: count(signature.parameters.len()),
                    labels: names(&signature.labels),
                    effects: signature.effects.roots().to_vec(),
                })?,
            ),
            Type::Intent(intent) => (
                TypeForm::Intent,
                self.head(TypeHead::Intent {
                    effects: intent.effects.roots().to_vec(),
                })?,
            ),
            Type::Declared(id, arguments) => (
                TypeForm::Declared,
                self.head(TypeHead::Declared {
                    entity: id.entity().clone(),
                    arguments: count(arguments.len()),
                })?,
            ),
            Type::Interface(id, arguments, choices) => (
                TypeForm::Interface,
                self.head(TypeHead::Interface {
                    entity: id.entity().clone(),
                    positional: count(arguments.len()),
                    associated: names(choices),
                })?,
            ),
            Type::Binder(position) => (TypeForm::Param, count(*position)),
            Type::SelfType | Type::Associated(_) => {
                return Err(IrError::MisplacedOpenForm(
                    "`Self` or an association slot outside an activation".to_owned(),
                ));
            }
        };
        let node = TypeNode {
            form,
            head,
            components,
        };
        if let Some(id) = self.node_ids.get(&node) {
            return Ok(*id);
        }
        let id = TypeRef(
            u32::try_from(self.nodes.len())
                .map_err(|_| IrError::InvalidType("too many type nodes".to_owned()))?,
        );
        self.nodes.push(node.clone());
        self.node_ids.insert(node, id);
        Ok(id)
    }
}

/// The most nodes a type [`resolve_type`] answers may have, a node counted
/// once for each place it stands. A table shares its nodes and a
/// [`vibra_ir::Type`] does not, so a small table can describe a type too
/// large to build.
pub const MAX_RESOLVED_NODES: u64 = 1 << 20;

/// Why [`resolve_type`] answered no type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// The lookup holds no node at this index.
    UnknownNode(TypeRef),
    /// A component of the node is not before it.
    ForwardComponent {
        /// The node.
        node: TypeRef,
        /// Its component.
        component: TypeRef,
    },
    /// The node names a head row the table does not hold, or one of another
    /// form or component count, or its head is not the number its form
    /// requires.
    Head(TypeRef),
    /// The head row of the node is no part of a type.
    Malformed(TypeRef, IrError),
    /// The type has more than [`MAX_RESOLVED_NODES`] nodes.
    TooLarge(TypeRef),
}

impl fmt::Display for ResolveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode(node) => write!(formatter, "no type node {}", node.0),
            Self::ForwardComponent { node, component } => write!(
                formatter,
                "type node {} has the component {}, which is not before it",
                node.0, component.0
            ),
            Self::Head(node) => {
                write!(formatter, "type node {} disagrees with its head", node.0)
            }
            Self::Malformed(node, error) => {
                write!(formatter, "type node {} is malformed: {error}", node.0)
            }
            Self::TooLarge(node) => write!(
                formatter,
                "type node {} describes more than {MAX_RESOLVED_NODES} nodes",
                node.0
            ),
        }
    }
}

impl std::error::Error for ResolveError {}

/// The type the node `ty` describes, over the nodes `lookup` answers and the
/// head rows `heads`. A [`TypeForm::Param`] resolves to the [`Type::Binder`]
/// of its position.
///
/// The nodes are visited through a work list, in index order, so the host
/// stack does not grow with the depth of the type, and a lookup that holds a
/// cycle is refused: every component must precede its node.
///
/// # Errors
///
/// [`ResolveError`] for a node the lookup does not hold, a component that
/// does not precede its node, a node that disagrees with its head, and a type
/// too large to build. None is answered for a node of a verified program.
pub fn resolve_type<'t>(
    ty: TypeRef,
    lookup: impl Fn(TypeRef) -> Option<&'t TypeNode>,
    heads: &[TypeHead],
) -> Result<Type, ResolveError> {
    // Every node the type reaches, each once.
    let mut reached = BTreeSet::new();
    let mut pending = vec![ty];
    while let Some(id) = pending.pop() {
        if !reached.insert(id) {
            continue;
        }
        let node = lookup(id).ok_or(ResolveError::UnknownNode(id))?;
        for component in &node.components {
            if *component >= id {
                return Err(ResolveError::ForwardComponent {
                    node: id,
                    component: *component,
                });
            }
            pending.push(*component);
        }
    }
    // In index order every component is resolved before its node.
    let mut resolved: BTreeMap<TypeRef, (Type, u64)> = BTreeMap::new();
    for id in reached {
        let node = lookup(id).ok_or(ResolveError::UnknownNode(id))?;
        let mut size = 1_u64;
        let mut components = Vec::with_capacity(node.components.len());
        for component in &node.components {
            let (inner, inner_size) = resolved
                .get(component)
                .ok_or(ResolveError::UnknownNode(*component))?;
            size = size.saturating_add(*inner_size);
            if size > MAX_RESOLVED_NODES {
                return Err(ResolveError::TooLarge(id));
            }
            components.push(inner.clone());
        }
        let built = build(id, node, components, heads)?;
        resolved.insert(id, (built, size));
    }
    resolved
        .remove(&ty)
        .map(|(built, _)| built)
        .ok_or(ResolveError::UnknownNode(ty))
}

/// The type of `node`, whose components resolved to `components`.
fn build(
    id: TypeRef,
    node: &TypeNode,
    mut components: Vec<Type>,
    heads: &[TypeHead],
) -> Result<Type, ResolveError> {
    let head = || ResolveError::Head(id);
    let malformed = |error| ResolveError::Malformed(id, error);
    let row = if node.form.has_head_row() {
        let row = heads.get(wide(node.head)).ok_or_else(head)?;
        if row.form() != node.form || row.components() != components.len() {
            return Err(head());
        }
        Some(row)
    } else {
        let expected = match node.form {
            TypeForm::Tuple => count(components.len()),
            TypeForm::Param => node.head,
            _ => 0,
        };
        let fixed = node.form.fixed_components();
        if node.head != expected || fixed.is_some_and(|fixed| fixed != components.len())
        {
            return Err(head());
        }
        None
    };
    // The labelled part of an input vector or of an interface's choices:
    // the components from `positional` on, under `names`.
    let named = |names: &[String], types: Vec<Type>| {
        NamedTypes::new(names.iter().cloned().zip(types)).map_err(malformed)
    };
    let scalar = match node.form {
        TypeForm::I8 => Some(Type::I8),
        TypeForm::I16 => Some(Type::I16),
        TypeForm::I32 => Some(Type::I32),
        TypeForm::I64 => Some(Type::I64),
        TypeForm::U8 => Some(Type::U8),
        TypeForm::U16 => Some(Type::U16),
        TypeForm::U32 => Some(Type::U32),
        TypeForm::U64 => Some(Type::U64),
        TypeForm::F32 => Some(Type::F32),
        TypeForm::F64 => Some(Type::F64),
        TypeForm::Char => Some(Type::Char),
        TypeForm::Atom => Some(Type::Atom),
        TypeForm::Void => Some(Type::Void),
        TypeForm::Never => Some(Type::Never),
        TypeForm::Any => Some(Type::Any),
        TypeForm::Param => Some(Type::Binder(wide(node.head))),
        TypeForm::Tuple => Some(Type::Tuple(std::mem::take(&mut components))),
        TypeForm::List => components.pop().map(Type::list),
        _ => None,
    };
    if let Some(ty) = scalar {
        return Ok(ty);
    }
    match row.ok_or_else(head)? {
        TypeHead::AtomSingleton(text) => Ok(Type::AtomSingleton(text.clone())),
        TypeHead::Record(names) => {
            Type::record(names.iter().cloned().zip(components)).map_err(malformed)
        }
        TypeHead::Fn { positional, labels } => {
            let result = components.pop().ok_or_else(head)?;
            let labelled = components.split_off(wide(*positional));
            Ok(Type::Fn(Box::new(FnType {
                parameters: components,
                labels: named(labels, labelled)?,
                result,
            })))
        }
        TypeHead::Proc {
            positional,
            labels,
            effects,
        } => {
            let result = components.pop().ok_or_else(head)?;
            let labelled = components.split_off(wide(*positional));
            Ok(Type::Proc(Box::new(ProcType {
                parameters: components,
                labels: named(labels, labelled)?,
                result,
                effects: Row::new(effects.iter().cloned()).map_err(malformed)?,
            })))
        }
        TypeHead::Intent { effects } => Ok(Type::Intent(Box::new(IntentType {
            result: components.pop().ok_or_else(head)?,
            effects: Row::new(effects.iter().cloned()).map_err(malformed)?,
        }))),
        TypeHead::Declared { entity, .. } => {
            Ok(Type::Declared(TypeId::from(entity.clone()), components))
        }
        TypeHead::Interface {
            entity,
            positional,
            associated,
        } => {
            let choices = components.split_off(wide(*positional));
            Ok(Type::Interface(
                TypeId::from(entity.clone()),
                components,
                named(associated, choices)?,
            ))
        }
    }
}

/// The arity of each node of `nodes`, in index order: one more than the
/// highest parameter position reachable from it, and zero for a closed node.
pub(crate) fn arities(nodes: &[TypeNode]) -> Vec<u32> {
    let mut arities: Vec<u32> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let own = if node.form == TypeForm::Param {
            node.head.saturating_add(1)
        } else {
            0
        };
        let arity = node
            .components
            .iter()
            .filter_map(|component| arities.get(component.index()).copied())
            .fold(own, u32::max);
        arities.push(arity);
    }
    arities
}

/// A violation of rule VT1, before it is a
/// [`VerifyErrorKind`](crate::VerifyErrorKind).
pub(crate) enum TableFault {
    UnknownComponent {
        node: TypeRef,
        component: TypeRef,
    },
    UnknownHead {
        node: TypeRef,
        head: u32,
    },
    InvalidHead {
        head: u32,
    },
    DuplicateHead {
        head: u32,
        first: u32,
    },
    ForwardComponent {
        node: TypeRef,
        component: TypeRef,
    },
    ComponentCount {
        node: TypeRef,
        expected: usize,
        found: usize,
    },
    HeadNumber {
        node: TypeRef,
        expected: u32,
        found: u32,
    },
    HeadMismatch {
        node: TypeRef,
        head: u32,
    },
    ParamPosition {
        node: TypeRef,
        position: u32,
    },
    TooDeep {
        node: TypeRef,
    },
    Duplicate {
        node: TypeRef,
        first: TypeRef,
    },
}

/// Holds a table to the canonical rules: bounds first, then the head rows,
/// then each node in index order.
pub(crate) fn check_table(
    nodes: &[TypeNode],
    heads: &[TypeHead],
) -> Result<(), TableFault> {
    let ids = || (0_u32..).map(TypeRef).zip(nodes);
    for (id, node) in ids() {
        for component in &node.components {
            if component.index() >= nodes.len() {
                return Err(TableFault::UnknownComponent {
                    node: id,
                    component: *component,
                });
            }
        }
        if node.form.has_head_row() && wide(node.head) >= heads.len() {
            return Err(TableFault::UnknownHead {
                node: id,
                head: node.head,
            });
        }
    }
    let mut rows: HashMap<&TypeHead, u32> = HashMap::new();
    for (head, row) in (0_u32..).zip(heads) {
        if !row.is_canonical() {
            return Err(TableFault::InvalidHead { head });
        }
        if let Some(first) = rows.insert(row, head) {
            return Err(TableFault::DuplicateHead { head, first });
        }
    }
    let mut seen: HashMap<&TypeNode, TypeRef> = HashMap::new();
    let mut depths: Vec<u32> = Vec::with_capacity(nodes.len());
    for (id, node) in ids() {
        let mut depth = 1_u32;
        for component in &node.components {
            let Some(below) = depths.get(component.index()) else {
                return Err(TableFault::ForwardComponent {
                    node: id,
                    component: *component,
                });
            };
            depth = depth.max(below.saturating_add(1));
        }
        let found = node.components.len();
        if node.form.has_head_row() {
            let agrees = heads.get(wide(node.head)).is_some_and(|row| {
                row.form() == node.form && row.components() == found
            });
            if !agrees {
                return Err(TableFault::HeadMismatch {
                    node: id,
                    head: node.head,
                });
            }
        } else {
            if let Some(expected) = node.form.fixed_components()
                && expected != found
            {
                return Err(TableFault::ComponentCount {
                    node: id,
                    expected,
                    found,
                });
            }
            let expected = match node.form {
                TypeForm::Tuple => count(found),
                TypeForm::Param => node.head,
                _ => 0,
            };
            if node.head != expected {
                return Err(TableFault::HeadNumber {
                    node: id,
                    expected,
                    found: node.head,
                });
            }
            if node.form == TypeForm::Param && node.head >= MAX_TYPE_PARAMS {
                return Err(TableFault::ParamPosition {
                    node: id,
                    position: node.head,
                });
            }
        }
        if depth > MAX_TYPE_DEPTH {
            return Err(TableFault::TooDeep { node: id });
        }
        if let Some(first) = seen.insert(node, id) {
            return Err(TableFault::Duplicate { node: id, first });
        }
        depths.push(depth);
    }
    Ok(())
}
