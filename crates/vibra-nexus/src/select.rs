//! The implementation table of a context, and the selection of a row.
//!
//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Selection and dynamic
//! dispatch", is the design. A row keys one implementation of an interface by
//! the type of the receiver and those of the interface's positional
//! arguments: nodes of the type table open in the row's binders. Selection
//! matches the closed nodes of a call's descriptors against the keys of every
//! row of the interface. The one row that matches fixes a node for each of its
//! binders, and those are what the selected member takes in front of its own
//! operands, and what its choices are instantiated over.
//!
//! [`Implementations::new`] holds a table to what a match reads: every key
//! and choice is a node of the program's part of the type table and is open
//! in at most the row's binders, every binder is fixed by a key, and the
//! members of a row ascend. The verifier of the execution IR holds a program
//! to more (its rule VI1); the stepper installs a table from a verified
//! program and the bridge from the object it admitted.
//!
//! [`Context::select`](crate::Context::select) writes the member as a function
//! value or the choice as a descriptor. No row, or two, is a defect of the
//! program: the checker gives one implementation to each key.

use std::fmt;

use crate::MAX_FRAME_SLOTS;
use crate::types::{TypeTable, form};

/// The entry of one member of a row: a function with an environment, the
/// size of its frame and its operand count, as a function value records them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Member {
    /// The member, by its number in the interface.
    pub member: u32,
    /// The function.
    pub function: u32,
    /// The slots of its frame.
    pub slots: u32,
    /// The operands it takes.
    pub params: u32,
}

/// One row of the table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Implementation {
    /// The interface: a number its rows share.
    pub interface: u32,
    /// The number of binders the keys are open in.
    pub binders: u32,
    /// The receiver key.
    pub receiver: u32,
    /// The keys of the positional arguments.
    pub arguments: Vec<u32>,
    /// The choices, one for each associated type of the interface.
    pub choices: Vec<u32>,
    /// The members, by ascending member number.
    pub members: Vec<Member>,
}

/// Why a table is none: the row and what of it breaks the rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImplementationFault {
    /// The row, by position.
    pub row: usize,
    /// What breaks the rule.
    pub what: String,
}

impl fmt::Display for ImplementationFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "implementation {}: {}", self.row, self.what)
    }
}

/// The part of a selected row that [`Context::select`](crate::Context::select)
/// writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The entry of the member of this number, as a function value.
    Member(u32),
    /// The choice at this position, as a descriptor.
    Choice(u32),
}

/// Why a selection found no row: what verification and the checker rule out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectError {
    /// No row of the interface matches the descriptors.
    Missing,
    /// Two rows match them.
    Ambiguous,
    /// A descriptor or a key the table does not hold, a count of argument
    /// descriptors other than the row's, or a member or choice the row does
    /// not have.
    Fault,
}

/// What a selection found: the row, and the node each of its binders is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected<'t> {
    /// The row.
    pub row: &'t Implementation,
    /// The closed node of each binder, in binder order.
    pub binders: Vec<u32>,
    /// The number of node pairs the match compared, over every row tried.
    pub walked: u64,
}

/// An implementation table that a match can read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Implementations {
    rows: Vec<Implementation>,
    /// For each choice of each row, in row order, the arity of its node: one
    /// more than the highest binder it mentions.
    choice_arities: Vec<Vec<u32>>,
}

static EMPTY: Implementations = Implementations {
    rows: Vec::new(),
    choice_arities: Vec::new(),
};

fn wide(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

/// For each node of the program's part of `types`, one more than the
/// highest parameter position reachable from it, and zero for a closed node.
fn arities(types: &TypeTable) -> Vec<u32> {
    let mut arities: Vec<u32> = Vec::with_capacity(types.program_len());
    for (index, node) in types.nodes().iter().take(types.program_len()).enumerate() {
        let own = if node.form == form::PARAM {
            node.head.saturating_add(1)
        } else {
            0
        };
        let arity = types
            .components(u32::try_from(index).unwrap_or(u32::MAX))
            .iter()
            .filter_map(|component| arities.get(wide(*component)))
            .fold(own, |arity, below| arity.max(*below));
        arities.push(arity);
    }
    arities
}

impl Implementations {
    /// The table of `rows` over the type table `types`.
    ///
    /// # Errors
    ///
    /// The first row, in order, that names a node past the program's part of
    /// `types`, is open in a binder it does not have or in more than a frame
    /// holds, leaves a binder no key fixes, or lists its members out of
    /// ascending order.
    pub fn new(
        rows: Vec<Implementation>,
        types: &TypeTable,
    ) -> Result<Self, ImplementationFault> {
        let arity_of = arities(types);
        let mut choice_arities = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            let fault = |what: String| ImplementationFault { row: index, what };
            if row.binders > MAX_FRAME_SLOTS {
                return Err(fault(format!(
                    "{} binders, past the {MAX_FRAME_SLOTS} a frame holds",
                    row.binders
                )));
            }
            let keys = std::iter::once(&row.receiver).chain(&row.arguments);
            for node in keys.clone().chain(&row.choices) {
                match arity_of.get(wide(*node)) {
                    None => {
                        return Err(fault(format!(
                            "type {node}, which the program does not hold"
                        )));
                    }
                    Some(arity) if *arity > row.binders => {
                        return Err(fault(format!(
                            "type {node}, open in {arity} binders, past its {}",
                            row.binders
                        )));
                    }
                    Some(_) => {}
                }
            }
            let mut fixed = vec![false; wide(row.binders)];
            let mut work: Vec<u32> = keys.copied().collect();
            // As in TypeTable::canonical, admission needs no random seed.
            let mut seen = std::collections::BTreeSet::new();
            while let Some(node) = work.pop() {
                if !seen.insert(node) {
                    continue;
                }
                if let Some(found) = types.node(node)
                    && found.form == form::PARAM
                    && let Some(place) = fixed.get_mut(wide(found.head))
                {
                    *place = true;
                }
                work.extend_from_slice(types.components(node));
            }
            if let Some(binder) = fixed.iter().position(|fixed| !fixed) {
                return Err(fault(format!("binder {binder}, which no key fixes")));
            }
            if row.members.windows(2).any(
                |pair| matches!(pair, [left, right] if left.member >= right.member),
            ) {
                return Err(fault("members out of ascending order".to_owned()));
            }
            choice_arities.push(
                row.choices
                    .iter()
                    .map(|choice| arity_of.get(wide(*choice)).copied().unwrap_or(0))
                    .collect(),
            );
        }
        Ok(Self {
            rows,
            choice_arities,
        })
    }

    /// The table of a program without an implementation.
    #[must_use]
    pub fn empty() -> &'static Self {
        &EMPTY
    }

    /// The rows, in order.
    #[must_use]
    pub fn rows(&self) -> &[Implementation] {
        &self.rows
    }

    /// Whether the table has no row.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The arity of the choice `choice` of the row at `row`.
    #[must_use]
    pub fn choice_arity(&self, row: usize, choice: u32) -> Option<u32> {
        self.choice_arities.get(row)?.get(wide(choice)).copied()
    }

    /// The one row of `interface` whose receiver key matches the closed node
    /// `receiver` and whose positional keys match the closed nodes
    /// `arguments`, in `types`.
    ///
    /// # Errors
    ///
    /// [`SelectError::Missing`] when no row matches, [`SelectError::Ambiguous`]
    /// when two do, and [`SelectError::Fault`] for a descriptor that is no
    /// closed node of `types` or an argument count other than a row's.
    pub fn select(
        &self,
        types: &TypeTable,
        interface: u32,
        receiver: u32,
        arguments: &[u32],
    ) -> Result<(usize, Selected<'_>), SelectError> {
        if std::iter::once(&receiver)
            .chain(arguments)
            .any(|node| !types.is_closed(*node))
        {
            return Err(SelectError::Fault);
        }
        let mut walked = 0_u64;
        let mut found: Option<(usize, Vec<u32>)> = None;
        for (index, row) in self.rows.iter().enumerate() {
            if row.interface != interface {
                continue;
            }
            if row.arguments.len() != arguments.len() {
                return Err(SelectError::Fault);
            }
            let mut bound: Vec<Option<u32>> = vec![None; wide(row.binders)];
            let keys = std::iter::once(&row.receiver).chain(&row.arguments);
            let targets = std::iter::once(&receiver).chain(arguments);
            let mut all = true;
            for (key, target) in keys.zip(targets) {
                if !matches(types, *key, *target, &mut bound, &mut walked)? {
                    all = false;
                    break;
                }
            }
            if !all {
                continue;
            }
            let binders: Option<Vec<u32>> = bound.into_iter().collect();
            let binders = binders.ok_or(SelectError::Fault)?;
            if found.is_some() {
                return Err(SelectError::Ambiguous);
            }
            found = Some((index, binders));
        }
        let (index, binders) = found.ok_or(SelectError::Missing)?;
        let row = self.rows.get(index).ok_or(SelectError::Fault)?;
        Ok((
            index,
            Selected {
                row,
                binders,
                walked,
            },
        ))
    }
}

/// Whether the closed node `target` is the node `pattern` with a node in
/// place of each binder, binding each binder `bound` does not hold yet. Each
/// pair of nodes compared adds one to `walked`.
fn matches(
    types: &TypeTable,
    pattern: u32,
    target: u32,
    bound: &mut [Option<u32>],
    walked: &mut u64,
) -> Result<bool, SelectError> {
    let mut work = vec![(pattern, target)];
    while let Some((pattern, target)) = work.pop() {
        *walked = walked.saturating_add(1);
        // One type has one index, so a closed key is equal or not.
        if types.is_closed(pattern) {
            if pattern != target {
                return Ok(false);
            }
            continue;
        }
        let key = types.node(pattern).ok_or(SelectError::Fault)?;
        if key.form == form::PARAM {
            let place = bound.get_mut(wide(key.head)).ok_or(SelectError::Fault)?;
            match place {
                Some(node) if *node != target => return Ok(false),
                Some(_) => {}
                None => *place = Some(target),
            }
            continue;
        }
        let node = types.node(target).ok_or(SelectError::Fault)?;
        if (node.form, node.head, node.count) != (key.form, key.head, key.count) {
            return Ok(false);
        }
        let pairs = types.components(pattern).iter().copied();
        work.extend(pairs.zip(types.components(target).iter().copied()));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::indexing_slicing, clippy::unwrap_used)]

    use super::*;
    use crate::types::TypeNode;

    const fn node(form: u32, head: u32, first: u32, count: u32) -> TypeNode {
        TypeNode {
            form,
            head,
            first,
            count,
        }
    }

    /// `U8` (0), `U16` (1), `I32` (2), the first binder (3), a list of it
    /// (4), `List(U8)` (5), a pair of the binder (6), `Tuple(U8, U16)` (7).
    fn table() -> TypeTable {
        TypeTable::new(
            vec![
                node(form::U8, 0, 0, 0),
                node(form::U16, 0, 0, 0),
                node(form::I32, 0, 0, 0),
                node(form::PARAM, 0, 0, 0),
                node(form::LIST, 0, 0, 1),
                node(form::LIST, 0, 1, 1),
                node(form::TUPLE, 2, 2, 2),
                node(form::TUPLE, 2, 4, 2),
            ],
            vec![3, 0, 3, 3, 0, 1],
        )
        .unwrap()
    }

    fn row(
        binders: u32,
        receiver: u32,
        arguments: &[u32],
        choices: &[u32],
    ) -> Implementation {
        Implementation {
            interface: 0,
            binders,
            receiver,
            arguments: arguments.to_vec(),
            choices: choices.to_vec(),
            members: vec![Member {
                member: 0,
                function: 1,
                slots: 2,
                params: 0,
            }],
        }
    }

    #[test]
    fn two_keys_sharing_a_receiver_select_two_rows_and_two_choices() {
        // `Read(U8)` and `Read(U16)` for the receiver `I32`, whose choices are
        // `U8` and `U16`.
        let types = table();
        let rows = vec![row(0, 2, &[0], &[0]), row(0, 2, &[1], &[1])];
        let table = Implementations::new(rows, &types).unwrap();
        let (first, selected) = table.select(&types, 0, 2, &[0]).unwrap();
        assert_eq!((first, selected.row.choices.as_slice()), (0, &[0][..]));
        let (second, selected) = table.select(&types, 0, 2, &[1]).unwrap();
        assert_eq!((second, selected.row.choices.as_slice()), (1, &[1][..]));
        assert_eq!(
            table.select(&types, 0, 2, &[2]).unwrap_err(),
            SelectError::Missing
        );
    }

    #[test]
    fn a_binder_is_fixed_by_its_key_and_held_to_one_node() {
        let types = table();
        // `List(T)`, and `(T, T)`.
        let rows = vec![row(1, 4, &[], &[3]), row(1, 6, &[], &[])];
        let table = Implementations::new(rows, &types).unwrap();
        let (index, selected) = table.select(&types, 0, 5, &[]).unwrap();
        assert_eq!((index, selected.binders), (0, vec![0]));
        assert!(selected.walked >= 2);
        assert_eq!(table.choice_arity(0, 0), Some(1));
        // `(U8, U16)` is no pair of one type.
        assert_eq!(
            table.select(&types, 0, 7, &[]).unwrap_err(),
            SelectError::Missing
        );
        // An open descriptor is a fault, and so is an argument too many.
        assert_eq!(
            table.select(&types, 0, 3, &[]).unwrap_err(),
            SelectError::Fault
        );
        assert_eq!(
            table.select(&types, 0, 5, &[0]).unwrap_err(),
            SelectError::Fault
        );
    }

    #[test]
    fn two_rows_that_match_and_an_invalid_binder_are_refused() {
        let types = table();
        // `List(T)` and `List(U8)` both match `List(U8)`.
        let rows = vec![row(1, 4, &[], &[]), row(0, 5, &[], &[])];
        let table = Implementations::new(rows, &types).unwrap();
        assert_eq!(
            table.select(&types, 0, 5, &[]).unwrap_err(),
            SelectError::Ambiguous
        );
        // A key open in a binder the row does not have, a binder no key
        // fixes, a node past the table, and members out of order.
        for (rows, what) in [
            (vec![row(0, 4, &[], &[])], "open in 1 binders"),
            (vec![row(1, 2, &[], &[3])], "binder 0"),
            (vec![row(0, 9, &[], &[])], "type 9"),
        ] {
            let fault = Implementations::new(rows, &types).unwrap_err();
            assert!(fault.to_string().contains(what), "{fault}");
        }
        let mut unordered = row(0, 2, &[], &[]);
        unordered.members.push(unordered.members[0]);
        let fault = Implementations::new(vec![unordered], &types).unwrap_err();
        assert!(fault.to_string().contains("ascending"), "{fault}");
    }
}
