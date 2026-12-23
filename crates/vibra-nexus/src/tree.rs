//! The walk of a stored value into its structural tree
//! ([`vibra_ir::arena::tree`]): what the store holds of a result, for whoever
//! renders it at its checked type.
//!
//! The stepper and a linked process walk a result with this one function, and
//! the reader of the tree decides, with the checked type, which value it is.
//! A value two cells share is walked once for each cell that holds it, as an
//! encoding writes it, so a tree can have many more nodes than the store has
//! values. The walk therefore stops at a limit of nodes, [`NODE_LIMIT`] for
//! both executors, and a value past it has no tree: that is a failure of the
//! harness that asked, and no ending of the program.
//!
//! A float is read as its bits, but for a NaN, which is read as the one
//! canonical NaN of its width (`docs/spec/06-runtime.md`, "NaN"): the trees of
//! two NaNs are equal whatever their signs and payloads, so `assert.equal`
//! holds for them and a rendered result shows neither.

pub use vibra_ir::arena::tree::{Node, Tree};
use vibra_ir::arena::{class, kind};

use crate::{Cell, Store, StoreError};

/// The most nodes of a tree a harness walks. Each cell that holds a shared
/// value counts the nodes of that value again.
pub const NODE_LIMIT: usize = 1 << 20;

/// Why a value has no tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkError {
    /// The store does not hold the value as a value: a class or a kind the
    /// arena does not have, or a handle that names no live value.
    Fault,
    /// The tree has more nodes than the limit of the walk.
    Limit,
}

impl From<StoreError> for WalkError {
    fn from(_: StoreError) -> Self {
        Self::Fault
    }
}
/// Walks the value `root` holds in `store` into a tree of at most `limit`
/// nodes. The walk borrows: it takes and drops no reference.
///
/// # Errors
///
/// [`WalkError::Fault`] for a class or a kind the arena does not have and for
/// a handle that names no live value: what the tree would say of them is a
/// guess. [`WalkError::Limit`] for a value whose tree has more than `limit`
/// nodes, each cell that holds a shared value counted.
pub fn walk(store: &Store, root: Cell, limit: usize) -> Result<Tree, WalkError> {
    const UNWALKED: Node = Node::Scalar { class: 0, bits: 0 };
    if limit == 0 {
        return Err(WalkError::Limit);
    }
    let mut nodes = vec![UNWALKED];
    let mut pending = vec![(Tree::ROOT, root)];
    while let Some((place, cell)) = pending.pop() {
        let node = match cell.class {
            class::I32 | class::I64 => Node::Scalar {
                class: cell.class,
                bits: cell.bits,
            },
            // The sign and payload of a NaN are not observable (06 "NaN"):
            // whoever compares or renders a tree sees the one canonical NaN.
            class::F32 | class::F64 => Node::Scalar {
                class: cell.class,
                bits: crate::float::canonical(cell).bits,
            },
            class::REF => {
                let value = cell.as_ref().ok_or(WalkError::Fault)?;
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
                    | kind::WRAPPER
                    | kind::INTERFACE) => {
                        let first = nodes.len();
                        let len = store.len(value)?;
                        // Held to the limit before a node is made for a cell.
                        let room = limit.saturating_sub(first);
                        if usize::try_from(len).map_or(true, |len| len > room) {
                            return Err(WalkError::Limit);
                        }
                        for index in 0..len {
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
                    _ => return Err(WalkError::Fault),
                }
            }
            class::TYPE => Node::Type {
                index: cell.as_type().ok_or(WalkError::Fault)?,
            },
            _ => return Err(WalkError::Fault),
        };
        *nodes.get_mut(place).ok_or(WalkError::Fault)? = node;
    }
    Tree::new(nodes).ok_or(WalkError::Fault)
}
#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use vibra_ir::arena::STRIDE_CELLS;

    use super::*;
    use crate::Ref;

    const LIMIT: u64 = 64 * 1024 * 1024;

    /// The walk under the limit of a harness.
    fn walk(store: &Store, root: Cell) -> Result<Tree, WalkError> {
        super::walk(store, root, NODE_LIMIT)
    }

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

    /// 06 "NaN": "The sign and payload of a NaN MUST NOT be observable". A
    /// NaN is walked as the positive quiet NaN with a zero payload of its
    /// width, wherever it is held; a signed zero and an infinity keep their
    /// bits.
    #[test]
    fn a_nan_is_walked_as_the_one_canonical_nan_of_its_width() {
        let mut store = Store::new(LIMIT);
        for bits in [0x7FC0_0000, 0xFFC0_0000, 0x7F80_0001, 0xFFFF_FFFF_u64] {
            let tree = walk(&store, scalar(class::F32, bits)).unwrap();
            assert_eq!(
                tree.nodes(),
                [Node::Scalar {
                    class: class::F32,
                    bits: 0x7FC0_0000
                }],
                "{bits:#x}"
            );
        }
        for bits in [
            0x7FF8_0000_0000_0000,
            0xFFF8_0000_0000_0000,
            0x7FF0_0000_0000_0001,
            u64::MAX,
        ] {
            let tree = walk(&store, scalar(class::F64, bits)).unwrap();
            assert_eq!(
                tree.nodes(),
                [Node::Scalar {
                    class: class::F64,
                    bits: 0x7FF8_0000_0000_0000
                }],
                "{bits:#x}"
            );
        }
        for (class, bits) in [
            (class::F32, 1 << 31),
            (class::F32, 0xFF80_0000),
            (class::F64, 1 << 63),
            (class::F64, 0xFFF0_0000_0000_0000),
            // An integer with the bits of a NaN is that integer.
            (class::I64, u64::MAX),
            (class::I32, 0xFFC0_0000),
        ] {
            let tree = walk(&store, scalar(class, bits)).unwrap();
            assert_eq!(tree.nodes(), [Node::Scalar { class, bits }]);
        }
        // Held in an aggregate, each NaN is the one NaN and the tree of two
        // such aggregates is one tree.
        let pair = |store: &mut Store, nan_32: u64, nan_64: u64| {
            object(
                store,
                kind::TUPLE,
                0,
                &[scalar(class::F32, nan_32), scalar(class::F64, nan_64)],
            )
        };
        let left = pair(&mut store, 0xFFC0_0001, 0xFFF8_0000_0000_0001);
        let right = pair(&mut store, 0x7F80_0001, 0x7FF0_0000_0000_0001);
        let left = walk(&store, Cell::reference(left)).unwrap();
        assert_eq!(left, walk(&store, Cell::reference(right)).unwrap());
        assert_eq!(
            left.nodes()[1..],
            [
                Node::Scalar {
                    class: class::F32,
                    bits: 0x7FC0_0000
                },
                Node::Scalar {
                    class: class::F64,
                    bits: 0x7FF8_0000_0000_0000
                }
            ]
        );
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
    fn a_tree_past_the_limit_is_no_tree_and_a_shared_value_counts_for_each_cell() {
        let mut store = Store::new(LIMIT);
        assert_eq!(super::walk(&store, Cell::i32(1), 0), Err(WalkError::Limit));
        assert!(super::walk(&store, Cell::i32(1), 1).is_ok());
        // One list of three cells, held by both cells of a pair: nine nodes,
        // of which the store holds two objects.
        let list = object(
            &mut store,
            kind::LIST,
            0,
            &[Cell::i32(1), Cell::i32(2), Cell::i32(3)],
        );
        store.dup(list).unwrap();
        let pair = object(
            &mut store,
            kind::TUPLE,
            0,
            &[Cell::reference(list), Cell::reference(list)],
        );
        let live = store.live_size();
        let root = Cell::reference(pair);
        assert_eq!(super::walk(&store, root, 9).unwrap().nodes().len(), 9);
        for limit in [1, 2, 3, 5, 6, 8] {
            assert_eq!(
                super::walk(&store, root, limit),
                Err(WalkError::Limit),
                "{limit}"
            );
        }
        assert_eq!(store.live_size(), live);
        // A fault below the limit is a fault, and one past it is not reached.
        let held = store.new_text(kind::STR, "held").unwrap();
        let stale = object(&mut store, kind::TUPLE, 0, &[Cell::reference(held)]);
        store.release(held).unwrap();
        let stale = Cell::reference(stale);
        assert_eq!(super::walk(&store, stale, 2), Err(WalkError::Fault));
        assert_eq!(super::walk(&store, stale, 1), Err(WalkError::Limit));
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
    fn a_descriptor_is_a_leaf_that_names_its_index_wherever_it_is_held() {
        let mut store = Store::new(LIMIT);
        assert_eq!(
            walk(&store, Cell::descriptor(7)).unwrap().nodes(),
            [Node::Type { index: 7 }]
        );
        let pair = object(
            &mut store,
            kind::TUPLE,
            0,
            &[Cell::descriptor(0), Cell::descriptor(u32::MAX)],
        );
        let live = store.live_size();
        let tree = walk(&store, Cell::reference(pair)).unwrap();
        assert_eq!(
            tree.nodes()[1..],
            [Node::Type { index: 0 }, Node::Type { index: u32::MAX }]
        );
        // A descriptor is a scalar for release: the object alone is freed.
        assert_eq!(store.live_size(), live);
        store.release(pair).unwrap();
        assert_eq!(store.live_size(), 0);
    }

    #[test]
    fn what_the_arena_does_not_have_is_a_fault_and_never_a_node() {
        let mut store = Store::new(LIMIT);
        assert_eq!(walk(&store, scalar(6, 0)), Err(WalkError::Fault));
        // A descriptor whose index is no index of any table.
        assert_eq!(
            walk(&store, scalar(class::TYPE, 1 << 32)),
            Err(WalkError::Fault)
        );
        assert_eq!(walk(&store, scalar(255, 7)), Err(WalkError::Fault));
        // A reference to nothing, and one to a released value.
        assert_eq!(walk(&store, scalar(class::REF, 0)), Err(WalkError::Fault));
        let text = store.new_text(kind::STR, "gone").unwrap();
        store.release(text).unwrap();
        assert_eq!(walk(&store, Cell::reference(text)), Err(WalkError::Fault));
        // A kind after the last one, in the cells layout.
        let unknown = store.alloc(13, STRIDE_CELLS, 0, 0).unwrap();
        assert_eq!(
            walk(&store, Cell::reference(unknown)),
            Err(WalkError::Fault)
        );
        // A stale handle below a live object.
        let held = store.new_text(kind::STR, "held").unwrap();
        let tuple = object(&mut store, kind::TUPLE, 0, &[Cell::reference(held)]);
        store.release(held).unwrap();
        assert_eq!(walk(&store, Cell::reference(tuple)), Err(WalkError::Fault));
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
