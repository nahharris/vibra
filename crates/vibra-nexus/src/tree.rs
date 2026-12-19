//! The structural tree of a stored value: what one walk of the store gives of
//! a result, for whoever renders it at its checked type.
//!
//! A stored value carries its class and its kind and no nominal identity, so
//! the tree says what the store holds and nothing of what it means: a scalar
//! by class and bits, an object by kind, variant index and cells, text and
//! bytes by content, and a function, a plan or a grant by kind alone. The
//! stepper and a linked process walk a result with this one function, and the
//! reader of the tree decides, with the checked type, which value it is.
//!
//! A tree is flat: its nodes are in one list and an object names its cells by
//! their places in it. Walking, comparing and dropping a value nested to any
//! depth therefore uses no stack. A value two cells share is walked once for
//! each, as an encoding writes it.

use std::ops::Range;

use vibra_ir::arena::{class, kind};

use crate::{Cell, Store, StoreError};

/// One node of a [`Tree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// A scalar: the class byte of `vibra_ir::arena::class` and the bits.
    Scalar {
        /// The class byte.
        class: u8,
        /// The bits of the cell.
        bits: u64,
    },
    /// A value of the cells layout that is not sealed: a tuple, a list, a
    /// dict, a record, a variant or a wrapper.
    Object {
        /// The kind code of `vibra_ir::arena::kind`.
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
}

/// The structural tree of one value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// The place of the walked value itself in [`Tree::nodes`].
    pub const ROOT: usize = 0;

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

/// Walks the value `root` holds in `store`. The walk borrows: it takes and
/// drops no reference.
///
/// # Errors
///
/// [`StoreError::Fault`] for a class or a kind the arena does not have and for
/// a handle that names no live value: what the tree would say of them is a
/// guess.
pub fn walk(store: &Store, root: Cell) -> Result<Tree, StoreError> {
    const UNWALKED: Node = Node::Scalar { class: 0, bits: 0 };
    let mut nodes = vec![UNWALKED];
    let mut pending = vec![(Tree::ROOT, root)];
    while let Some((place, cell)) = pending.pop() {
        let node = match cell.class {
            class::I32 | class::I64 | class::F32 | class::F64 => Node::Scalar {
                class: cell.class,
                bits: cell.bits,
            },
            class::REF => {
                let value = cell.as_ref().ok_or(StoreError::Fault)?;
                match store.kind(value)? {
                    kind @ (kind::ATOM | kind::STR) => Node::Text {
                        kind,
                        text: store.text(value)?,
                    },
                    kind @ kind::BYTES => Node::Bytes {
                        kind,
                        bytes: store.byte_values(value)?,
                    },
                    kind @ (kind::TUPLE
                    | kind::LIST
                    | kind::DICT
                    | kind::RECORD
                    | kind::VARIANT
                    | kind::WRAPPER) => {
                        let first = nodes.len();
                        for index in 0..store.len(value)? {
                            pending.push((nodes.len(), store.cell(value, index)?));
                            nodes.push(UNWALKED);
                        }
                        Node::Object {
                            kind,
                            variant: store.variant(value)?,
                            cells: first..nodes.len(),
                        }
                    }
                    kind @ (kind::FUNCTION | kind::GRANT | kind::PLAN) => {
                        Node::Opaque { kind }
                    }
                    _ => return Err(StoreError::Fault),
                }
            }
            _ => return Err(StoreError::Fault),
        };
        *nodes.get_mut(place).ok_or(StoreError::Fault)? = node;
    }
    Ok(Tree { nodes })
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use vibra_ir::arena::STRIDE_CELLS;

    use super::*;
    use crate::Ref;

    const LIMIT: u64 = 64 * 1024 * 1024;

    fn object(store: &mut Store, kind: u8, variant: u32, cells: &[Cell]) -> Ref {
        let len = u32::try_from(cells.len()).unwrap();
        let value = store.alloc(kind, STRIDE_CELLS, len, variant).unwrap();
        for (index, cell) in (0..len).zip(cells) {
            store.set_cell(value, index, *cell).unwrap();
        }
        value
    }

    fn scalar(class: u8, bits: u64) -> Cell {
        Cell { class, bits }
    }

    #[test]
    fn a_scalar_is_its_class_and_its_bits() {
        let store = Store::new(LIMIT);
        for (class, bits) in [
            (class::I32, 0),
            (class::I32, 255),
            (class::I64, u64::MAX),
            (class::F32, u64::from(1.5_f32.to_bits())),
            (class::F64, f64::NAN.to_bits()),
        ] {
            let tree = walk(&store, scalar(class, bits)).unwrap();
            assert_eq!(tree.nodes(), [Node::Scalar { class, bits }]);
        }
    }

    #[test]
    fn text_and_bytes_are_their_content() {
        let mut store = Store::new(LIMIT);
        for kind in [kind::STR, kind::ATOM] {
            let value = store.new_text(kind, "é\n\u{1F600}").unwrap();
            assert_eq!(
                walk(&store, Cell::reference(value)).unwrap().nodes(),
                [Node::Text {
                    kind,
                    text: "é\n\u{1F600}".to_owned()
                }]
            );
        }
        let empty = store.new_text(kind::STR, "").unwrap();
        assert_eq!(
            walk(&store, Cell::reference(empty))
                .unwrap()
                .node(Tree::ROOT),
            Some(&Node::Text {
                kind: kind::STR,
                text: String::new()
            })
        );
        let bytes = store.new_bytes(kind::BYTES, &[0, 255, 7]).unwrap();
        assert_eq!(
            walk(&store, Cell::reference(bytes)).unwrap().nodes(),
            [Node::Bytes {
                kind: kind::BYTES,
                bytes: vec![0, 255, 7]
            }]
        );
    }

    #[test]
    fn an_object_is_its_kind_its_variant_and_its_cells_in_order() {
        let mut store = Store::new(LIMIT);
        let text = store.new_text(kind::STR, "x").unwrap();
        let inner = object(
            &mut store,
            kind::VARIANT,
            3,
            &[Cell::i32(7), Cell::reference(text)],
        );
        let empty = object(&mut store, kind::LIST, 0, &[]);
        let outer = object(
            &mut store,
            kind::RECORD,
            0,
            &[Cell::reference(inner), Cell::i64(9), Cell::reference(empty)],
        );
        let live = store.live_size();
        let tree = walk(&store, Cell::reference(outer)).unwrap();
        assert_eq!(
            store.live_size(),
            live,
            "the walk takes and drops no reference"
        );
        assert_eq!(
            tree.nodes(),
            [
                Node::Object {
                    kind: kind::RECORD,
                    variant: 0,
                    cells: 1..4
                },
                Node::Object {
                    kind: kind::VARIANT,
                    variant: 3,
                    cells: 4..6
                },
                Node::Scalar {
                    class: class::I64,
                    bits: 9
                },
                Node::Object {
                    kind: kind::LIST,
                    variant: 0,
                    cells: 4..4
                },
                Node::Scalar {
                    class: class::I32,
                    bits: 7
                },
                Node::Text {
                    kind: kind::STR,
                    text: "x".to_owned()
                },
            ]
        );
        for kind in [kind::TUPLE, kind::DICT, kind::WRAPPER] {
            let value = object(&mut store, kind, 0, &[Cell::i32(1)]);
            assert_eq!(
                walk(&store, Cell::reference(value))
                    .unwrap()
                    .node(Tree::ROOT),
                Some(&Node::Object {
                    kind,
                    variant: 0,
                    cells: 1..2
                })
            );
        }
    }

    #[test]
    fn a_shared_value_is_walked_once_for_each_cell_that_holds_it() {
        let mut store = Store::new(LIMIT);
        let text = store.new_text(kind::STR, "twice").unwrap();
        store.dup(text).unwrap();
        let pair = object(
            &mut store,
            kind::TUPLE,
            0,
            &[Cell::reference(text), Cell::reference(text)],
        );
        let tree = walk(&store, Cell::reference(pair)).unwrap();
        let twice = Node::Text {
            kind: kind::STR,
            text: "twice".to_owned(),
        };
        assert_eq!(tree.nodes()[1..], [twice.clone(), twice]);
    }

    #[test]
    fn a_function_a_plan_and_a_grant_are_their_kind_alone() {
        let mut store = Store::new(LIMIT);
        let captured = store.new_text(kind::STR, "captured").unwrap();
        let function = object(
            &mut store,
            kind::FUNCTION,
            0,
            &[
                Cell::i64(1),
                Cell::i64(2),
                Cell::i64(0),
                Cell::reference(captured),
            ],
        );
        let plan = store.plan(1, 2, &[Cell::i32(17)]).unwrap();
        let grant = store.seal_grant(0).unwrap();
        for (value, kind) in [
            (function, kind::FUNCTION),
            (plan, kind::PLAN),
            (grant, kind::GRANT),
        ] {
            assert_eq!(
                walk(&store, Cell::reference(value)).unwrap().nodes(),
                [Node::Opaque { kind }]
            );
        }
    }

    #[test]
    fn what_the_arena_does_not_have_is_a_fault_and_never_a_node() {
        let mut store = Store::new(LIMIT);
        assert_eq!(walk(&store, scalar(5, 0)), Err(StoreError::Fault));
        assert_eq!(walk(&store, scalar(255, 7)), Err(StoreError::Fault));
        // A reference to nothing, and one to a released value.
        assert_eq!(walk(&store, scalar(class::REF, 0)), Err(StoreError::Fault));
        let text = store.new_text(kind::STR, "gone").unwrap();
        store.release(text).unwrap();
        assert_eq!(walk(&store, Cell::reference(text)), Err(StoreError::Fault));
        // A kind after the last one, in the cells layout.
        let unknown = store.alloc(12, STRIDE_CELLS, 0, 0).unwrap();
        assert_eq!(
            walk(&store, Cell::reference(unknown)),
            Err(StoreError::Fault)
        );
        // A stale handle below a live object.
        let held = store.new_text(kind::STR, "held").unwrap();
        let tuple = object(&mut store, kind::TUPLE, 0, &[Cell::reference(held)]);
        store.release(held).unwrap();
        assert_eq!(walk(&store, Cell::reference(tuple)), Err(StoreError::Fault));
    }

    #[test]
    fn a_value_nested_to_any_depth_is_walked_compared_and_dropped_with_no_stack() {
        const DEPTH: usize = 200_000;
        let mut store = Store::new(LIMIT);
        let mut value = object(&mut store, kind::LIST, 0, &[]);
        for _ in 0..DEPTH {
            value = object(&mut store, kind::LIST, 0, &[Cell::reference(value)]);
        }
        let tree = walk(&store, Cell::reference(value)).unwrap();
        assert_eq!(tree.nodes().len(), DEPTH + 1);
        assert_eq!(tree, tree.clone());
        drop(tree);
        store.release(value).unwrap();
        assert_eq!(store.live_size(), 0);
    }
}
