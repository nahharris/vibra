//! The structural tree of a stored value: what one walk of a value arena
//! gives of a result, for whoever renders it at its checked type.
//!
//! A stored value carries its class and its kind and no nominal identity, so
//! the tree says what the arena holds and nothing of what it means: a scalar
//! by class and bits, an object by kind, variant index and cells, text and
//! bytes by content, a function, a plan or a grant by kind alone, and a type
//! descriptor by the index it holds. The
//! runtime walks a value into a tree, a harness process writes the tree into
//! its private frame, and the reader of the frame decides, with the checked
//! type, which value it is. The type is here because those three depend on
//! `vibra-ir` and not on each other.
//!
//! A tree is flat: its nodes are in one list and an object names its cells by
//! their places in it. Walking, comparing and dropping a value nested to any
//! depth therefore uses no stack.

use std::ops::Range;

/// One node of a [`Tree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// A scalar: the class byte of [`super::class`] and the bits.
    Scalar {
        /// The class byte.
        class: u8,
        /// The bits of the cell.
        bits: u64,
    },
    /// A value of the cells layout that is not sealed: a tuple, a list, a
    /// dict, a record, a variant or a wrapper.
    Object {
        /// The kind code of [`super::kind`].
        kind: u8,
        /// The variant word: the case index of a variant.
        variant: u32,
        /// The places of the cells in [`Tree::nodes`], in order.
        cells: Range<usize>,
    },
    /// A value of the chars layout, a `Str` or an atom, by its content.
    Text {
        /// The kind code.
        kind: u8,
        /// The scalars, as text.
        text: String,
    },
    /// A value of the bytes layout, by its content.
    Bytes {
        /// The kind code.
        kind: u8,
        /// The bytes.
        bytes: Vec<u8>,
    },
    /// A function, a plan or a grant: its kind, and nothing it holds.
    Opaque {
        /// The kind code.
        kind: u8,
    },
    /// A type descriptor: a cell of the class [`super::class::TYPE`], by the
    /// index it holds into the type table of its context.
    Type {
        /// The index of the node.
        index: u32,
    },
}

/// A node of the type table of a context that its program does not hold: one
/// the context interned when it instantiated an open node. A walk gives the
/// rows the descriptor leaves of a tree reach, in index order, beside the
/// tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeRow {
    /// The index of the node in the table of its context, which is at or
    /// past the number of nodes of the program.
    pub index: u32,
    /// The code of its form.
    pub form: u32,
    /// Its head.
    pub head: u32,
    /// Its components, each an index below its own.
    pub components: Vec<u32>,
}

/// The structural tree of one value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// The place of the walked value itself in [`Tree::nodes`].
    pub const ROOT: usize = 0;

    /// The tree of `nodes`, when they are one: the value at [`Tree::ROOT`],
    /// and every other node a cell of exactly one object, the cells of the
    /// objects side by side in the order the objects are met from the root.
    /// `None` for a list that is none, which is what a walk never gives:
    /// no node, a cell outside the list, a node no object holds, and a node
    /// two objects hold.
    #[must_use]
    pub fn new(nodes: Vec<Node>) -> Option<Self> {
        // The cells of the objects partition the places after the root. They
        // need not be in order of place, so each place is counted.
        let mut held = vec![false; nodes.len()];
        *held.get_mut(Self::ROOT)? = true;
        for node in &nodes {
            if let Node::Object { cells, .. } = node {
                if cells.start > cells.end {
                    return None;
                }
                for place in held.get_mut(cells.clone())? {
                    if std::mem::replace(place, true) {
                        return None;
                    }
                }
            }
        }
        held.iter().all(|held| *held).then_some(Self { nodes })
    }

    /// Every node: the walked value at [`Tree::ROOT`], and the cells of each
    /// object side by side.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The node at `place`.
    #[must_use]
    pub fn node(&self, place: usize) -> Option<&Node> {
        self.nodes.get(place)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const fn scalar(bits: u64) -> Node {
        Node::Scalar { class: 0, bits }
    }

    const fn object(cells: Range<usize>) -> Node {
        Node::Object {
            kind: 3,
            variant: 0,
            cells,
        }
    }

    #[test]
    fn a_list_of_nodes_is_a_tree_when_every_node_is_held_once() {
        for nodes in [
            vec![scalar(1)],
            vec![object(1..1)],
            vec![object(1..3), scalar(1), object(3..4), scalar(2)],
            // The cells of the second object come before those of the first.
            vec![
                object(1..3),
                object(4..5),
                object(3..4),
                scalar(1),
                scalar(2),
            ],
        ] {
            let tree = Tree::new(nodes.clone()).unwrap();
            assert_eq!(tree.nodes(), nodes);
        }
    }

    #[test]
    fn a_list_no_walk_gives_is_no_tree() {
        #[allow(clippy::reversed_empty_ranges)]
        let backwards = object(2..1);
        for nodes in [
            // No node.
            vec![],
            // A node no object holds.
            vec![scalar(1), scalar(2)],
            // A cell outside the list.
            vec![object(1..2)],
            // A node two objects hold, the root included.
            vec![object(0..1)],
            vec![object(1..3), object(2..3), scalar(1)],
            vec![backwards, scalar(1), scalar(2)],
        ] {
            assert_eq!(Tree::new(nodes.clone()), None, "{nodes:?}");
        }
    }
}
