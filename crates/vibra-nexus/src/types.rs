//! The type table of a context: the type descriptions a program carries.
//!
//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "The type table", is the
//! design. A node is a form, a head and its components, which are earlier
//! nodes, and no two nodes are equal, so one type is one index of the table.
//! The runtime keeps its own table because it does not depend on the
//! execution IR: to it a head is a number two nodes share or do not, and it
//! never holds a name of a type.
//!
//! [`TypeTable::new`] holds a table to the canonical rules, which are those
//! the verifier of the execution IR holds a program to (its rule VT1), so
//! what the stepper installs from a verified program and what the bridge
//! installs from an admitted object are the same table. A [`TypeFault`] names
//! the node, the value found and the value wanted.
//!
//! [`Context::set_types`](crate::Context::set_types) installs a table before
//! the first step, and
//! [`Context::type_descriptor`](crate::Context::type_descriptor) writes the
//! descriptor of one of its closed nodes: a cell of the class `TYPE` that
//! holds the node's index.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use vibra_ir::arena::tree::TypeRow;

use crate::MAX_FRAME_SLOTS;

/// The codes of the forms of a node, those of the design's table: the form
/// of `vibra_exec::TypeForm` with the same name has the same code, which a
/// host test holds.
pub mod form {
    /// `I8`. This and the fourteen codes after it are the scalar forms: no
    /// component, and a head of zero.
    pub const I8: u32 = 0;
    /// `I16`.
    pub const I16: u32 = 1;
    /// `I32`.
    pub const I32: u32 = 2;
    /// `I64`.
    pub const I64: u32 = 3;
    /// `U8`.
    pub const U8: u32 = 4;
    /// `U16`.
    pub const U16: u32 = 5;
    /// `U32`.
    pub const U32: u32 = 6;
    /// `U64`.
    pub const U64: u32 = 7;
    /// `F32`.
    pub const F32: u32 = 8;
    /// `F64`.
    pub const F64: u32 = 9;
    /// `Char`.
    pub const CHAR: u32 = 10;
    /// `Atom`.
    pub const ATOM: u32 = 11;
    /// `Void`.
    pub const VOID: u32 = 12;
    /// `Never`.
    pub const NEVER: u32 = 13;
    /// `Any`.
    pub const ANY: u32 = 14;
    /// The singleton type of one atom: no component, and a head row.
    pub const ATOM_SINGLETON: u32 = 15;
    /// `List`: one component, and a head of zero.
    pub const LIST: u32 = 16;
    /// A tuple: its head is its component count.
    pub const TUPLE: u32 = 17;
    /// A record: a head row.
    pub const RECORD: u32 = 18;
    /// `Fn`: a head row.
    pub const FN: u32 = 19;
    /// `Proc`: a head row.
    pub const PROC: u32 = 20;
    /// `Intent`: one component, and a head row.
    pub const INTENT: u32 = 21;
    /// A declared type: a head row.
    pub const DECLARED: u32 = 22;
    /// An interface value type: a head row.
    pub const INTERFACE: u32 = 23;
    /// The one open form: no component, and its head is a position.
    pub const PARAM: u32 = 24;
    /// The number of forms: a code is below it.
    pub const COUNT: u32 = 25;
}

/// The deepest a node of a program's table nests: the limit of the type
/// chapter's "Structural types".
pub const MAX_TYPE_DEPTH: u32 = 64;

/// One node of a type table: the layout of a row of the object's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeNode {
    /// The form, a code of [`form`].
    pub form: u32,
    /// The head: a head row, a tuple's count, a parameter's position, or
    /// zero.
    pub head: u32,
    /// The position of the node's first component in the component list.
    pub first: u32,
    /// The number of components.
    pub count: u32,
}

/// The rule of a type table that does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeRule {
    /// Every form is a code of [`form`].
    Form,
    /// The component lists tile the component table: the first node starts
    /// at zero, each node starts where the one before it ends, and the last
    /// ends at the table's length.
    Tiling,
    /// Every component is below its node.
    Order,
    /// A form without components has none, and a list and an intent have
    /// one.
    Count,
    /// A tuple's head is its count, a scalar form and a list have head zero,
    /// and a parameter's position is below the frame bound.
    Head,
    /// Two nodes with one head row have one form and one component count.
    HeadRow,
    /// No node nests more than [`MAX_TYPE_DEPTH`] levels.
    Depth,
    /// No two nodes are equal.
    Distinct,
}

/// Why a table is none: the rule, where, the value found and the value
/// wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeFault {
    /// The rule that does not hold.
    pub rule: TypeRule,
    /// What was read, with its node.
    pub what: String,
    /// The value found.
    pub found: String,
    /// The value wanted.
    pub wanted: String,
}

impl TypeFault {
    fn new(
        rule: TypeRule,
        what: impl fmt::Display,
        found: impl fmt::Display,
        wanted: impl fmt::Display,
    ) -> Self {
        Self {
            rule,
            what: what.to_string(),
            found: found.to_string(),
            wanted: wanted.to_string(),
        }
    }
}

impl fmt::Display for TypeFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: found {}, wanted {}",
            self.what, self.found, self.wanted
        )
    }
}

/// Whether the head of a node of form `code` names a head row.
const fn has_head_row(code: u32) -> bool {
    matches!(
        code,
        form::ATOM_SINGLETON
            | form::RECORD
            | form::FN
            | form::PROC
            | form::INTENT
            | form::DECLARED
            | form::INTERFACE
    )
}

/// The component count the form `code` fixes, and `None` for a form whose
/// count its head or its head row gives.
const fn fixed_count(code: u32) -> Option<u32> {
    match code {
        form::LIST | form::INTENT => Some(1),
        form::TUPLE
        | form::RECORD
        | form::FN
        | form::PROC
        | form::DECLARED
        | form::INTERFACE => None,
        _ => Some(0),
    }
}

/// A type table that satisfies the canonical rules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeTable {
    nodes: Vec<TypeNode>,
    components: Vec<u32>,
    /// For each node, whether no parameter is reachable from it. It follows
    /// from the two lists above.
    closed: Vec<bool>,
    /// For each node, how many levels it nests. It follows from the two
    /// lists above, and no bound holds it for a node interned at run time.
    depths: Vec<u32>,
    /// The indices of the nodes, ordered by form, head and components: where
    /// an instantiation finds the node equal to the one it built.
    order: Vec<u32>,
    /// The number of nodes of the program: those [`TypeTable::new`] took.
    /// The nodes after them were interned by [`TypeTable::instantiate`].
    program: usize,
}

static EMPTY: TypeTable = TypeTable {
    nodes: Vec::new(),
    components: Vec::new(),
    closed: Vec::new(),
    depths: Vec::new(),
    order: Vec::new(),
    program: 0,
};

/// The bytes a node interned at run time counts against the memory limit: its
/// row and its components, as the object lays out a node of the program.
#[must_use]
pub const fn interned_bytes(components: usize) -> u64 {
    (std::mem::size_of::<TypeNode>() as u64)
        .saturating_add((components as u64).saturating_mul(4))
}

/// Why an instantiation answered no node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstantiateError {
    /// The node, an argument, or a position the node mentions is not held:
    /// what verification rules out.
    Fault,
    /// The limit or the host does not admit a node the result needs.
    Exhausted,
}

fn wide(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

impl TypeTable {
    /// The table of a program without a type.
    #[must_use]
    pub fn empty() -> &'static Self {
        &EMPTY
    }

    /// The table of `nodes`, in index order, over `components`, the component
    /// lists of all nodes end to end.
    ///
    /// The form codes are checked first, then the tiling, so that a
    /// component list is read only within the table, then the canonical
    /// rules of each node in index order.
    ///
    /// # Errors
    ///
    /// The first rule that does not hold. The same table breaks the same
    /// rule whoever asks.
    pub fn new(nodes: Vec<TypeNode>, components: Vec<u32>) -> Result<Self, TypeFault> {
        for (index, node) in nodes.iter().enumerate() {
            if node.form >= form::COUNT {
                return Err(TypeFault::new(
                    TypeRule::Form,
                    format_args!("the form of type {index}"),
                    node.form,
                    format_args!("a code below {}", form::COUNT),
                ));
            }
        }
        let length = components.len();
        let mut next = 0_usize;
        for (index, node) in nodes.iter().enumerate() {
            let first = wide(node.first);
            if first != next {
                let found = if first > next {
                    format!("{first}, which leaves a gap")
                } else {
                    format!("{first}, which overlaps the type before it")
                };
                return Err(TypeFault::new(
                    TypeRule::Tiling,
                    format_args!("the first component of type {index}"),
                    found,
                    next,
                ));
            }
            let end = first.saturating_add(wide(node.count));
            if end > length {
                return Err(TypeFault::new(
                    TypeRule::Tiling,
                    format_args!("the component count of type {index}"),
                    format_args!("{} from {first}", node.count),
                    format_args!("an end within the {length} components"),
                ));
            }
            next = end;
        }
        if next != length {
            return Err(TypeFault::new(
                TypeRule::Tiling,
                "the component table",
                format_args!("{length} components"),
                format_args!("the {next} of its types"),
            ));
        }
        let mut table = Self {
            program: nodes.len(),
            nodes,
            components,
            closed: Vec::new(),
            depths: Vec::new(),
            order: Vec::new(),
        };
        table.depths = table.canonical()?;
        let mut order: Vec<u32> = Vec::new();
        order
            .try_reserve_exact(table.nodes.len())
            .map_err(|_| table.too_large())?;
        order.extend((0_u32..).take(table.nodes.len()));
        order.sort_unstable_by(|left, right| table.key(*left).cmp(&table.key(*right)));
        table.order = order;
        // In index order every component is decided before its node.
        let mut closed: Vec<bool> = Vec::new();
        closed
            .try_reserve_exact(table.nodes.len())
            .map_err(|_| table.too_large())?;
        for (index, node) in table.nodes.iter().enumerate() {
            let open = node.form == form::PARAM
                || table
                    .components_at(index)
                    .iter()
                    .any(|component| closed.get(wide(*component)) != Some(&true));
            closed.push(!open);
        }
        table.closed = closed;
        Ok(table)
    }

    /// Holds each node, in index order, to the canonical rules, and answers
    /// how many levels each nests.
    fn canonical(&self) -> Result<Vec<u32>, TypeFault> {
        // Admission precedes acquisition of the process streams. Seeding
        // a hash table can open /dev/urandom on a missing stream's number
        // when Linux refuses the random system call.
        let mut rows = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut depths: Vec<u32> = Vec::new();
        depths
            .try_reserve(self.nodes.len())
            .map_err(|_| self.too_large())?;
        for (index, node) in self.nodes.iter().enumerate() {
            let components = self.components_at(index);
            let mut depth = 1_u32;
            for component in components {
                let Some(below) = depths.get(wide(*component)) else {
                    return Err(TypeFault::new(
                        TypeRule::Order,
                        format_args!("a component of type {index}"),
                        format_args!("type {component}"),
                        format_args!("a type below {index}"),
                    ));
                };
                depth = depth.max(below.saturating_add(1));
            }
            if let Some(fixed) = fixed_count(node.form)
                && fixed != node.count
            {
                return Err(TypeFault::new(
                    TypeRule::Count,
                    format_args!("the component count of type {index}"),
                    node.count,
                    fixed,
                ));
            }
            if has_head_row(node.form) {
                let (first, form, count) = *rows
                    .entry(node.head)
                    .or_insert((index, node.form, node.count));
                if (form, count) != (node.form, node.count) {
                    return Err(TypeFault::new(
                        TypeRule::HeadRow,
                        format_args!("head row {} at type {index}", node.head),
                        format_args!(
                            "form {} with {} components",
                            node.form, node.count
                        ),
                        format_args!(
                            "form {form} with {count} components, as at type {first}"
                        ),
                    ));
                }
            } else {
                let wanted = match node.form {
                    form::TUPLE => node.count,
                    form::PARAM => node.head.min(MAX_FRAME_SLOTS.saturating_sub(1)),
                    _ => 0,
                };
                if node.head != wanted {
                    let wanted = if node.form == form::PARAM {
                        format!("a position below {MAX_FRAME_SLOTS}")
                    } else {
                        wanted.to_string()
                    };
                    return Err(TypeFault::new(
                        TypeRule::Head,
                        format_args!("the head of type {index}"),
                        node.head,
                        wanted,
                    ));
                }
            }
            if depth > MAX_TYPE_DEPTH {
                return Err(TypeFault::new(
                    TypeRule::Depth,
                    format_args!("the nesting of type {index}"),
                    format_args!("{depth} levels"),
                    format_args!("at most {MAX_TYPE_DEPTH}"),
                ));
            }
            if !seen.insert((node.form, node.head, components)) {
                return Err(TypeFault::new(
                    TypeRule::Distinct,
                    format_args!("type {index}"),
                    "a type equal to an earlier one",
                    "a type of its own",
                ));
            }
            depths.push(depth);
        }
        Ok(depths)
    }

    /// What orders the node at `index` among the nodes: its form, its head
    /// and its components. No two nodes have one key.
    fn key(&self, index: u32) -> (u32, u32, &[u32]) {
        let (form, head) = self
            .node(index)
            .map_or((u32::MAX, u32::MAX), |node| (node.form, node.head));
        (form, head, self.components(index))
    }

    /// The node of `form`, `head` and `components`: where it is in
    /// [`Self::order`], or where it would be.
    fn find(&self, form: u32, head: u32, components: &[u32]) -> Result<usize, usize> {
        self.order
            .binary_search_by(|index| self.key(*index).cmp(&(form, head, components)))
    }

    /// The number of nodes of the program. A node at or past it was interned
    /// at run time.
    #[must_use]
    pub const fn program_len(&self) -> usize {
        self.program
    }

    /// How many levels the node at `index` nests, and `None` past the table.
    #[must_use]
    pub fn depth(&self, index: u32) -> Option<u32> {
        self.depths.get(wide(index)).copied()
    }

    /// The index of the node `ty` with the node `args[i]` in the place of
    /// each parameter of position `i`: substitution over the term graph.
    ///
    /// The nodes below `ty` are walked once, in index order, with no host
    /// stack: a closed node is itself, a parameter is its argument, and any
    /// other node is the node of its mapped components, which is the node the
    /// table already holds when it holds an equal one, the program's part
    /// included, and a new node otherwise. `charge` is asked for the
    /// [`interned_bytes`] of each new node before it is added. A node that
    /// was added stays, whatever comes after it.
    ///
    /// Answers the index and the number of nodes walked.
    ///
    /// # Errors
    ///
    /// [`InstantiateError::Fault`] for a `ty` the table does not hold, an
    /// argument that is no closed node of the table, and a count of `args`
    /// other than one more than the highest position of a parameter `ty`
    /// reaches (none for a closed node). [`InstantiateError::Exhausted`] when
    /// `charge` refuses a node or the host cannot hold it.
    pub fn instantiate(
        &mut self,
        ty: u32,
        args: &[u32],
        mut charge: impl FnMut(u64) -> bool,
    ) -> Result<(u32, u64), InstantiateError> {
        let top = wide(ty);
        if top >= self.nodes.len() || args.iter().any(|arg| !self.is_closed(*arg)) {
            return Err(InstantiateError::Fault);
        }
        if self.is_closed(ty) {
            return if args.is_empty() {
                Ok((ty, 1))
            } else {
                Err(InstantiateError::Fault)
            };
        }
        let exhausted = |_| InstantiateError::Exhausted;
        let count = top.saturating_add(1);
        // The open nodes `ty` reaches, itself included.
        let mut needed: Vec<bool> = Vec::new();
        needed.try_reserve_exact(count).map_err(exhausted)?;
        needed.resize(count, false);
        if let Some(last) = needed.last_mut() {
            *last = true;
        }
        // One more than the highest position of a parameter `ty` reaches.
        let mut arity = 0_usize;
        for index in (0..count).rev() {
            if needed.get(index) != Some(&true) {
                continue;
            }
            if let Some(node) = self.nodes.get(index)
                && node.form == form::PARAM
            {
                arity = arity.max(wide(node.head).saturating_add(1));
            }
            for component in self.components_at(index) {
                if !self.is_closed(*component)
                    && let Some(below) = needed.get_mut(wide(*component))
                {
                    *below = true;
                }
            }
        }
        if args.len() != arity {
            return Err(InstantiateError::Fault);
        }
        // What each node is under the substitution. A closed node is itself.
        let mut mapped: Vec<u32> = Vec::new();
        mapped.try_reserve_exact(count).map_err(exhausted)?;
        mapped.extend((0_u32..).take(count));
        let mut built: Vec<u32> = Vec::new();
        for index in 0..count {
            if needed.get(index) != Some(&true) {
                continue;
            }
            let Some(node) = self.nodes.get(index).copied() else {
                return Err(InstantiateError::Fault);
            };
            let image = if node.form == form::PARAM {
                *args.get(wide(node.head)).ok_or(InstantiateError::Fault)?
            } else {
                built.clear();
                built.try_reserve(wide(node.count)).map_err(exhausted)?;
                for component in self.components_at(index) {
                    built.push(
                        *mapped
                            .get(wide(*component))
                            .ok_or(InstantiateError::Fault)?,
                    );
                }
                self.intern(node.form, node.head, &built, &mut charge)?
            };
            if let Some(place) = mapped.get_mut(index) {
                *place = image;
            }
        }
        let result = mapped.get(top).copied().ok_or(InstantiateError::Fault)?;
        Ok((result, u64::try_from(count).unwrap_or(u64::MAX)))
    }

    /// The closed node of `form`, `head` and the closed `components`: the one
    /// the table holds, or a new one, charged before it is added.
    fn intern(
        &mut self,
        form: u32,
        head: u32,
        components: &[u32],
        charge: &mut impl FnMut(u64) -> bool,
    ) -> Result<u32, InstantiateError> {
        let place = match self.find(form, head, components) {
            Ok(place) => {
                return self
                    .order
                    .get(place)
                    .copied()
                    .ok_or(InstantiateError::Fault);
            }
            Err(place) => place,
        };
        let exhausted = InstantiateError::Exhausted;
        let index = u32::try_from(self.nodes.len()).map_err(|_| exhausted)?;
        let first = u32::try_from(self.components.len()).map_err(|_| exhausted)?;
        let count = u32::try_from(components.len()).map_err(|_| exhausted)?;
        first.checked_add(count).ok_or(exhausted)?;
        let depth = components
            .iter()
            .filter_map(|component| self.depth(*component))
            .fold(1_u32, |depth, below| depth.max(below.saturating_add(1)));
        if self.nodes.try_reserve(1).is_err()
            || self.components.try_reserve(components.len()).is_err()
            || self.closed.try_reserve(1).is_err()
            || self.depths.try_reserve(1).is_err()
            || self.order.try_reserve(1).is_err()
            || !charge(interned_bytes(components.len()))
        {
            return Err(exhausted);
        }
        self.nodes.push(TypeNode {
            form,
            head,
            first,
            count,
        });
        self.components.extend_from_slice(components);
        self.closed.push(true);
        self.depths.push(depth);
        self.order.insert(place, index);
        Ok(index)
    }

    /// The nodes the context interned that the descriptors `leaves` name
    /// reach, in index order: what a reader that holds the program's nodes
    /// needs beside them. A leaf the table does not hold gives no row.
    #[must_use]
    pub fn reached(&self, leaves: impl IntoIterator<Item = u32>) -> Vec<TypeRow> {
        let interned = self.nodes.len().saturating_sub(self.program);
        let mut marked = vec![false; interned];
        let place = |index: u32| wide(index).checked_sub(self.program);
        for leaf in leaves {
            if let Some(mark) = place(leaf).and_then(|place| marked.get_mut(place)) {
                *mark = true;
            }
        }
        // A component precedes its node, so one pass from the last reaches
        // every row.
        for at in (0..interned).rev() {
            if marked.get(at) != Some(&true) {
                continue;
            }
            for component in self.components_at(at.saturating_add(self.program)) {
                if let Some(mark) =
                    place(*component).and_then(|place| marked.get_mut(place))
                {
                    *mark = true;
                }
            }
        }
        let mut rows = Vec::new();
        for (at, _) in marked.iter().enumerate().filter(|(_, marked)| **marked) {
            let index = at.saturating_add(self.program);
            if let (Some(node), Ok(number)) =
                (self.nodes.get(index), u32::try_from(index))
            {
                rows.push(TypeRow {
                    index: number,
                    form: node.form,
                    head: node.head,
                    components: self.components_at(index).to_vec(),
                });
            }
        }
        rows
    }

    fn too_large(&self) -> TypeFault {
        TypeFault::new(
            TypeRule::Tiling,
            "the type table",
            format_args!("{} types", self.nodes.len()),
            "a table the host can hold",
        )
    }

    /// The number of nodes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the table has no node.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The nodes, in index order.
    #[must_use]
    pub fn nodes(&self) -> &[TypeNode] {
        &self.nodes
    }

    /// The component lists of all nodes, end to end.
    #[must_use]
    pub fn component_table(&self) -> &[u32] {
        &self.components
    }

    /// The node at `index`.
    #[must_use]
    pub fn node(&self, index: u32) -> Option<&TypeNode> {
        self.nodes.get(wide(index))
    }

    /// Whether the table holds a node at `index` that is closed: no parameter
    /// is reachable from it, so it describes one type.
    #[must_use]
    pub fn is_closed(&self, index: u32) -> bool {
        self.closed.get(wide(index)) == Some(&true)
    }

    /// The components of the node at `index`, and none for an index past the
    /// table.
    #[must_use]
    pub fn components(&self, index: u32) -> &[u32] {
        self.components_at(wide(index))
    }

    fn components_at(&self, index: usize) -> &[u32] {
        self.nodes
            .get(index)
            .and_then(|node| {
                let first = wide(node.first);
                self.components
                    .get(first..first.saturating_add(wide(node.count)))
            })
            .unwrap_or(&[])
    }

    /// A copy of the table, or `None` when the host cannot hold one.
    pub(crate) fn try_clone(&self) -> Option<Self> {
        let mut nodes = Vec::new();
        nodes.try_reserve_exact(self.nodes.len()).ok()?;
        nodes.extend_from_slice(&self.nodes);
        let mut components = Vec::new();
        components.try_reserve_exact(self.components.len()).ok()?;
        components.extend_from_slice(&self.components);
        let mut closed = Vec::new();
        closed.try_reserve_exact(self.closed.len()).ok()?;
        closed.extend_from_slice(&self.closed);
        let mut depths = Vec::new();
        depths.try_reserve_exact(self.depths.len()).ok()?;
        depths.extend_from_slice(&self.depths);
        let mut order = Vec::new();
        order.try_reserve_exact(self.order.len()).ok()?;
        order.extend_from_slice(&self.order);
        Some(Self {
            nodes,
            components,
            closed,
            depths,
            order,
            program: self.program,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::indexing_slicing, clippy::unwrap_used)]

    use super::*;

    const fn node(form: u32, head: u32, first: u32, count: u32) -> TypeNode {
        TypeNode {
            form,
            head,
            first,
            count,
        }
    }

    fn rule(nodes: Vec<TypeNode>, components: Vec<u32>) -> TypeRule {
        TypeTable::new(nodes, components)
            .expect_err("the table breaks a rule")
            .rule
    }

    /// `I32` under `lists` nested lists.
    fn chain(lists: u32) -> (Vec<TypeNode>, Vec<u32>) {
        let mut nodes = vec![node(form::I32, 0, 0, 0)];
        let mut components = Vec::new();
        for below in 0..lists {
            nodes.push(node(form::LIST, 0, below, 1));
            components.push(below);
        }
        (nodes, components)
    }

    #[test]
    fn a_canonical_table_is_taken_and_read_back() {
        // `{List(I32) List(I32)}`, a record of two fields and a parameter.
        let nodes = vec![
            node(form::I32, 0, 0, 0),
            node(form::LIST, 0, 0, 1),
            node(form::TUPLE, 2, 1, 2),
            node(form::RECORD, 0, 3, 2),
            node(form::PARAM, MAX_FRAME_SLOTS - 1, 5, 0),
            node(form::RECORD, 0, 5, 2),
        ];
        let components = vec![0, 1, 1, 0, 1, 1, 0];
        let table = TypeTable::new(nodes.clone(), components.clone()).unwrap();
        assert_eq!(table.len(), 6);
        assert!(!table.is_empty());
        assert_eq!(table.nodes(), nodes);
        assert_eq!(table.component_table(), components);
        assert_eq!(table.components(0), [0_u32; 0]);
        assert_eq!(table.components(2), [1, 1]);
        assert_eq!(table.components(5), [1, 0]);
        assert_eq!(table.components(6), [0_u32; 0]);
        assert_eq!(table.node(3), Some(&nodes[3]));
        assert_eq!(table.node(6), None);
        assert_eq!(table.try_clone(), Some(table));

        let empty = TypeTable::new(Vec::new(), Vec::new()).unwrap();
        assert!(empty.is_empty());
        assert_eq!(&empty, TypeTable::empty());
        assert_eq!(TypeTable::default(), empty);
    }

    #[test]
    fn each_rule_refuses_its_vector() {
        let i32_node = node(form::I32, 0, 0, 0);
        // A form no code names.
        assert_eq!(
            rule(vec![node(form::COUNT, 0, 0, 0)], vec![]),
            TypeRule::Form
        );
        assert_eq!(rule(vec![node(u32::MAX, 0, 0, 0)], vec![]), TypeRule::Form);
        // A gap, an overlap, a count past the component table, and
        // components no node owns.
        let gap = vec![i32_node, node(form::LIST, 0, 1, 1)];
        assert_eq!(rule(gap, vec![0, 0]), TypeRule::Tiling);
        let overlap = vec![
            i32_node,
            node(form::LIST, 0, 0, 1),
            node(form::TUPLE, 1, 0, 1),
        ];
        assert_eq!(rule(overlap, vec![0, 1]), TypeRule::Tiling);
        let past = vec![i32_node, node(form::TUPLE, 3, 0, 3)];
        assert_eq!(rule(past, vec![0]), TypeRule::Tiling);
        let huge = vec![i32_node, node(form::TUPLE, u32::MAX, 0, u32::MAX)];
        assert_eq!(rule(huge, vec![0]), TypeRule::Tiling);
        assert_eq!(rule(vec![i32_node], vec![0]), TypeRule::Tiling);
        // A component that is its node, one that follows it, and one past
        // the table.
        assert_eq!(
            rule(vec![node(form::LIST, 0, 0, 1)], vec![0]),
            TypeRule::Order
        );
        let forward = vec![node(form::LIST, 0, 0, 1), node(form::I32, 0, 1, 0)];
        assert_eq!(rule(forward, vec![1]), TypeRule::Order);
        let unknown = vec![i32_node, node(form::LIST, 0, 0, 1)];
        assert_eq!(rule(unknown, vec![5]), TypeRule::Order);
        // A list with two components, and a scalar with one.
        let two = vec![i32_node, node(form::LIST, 0, 0, 2)];
        assert_eq!(rule(two, vec![0, 0]), TypeRule::Count);
        let scalar = vec![i32_node, node(form::U8, 0, 0, 1)];
        assert_eq!(rule(scalar, vec![0]), TypeRule::Count);
        let intent = vec![node(form::INTENT, 0, 0, 0)];
        assert_eq!(rule(intent, vec![]), TypeRule::Count);
        // A tuple whose head is not its count, a scalar with a head, a list
        // with one, and a parameter past the frame bound.
        let tuple = vec![i32_node, node(form::TUPLE, 3, 0, 1)];
        assert_eq!(rule(tuple, vec![0]), TypeRule::Head);
        assert_eq!(rule(vec![node(form::I32, 1, 0, 0)], vec![]), TypeRule::Head);
        let list = vec![i32_node, node(form::LIST, 7, 0, 1)];
        assert_eq!(rule(list, vec![0]), TypeRule::Head);
        let param = vec![node(form::PARAM, MAX_FRAME_SLOTS, 0, 0)];
        assert_eq!(rule(param, vec![]), TypeRule::Head);
        // One head row at two counts, and at two forms.
        let counts = vec![
            i32_node,
            node(form::RECORD, 0, 0, 2),
            node(form::RECORD, 0, 2, 1),
        ];
        assert_eq!(rule(counts, vec![0, 0, 0]), TypeRule::HeadRow);
        let forms = vec![
            node(form::ATOM_SINGLETON, 4, 0, 0),
            node(form::DECLARED, 4, 0, 0),
        ];
        assert_eq!(rule(forms, vec![]), TypeRule::HeadRow);
        // Two equal nodes.
        let equal = vec![
            i32_node,
            node(form::LIST, 0, 0, 1),
            node(form::I32, 0, 1, 0),
        ];
        assert_eq!(rule(equal, vec![0]), TypeRule::Distinct);
        let lists = vec![
            i32_node,
            node(form::LIST, 0, 0, 1),
            node(form::LIST, 0, 1, 1),
        ];
        assert_eq!(rule(lists, vec![0, 0]), TypeRule::Distinct);
        // 65 levels, and the 64 that are the limit.
        let (nodes, components) = chain(MAX_TYPE_DEPTH);
        assert_eq!(rule(nodes, components), TypeRule::Depth);
        let (nodes, components) = chain(MAX_TYPE_DEPTH - 1);
        assert!(TypeTable::new(nodes, components).is_ok());
    }

    #[test]
    fn a_fault_names_the_node_and_both_values() {
        let nodes = vec![node(form::I32, 0, 0, 0), node(form::LIST, 0, 0, 2)];
        let fault = TypeTable::new(nodes, vec![0, 0]).unwrap_err();
        assert_eq!(
            fault.to_string(),
            "the component count of type 1: found 2, wanted 1"
        );
        let nodes = vec![node(form::I32, 0, 0, 0), node(form::LIST, 0, 2, 1)];
        let fault = TypeTable::new(nodes, vec![0, 0, 0]).unwrap_err();
        assert_eq!(
            fault.to_string(),
            "the first component of type 1: found 2, which leaves a gap, wanted 0"
        );
        let fault = TypeTable::new(vec![node(form::PARAM, u32::MAX, 0, 0)], vec![])
            .unwrap_err();
        assert_eq!(
            fault.to_string(),
            "the head of type 0: found 4294967295, wanted a position below 65536"
        );
    }
}
