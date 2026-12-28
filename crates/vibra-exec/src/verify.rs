//! The verifier: what must hold of a [`Program`] before anything executes it.
//!
//! The rules are numbered so a failing program, a test, and the design
//! (`docs/roadmap/nexus/design.md`, "Verification rules") name the same thing:
//!
//! - **V1** the program has a function; the entry names a function with no
//!   environment and one parameter for each entry parameter of the program;
//!   every module-value initializer names a function with no parameter
//!   and no environment; and each optional entry parameter carries the two
//!   variant indices of an `Option`, `0` and `1` in either order;
//! - **V2** every function has a block, every block is reachable from block
//!   `0`, and the frame holds the function's entry slots and at most
//!   [`MAX_SLOTS`] slots. Every borrowed operand list fits the frame even with
//!   repeats: those of an intrinsic, an instantiation, a selection, a
//!   test-world member and a host operation;
//! - **V3** every block, slot, function, constant, module value, origin, and
//!   registry row an instruction or terminator names exists;
//! - **V4** a direct call names a function without an environment and passes
//!   exactly its parameters, as does a plan at construction; an await
//!   borrows a plan and supplies no further arguments; a function value
//!   names a function with an environment; a
//!   scalar operation passes exactly its operands, and so does an intrinsic
//!   of a row of [`crate::INTRINSIC_ROWS`]; no build names a sealed kind;
//!   a wrapper build takes exactly one cell;
//!   every parameter of the entry holds a reference; and every operand,
//!   branch or switch selector, object read, indirect callee, and direct call
//!   argument agrees with the cell class required of it across copies, moves,
//!   transfers, and control-flow joins. A type descriptor is a class of its
//!   own: it is no scalar, no integer, no reference, no object, no plan, and
//!   no value that is compared;
//! - **VT1** the type table satisfies the canonical rules of
//!   `docs/roadmap/v0.0.3/m1/design/descriptors.md`: every component and
//!   head row a node names exists, each head row is canonical and stands
//!   once, every component precedes its node, each node has the component
//!   count and the head its form or its head row fixes, a parameter's
//!   position is below [`crate::MAX_TYPE_PARAMS`], no node nests more than
//!   [`crate::MAX_TYPE_DEPTH`] levels, and no two nodes are equal. It is
//!   checked from the table alone, before any state is allocated for a
//!   function;
//! - **VT2** an [`Inst::Type`] names a node of the type table that exists and
//!   is closed: no parameter is reachable from it;
//! - **VT3** an [`Inst::Instantiate`] names a node of the type table that
//!   exists and passes exactly as many operands as the arity of the node, each
//!   a type descriptor on every path, so an operand answers every parameter
//!   the node mentions;
//! - **VI1** the implementation table names nodes of the type table and
//!   functions that exist: each key and choice is open in at most the row's
//!   binders, a match of the keys fixes every binder, the rows of one
//!   interface agree on their argument and choice counts, a row lists its
//!   members in ascending order, each entry takes an environment, and the
//!   entries of one member of one interface take one operand count. It is
//!   checked from the tables alone, after VT1;
//! - **VS** an [`Inst::Select`] names an interface the table has rows of,
//!   passes one descriptor for each of its positional arguments, names a
//!   member every row supplies or a choice the interface has, and borrows
//!   type descriptors on every path;
//! - **V5** no operand list that is consumed names a slot twice; and
//! - **V6** on every path, a slot is full where it is read and empty where it
//!   is written.
//!
//! V4 and V6 run together as a forward data-flow analysis over slot occupancy
//! and observed cell classes. Where two paths disagree about occupancy, the
//! slot is *unknown* at the join: it may be neither read nor written until an
//! [`Inst::Drop`] empties it. Where two paths both leave a slot full, what is
//! observed of it on each unites at the join, so a class mismatch along any
//! reaching path is rejected.
//!
//! What is observed of a value is the classes it may have and the parameters
//! of the function it may be. A use holds each of those parameters to its
//! class, at every call. A call, or an `await`, of a known function answers
//! the classes the function returns, with the argument in the place of each
//! parameter the function may return. The two are one least fixed point over
//! the call graph.
//!
//! A plan carries what an `await` of it answers, through copies, joins, and
//! calls, but not what an `await` of *that* answers. Nothing is observed of
//! the class of a cell read from an object, of the answer of a function
//! value, and of the answer of a plan that came from either or from another
//! `await`. The runtime checks such a value where a reference, an object, or
//! a plan is required. A branch, a switch, and a scalar operation read the
//! bits of their cell without asking its class, so there the class rests on
//! the lowering.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::rc::Rc;

use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::external::host::{HostOp, HostType};

use crate::types::{TableFault, check_table};
use crate::{
    Block, BlockId, Callee, FuncId, Function, Implementation, Inst, MAX_SLOTS,
    ObjectKind, OriginId, Part, Program, ReplyShape, ScalarClass, Slot, Terminator,
    TypeRef, intrinsic_rule,
};

/// The cell class of a value in execution IR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueClass {
    /// A scalar cell of one width class.
    Scalar(ScalarClass),
    /// A reference to an arena object.
    Ref,
    /// A type descriptor: the index of a closed node of the type table.
    Type,
}

/// The cell class an instruction or terminator requires of an operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpectedClass {
    /// One exact scalar class.
    Scalar(ScalarClass),
    /// An integer scalar (`I32` or `I64`), as required by `Branch` and `Switch`.
    IntScalar,
    /// A reference to an arena object.
    Ref,
    /// A reference to an object that is no plan, whose parts can be read.
    Object,
    /// A reference to a plan. Unknown references are checked on transfer.
    Plan,
    /// A value that can be compared: a scalar of any class, or a reference to
    /// an object that is no plan.
    Value,
    /// A type descriptor.
    Type,
    /// What a component of an object may hold: a scalar of any class, or a
    /// reference to any object, a plan included. Only a type descriptor is
    /// no component.
    Element,
}

impl ExpectedClass {
    const fn mask(self) -> ClassMask {
        match self {
            Self::Value => ClassMask::VALUE,
            Self::Element => ClassMask::ELEMENT,
            Self::Scalar(class) => ClassMask::from_scalar(class),
            Self::IntScalar => ClassMask::INT_SCALAR,
            Self::Object => ClassMask::OBJECT,
            Self::Plan => ClassMask::PLAN,
            Self::Ref => ClassMask::REF,
            Self::Type => ClassMask::TYPE,
        }
    }
}

/// Why a program was rejected, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    /// The function the violation is in, when it is in one.
    pub function: Option<FuncId>,
    /// The block the violation is in, when it is in one.
    pub block: Option<BlockId>,
    /// The violation.
    pub kind: VerifyErrorKind,
}

/// One violation of the verification rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerifyErrorKind {
    /// V1: the program has no function.
    NoFunctions,
    /// V1: the entry or an initializer names no function.
    MissingRoot(FuncId),
    /// V1: the entry takes an environment, or an initializer takes a
    /// parameter or an environment.
    RootTakesOperands(FuncId),
    /// V1: the entry function's parameter count differs from the number of
    /// entry parameters the program carries.
    EntryParamCount {
        /// The parameters the entry function takes.
        expected: usize,
        /// The entry parameters the program carries.
        found: usize,
    },
    /// V1: an optional parameter of the entry carries indices that are not
    /// those of the two variants of an `Option`.
    InvalidOptionIndices {
        /// The parameter, by position.
        param: u32,
        /// The index it carries for `some`.
        some: u32,
        /// The index it carries for `none`.
        none: u32,
    },
    /// V2: the function has no block.
    NoBlocks,
    /// V2: the frame cannot hold the entry slots or a borrowed operand list.
    FrameTooSmall,
    /// V2: the frame is larger than [`MAX_SLOTS`].
    FrameTooLarge,
    /// V2: no path from the entry block reaches the block.
    UnreachableBlock,
    /// V3: a block that does not exist.
    UnknownBlock(BlockId),
    /// V3: a slot outside the frame.
    UnknownSlot(Slot),
    /// V3: a function that does not exist.
    UnknownFunction(FuncId),
    /// V3: a constant that does not exist.
    UnknownConstant(u32),
    /// V3: a module value that does not exist.
    UnknownGlobal(u32),
    /// V3: an origin ordinal past the origin table.
    UnknownOrigin(OriginId),
    /// V3: a value that names no row of the `@compiler` registry: a negation
    /// of an unsigned type, or a conversion of a type to itself.
    UnknownIntrinsic(CompilerIntrinsic),
    /// V4: the result or its error cases do not have a one-to-one
    /// assignment of declared indices.
    InvalidReplyShape(HostOp),
    /// V4: an operand count that differs from what the operation takes.
    Arity {
        /// The count the callee or the operation takes.
        expected: usize,
        /// The count passed.
        found: usize,
    },
    /// V4: an operand's cell class does not match what the operation requires.
    ClassMismatch {
        /// The slot holding the incompatible value, or the plan an `await` of
        /// which answers it.
        slot: Slot,
        /// The class required at this operand position.
        expected: ExpectedClass,
        /// A concrete class observed to reach the slot that violates `expected`.
        found: ValueClass,
    },
    /// V4: a direct call of a function that takes an environment.
    DirectCallNeedsEnvironment(FuncId),
    /// V4: a function value over a function that takes no environment.
    FunctionValueWithoutEnvironment(FuncId),
    /// V4: a build of a sealed kind, which only the runtime makes.
    SealedKindBuilt(ObjectKind),
    /// V5: a consumed operand list names a slot twice.
    ConsumedTwice(Slot),
    /// V6: a read of a slot that is not full on every path.
    ReadOfEmpty(Slot),
    /// V6: a write of a slot that is not empty on every path.
    WriteOfFull(Slot),
    /// VT1: a component past the type table.
    UnknownTypeComponent {
        /// The node.
        node: TypeRef,
        /// The component it names.
        component: TypeRef,
    },
    /// VT1: a head row past the table of head rows.
    UnknownTypeHead {
        /// The node.
        node: TypeRef,
        /// The head row it names.
        head: u32,
    },
    /// VT1: a head row that is not canonical: an atom that is not spelled as
    /// one, a record without a field, names that are no identifiers, repeat,
    /// or are out of canonical order, or a row out of canonical order.
    InvalidTypeHead {
        /// The head row.
        head: u32,
    },
    /// VT1: a head row equal to an earlier one.
    DuplicateTypeHead {
        /// The head row.
        head: u32,
        /// The earlier row it equals.
        first: u32,
    },
    /// VT1: a component that is its node or follows it.
    ForwardTypeComponent {
        /// The node.
        node: TypeRef,
        /// The component, which is not below the node.
        component: TypeRef,
    },
    /// VT1: a node whose form fixes another component count.
    TypeComponentCount {
        /// The node.
        node: TypeRef,
        /// The count its form takes.
        expected: usize,
        /// The count it has.
        found: usize,
    },
    /// VT1: a head that is not the number the form requires: the component
    /// count of a tuple, and zero for a scalar form and a list.
    TypeHeadNumber {
        /// The node.
        node: TypeRef,
        /// The head its form requires.
        expected: u32,
        /// The head it has.
        found: u32,
    },
    /// VT1: a node whose form or component count is not that of its head row.
    TypeHeadMismatch {
        /// The node.
        node: TypeRef,
        /// The head row it names.
        head: u32,
    },
    /// VT1: a parameter at or past [`crate::MAX_TYPE_PARAMS`].
    TypeParamPosition {
        /// The node.
        node: TypeRef,
        /// The position it names.
        position: u32,
    },
    /// VT1: a node nested more than [`crate::MAX_TYPE_DEPTH`] levels.
    TypeTooDeep {
        /// The node.
        node: TypeRef,
    },
    /// VT1: a node equal to an earlier one.
    DuplicateType {
        /// The node.
        node: TypeRef,
        /// The earlier node it equals.
        first: TypeRef,
    },
    /// VT2: a descriptor of a node the type table does not hold.
    UnknownType(TypeRef),
    /// VT2: a descriptor of a node that is not closed.
    OpenType {
        /// The node.
        node: TypeRef,
        /// Its arity: one more than the highest parameter position reachable
        /// from it.
        arity: u32,
    },
    /// VT3: an instantiation that does not pass one operand for each position
    /// below the arity of its node.
    TypeArity {
        /// The node.
        node: TypeRef,
        /// Its arity.
        expected: u32,
        /// The operands passed.
        found: usize,
    },
    /// VI1: a key or a choice open in a binder the row does not have.
    ImplementationScope {
        /// The row, by position in the table.
        implementation: u32,
        /// The node.
        node: TypeRef,
    },
    /// VI1: a binder no key of the row mentions, so no match fixes it.
    UnfixedBinder {
        /// The row, by position in the table.
        implementation: u32,
        /// The binder.
        binder: u32,
    },
    /// VI1: a row with more binders than [`crate::MAX_TYPE_PARAMS`], with
    /// members out of ascending order, or with an argument or choice count
    /// another row of its interface does not have.
    ImplementationShape {
        /// The row, by position in the table.
        implementation: u32,
    },
    /// VI1: two entries of one member of one interface that take different
    /// operand counts.
    MemberSignature {
        /// The interface.
        interface: u32,
        /// The member.
        member: u32,
    },
    /// VS: a selection of an interface the table has no row of.
    UnknownInterface(u32),
    /// VS: a selection of a member a row of the interface does not supply.
    MissingMember {
        /// The interface.
        interface: u32,
        /// The member.
        member: u32,
    },
    /// VS: a selection of a choice past the choices of the interface.
    UnknownChoice {
        /// The interface.
        interface: u32,
        /// The choice.
        choice: u32,
    },
}

impl From<TableFault> for VerifyErrorKind {
    fn from(fault: TableFault) -> Self {
        match fault {
            TableFault::UnknownComponent { node, component } => {
                Self::UnknownTypeComponent { node, component }
            }
            TableFault::UnknownHead { node, head } => {
                Self::UnknownTypeHead { node, head }
            }
            TableFault::InvalidHead { head } => Self::InvalidTypeHead { head },
            TableFault::DuplicateHead { head, first } => {
                Self::DuplicateTypeHead { head, first }
            }
            TableFault::ForwardComponent { node, component } => {
                Self::ForwardTypeComponent { node, component }
            }
            TableFault::ComponentCount {
                node,
                expected,
                found,
            } => Self::TypeComponentCount {
                node,
                expected,
                found,
            },
            TableFault::HeadNumber {
                node,
                expected,
                found,
            } => Self::TypeHeadNumber {
                node,
                expected,
                found,
            },
            TableFault::HeadMismatch { node, head } => {
                Self::TypeHeadMismatch { node, head }
            }
            TableFault::ParamPosition { node, position } => {
                Self::TypeParamPosition { node, position }
            }
            TableFault::TooDeep { node } => Self::TypeTooDeep { node },
            TableFault::Duplicate { node, first } => {
                Self::DuplicateType { node, first }
            }
        }
    }
}

impl VerifyErrorKind {
    /// The violation's name, as [`crate::RULES`] lists it: the name of the
    /// variant.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NoFunctions => "NoFunctions",
            Self::MissingRoot(_) => "MissingRoot",
            Self::RootTakesOperands(_) => "RootTakesOperands",
            Self::EntryParamCount { .. } => "EntryParamCount",
            Self::InvalidOptionIndices { .. } => "InvalidOptionIndices",
            Self::NoBlocks => "NoBlocks",
            Self::FrameTooSmall => "FrameTooSmall",
            Self::FrameTooLarge => "FrameTooLarge",
            Self::UnreachableBlock => "UnreachableBlock",
            Self::UnknownBlock(_) => "UnknownBlock",
            Self::UnknownSlot(_) => "UnknownSlot",
            Self::UnknownFunction(_) => "UnknownFunction",
            Self::UnknownConstant(_) => "UnknownConstant",
            Self::UnknownGlobal(_) => "UnknownGlobal",
            Self::UnknownOrigin(_) => "UnknownOrigin",
            Self::UnknownIntrinsic(_) => "UnknownIntrinsic",
            Self::InvalidReplyShape(_) => "InvalidReplyShape",
            Self::Arity { .. } => "Arity",
            Self::ClassMismatch { .. } => "ClassMismatch",
            Self::DirectCallNeedsEnvironment(_) => "DirectCallNeedsEnvironment",
            Self::FunctionValueWithoutEnvironment(_) => {
                "FunctionValueWithoutEnvironment"
            }
            Self::SealedKindBuilt(_) => "SealedKindBuilt",
            Self::ConsumedTwice(_) => "ConsumedTwice",
            Self::ReadOfEmpty(_) => "ReadOfEmpty",
            Self::WriteOfFull(_) => "WriteOfFull",
            Self::UnknownTypeComponent { .. } => "UnknownTypeComponent",
            Self::UnknownTypeHead { .. } => "UnknownTypeHead",
            Self::InvalidTypeHead { .. } => "InvalidTypeHead",
            Self::DuplicateTypeHead { .. } => "DuplicateTypeHead",
            Self::ForwardTypeComponent { .. } => "ForwardTypeComponent",
            Self::TypeComponentCount { .. } => "TypeComponentCount",
            Self::TypeHeadNumber { .. } => "TypeHeadNumber",
            Self::TypeHeadMismatch { .. } => "TypeHeadMismatch",
            Self::TypeParamPosition { .. } => "TypeParamPosition",
            Self::TypeTooDeep { .. } => "TypeTooDeep",
            Self::DuplicateType { .. } => "DuplicateType",
            Self::UnknownType(_) => "UnknownType",
            Self::OpenType { .. } => "OpenType",
            Self::TypeArity { .. } => "TypeArity",
            Self::ImplementationScope { .. } => "ImplementationScope",
            Self::UnfixedBinder { .. } => "UnfixedBinder",
            Self::ImplementationShape { .. } => "ImplementationShape",
            Self::MemberSignature { .. } => "MemberSignature",
            Self::UnknownInterface(_) => "UnknownInterface",
            Self::MissingMember { .. } => "MissingMember",
            Self::UnknownChoice { .. } => "UnknownChoice",
        }
    }
}

impl fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid execution IR")?;
        if let Some(function) = self.function {
            write!(formatter, " in function {}", function.0)?;
        }
        if let Some(block) = self.block {
            write!(formatter, ", block {}", block.0)?;
        }
        write!(formatter, ": {:?}", self.kind)
    }
}

impl std::error::Error for VerifyError {}

/// A bitmask of concrete [`ValueClass`]es observed to reach a full slot.
///
/// An empty mask (`ANY`) means no concrete class is known yet (such as an
/// unconstrained parameter, an extracted cell, or the result of an indirect
/// call or of an intrinsic whose row has no rule). Any bit set in the mask
/// must be permitted wherever the slot is used with a class constraint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct ClassMask(u8);

impl ClassMask {
    const ANY: Self = Self(0);
    const I32: Self = Self(1 << 0);
    const I64: Self = Self(1 << 1);
    const F32: Self = Self(1 << 2);
    const F64: Self = Self(1 << 3);
    // Both are reference cells. Keep their provenance through copies,
    // joins and parameter constraints to reject an await of a known tuple.
    const OBJECT: Self = Self(1 << 4);
    const PLAN: Self = Self(1 << 5);
    const REF: Self = Self(Self::OBJECT.0 | Self::PLAN.0);
    /// A type descriptor, which is none of the classes above.
    const TYPE: Self = Self(1 << 6);
    const INT_SCALAR: Self = Self(Self::I32.0 | Self::I64.0);
    const VALUE: Self =
        Self(Self::I32.0 | Self::I64.0 | Self::F32.0 | Self::F64.0 | Self::OBJECT.0);
    const ELEMENT: Self = Self(Self::VALUE.0 | Self::PLAN.0);
    const ALL: Self = Self(
        Self::I32.0
            | Self::I64.0
            | Self::F32.0
            | Self::F64.0
            | Self::REF.0
            | Self::TYPE.0,
    );

    const fn from_scalar(class: ScalarClass) -> Self {
        match class {
            ScalarClass::I32 => Self::I32,
            ScalarClass::I64 => Self::I64,
            ScalarClass::F32 => Self::F32,
            ScalarClass::F64 => Self::F64,
        }
    }

    const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Whether every class of `self` is one of `other`.
    const fn is_within(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The first concrete class in `self`, in fixed declaration order.
    const fn first_class(self) -> Option<ValueClass> {
        if (self.0 & Self::I32.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::I32))
        } else if (self.0 & Self::I64.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::I64))
        } else if (self.0 & Self::F32.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::F32))
        } else if (self.0 & Self::F64.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::F64))
        } else if (self.0 & Self::REF.0) != 0 {
            Some(ValueClass::Ref)
        } else if (self.0 & Self::TYPE.0) != 0 {
            Some(ValueClass::Type)
        } else {
            None
        }
    }

    /// The first class in `self` that is disallowed by `allowed`, if any.
    const fn first_disallowed(self, allowed: Self) -> Option<ValueClass> {
        Self(self.0 & !allowed.0).first_class()
    }
}

/// Something the callers of a function choose, whose class is therefore that
/// of each call and not of the function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Source {
    /// The parameter at this position.
    Param(u32),
    /// The answer of an `await` of the parameter at this position.
    Awaited(u32),
}

impl Source {
    /// The position of the parameter.
    fn param(self) -> usize {
        let (Self::Param(index) | Self::Awaited(index)) = self;
        usize::try_from(index).unwrap_or(usize::MAX)
    }

    /// The position of the source among those of its function: the two of each
    /// parameter, in order.
    fn index(self) -> usize {
        let first = self.param().saturating_mul(2);
        match self {
            Self::Param(_) => first,
            Self::Awaited(_) => first.saturating_add(1),
        }
    }
}

/// Where the class of a value comes from, on every path that reaches it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Flow {
    /// The concrete classes observed.
    mask: ClassMask,
    /// What the value may be of what the callers choose.
    sources: BTreeSet<Source>,
}

impl Flow {
    const fn known(mask: ClassMask) -> Self {
        Self {
            mask,
            sources: BTreeSet::new(),
        }
    }

    fn unite(&mut self, other: &Self) {
        self.mask = self.mask.union(other.mask);
        self.sources.extend(&other.sources);
    }

    /// This flow of a function, with what `args` pass in the place of what
    /// the function left to its callers.
    fn over(&self, args: &[Rc<Info>]) -> Self {
        let mut flow = Self::known(self.mask);
        for source in &self.sources {
            if let Some(arg) = args.get(source.param()) {
                flow.unite(arg.source(*source));
            }
        }
        flow
    }
}

/// What is known about the value of a full slot at one program point.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Info {
    /// The value.
    value: Flow,
    /// What an `await` of the value answers, when it is a plan.
    awaited: Flow,
}

impl Info {
    const fn known(mask: ClassMask) -> Self {
        Self {
            value: Flow::known(mask),
            awaited: Flow::known(ClassMask::ANY),
        }
    }

    /// The parameter `index` of a function, of which `mask` is known.
    fn parameter(index: u32, mask: ClassMask) -> Self {
        Self {
            value: Flow {
                mask,
                sources: BTreeSet::from([Source::Param(index)]),
            },
            awaited: Flow {
                mask: ClassMask::ANY,
                sources: BTreeSet::from([Source::Awaited(index)]),
            },
        }
    }

    /// A plan whose `await` answers `answer`. What an `await` of the answer
    /// answers is not kept, so an [`Info`] has one size however deep plans
    /// answer plans.
    fn plan(answer: &Self) -> Self {
        Self {
            value: Flow::known(ClassMask::PLAN),
            awaited: answer.value.clone(),
        }
    }

    /// What an `await` of this value answers.
    fn answer(&self) -> Self {
        Self {
            value: self.awaited.clone(),
            awaited: Flow::default(),
        }
    }

    /// What this value is for `source`, which names it as an argument.
    const fn source(&self, source: Source) -> &Flow {
        match source {
            Source::Param(_) => &self.value,
            Source::Awaited(_) => &self.awaited,
        }
    }

    fn unite(&mut self, other: &Self) {
        self.value.unite(&other.value);
        self.awaited.unite(&other.awaited);
    }

    /// What a call answers of a function that returns `self`.
    fn over(&self, args: &[Rc<Self>]) -> Self {
        Self {
            value: self.value.over(args),
            awaited: self.awaited.over(args),
        }
    }
}

/// An [`Info`] of [`Infos`]. Two of one table are equal exactly when their
/// infos are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InfoId(usize);

/// Every [`Info`] of one function, once: a state holds one number per slot,
/// whatever the number of parameters a slot may hold.
#[derive(Debug, Default)]
struct Infos {
    all: Vec<Rc<Info>>,
    ids: HashMap<Rc<Info>, InfoId>,
}

impl Infos {
    fn id(&mut self, info: Info) -> InfoId {
        if let Some(id) = self.ids.get(&info) {
            return *id;
        }
        let id = InfoId(self.all.len());
        let info = Rc::new(info);
        self.all.push(Rc::clone(&info));
        self.ids.insert(info, id);
        id
    }

    fn get(&self, id: InfoId) -> Rc<Info> {
        self.all.get(id.0).cloned().unwrap_or_default()
    }

    fn join(&mut self, left: InfoId, right: InfoId) -> InfoId {
        if left == right {
            return left;
        }
        let mut joined = Info::clone(&self.get(left));
        joined.unite(&self.get(right));
        self.id(joined)
    }
}

/// The state of one slot at one program point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Empty,
    Full(InfoId),
    Unknown,
}

impl State {
    fn join(self, other: Self, infos: &mut Infos) -> Self {
        match (self, other) {
            (Self::Empty, Self::Empty) => Self::Empty,
            (Self::Full(a), Self::Full(b)) => Self::Full(infos.join(a, b)),
            _ => Self::Unknown,
        }
    }
}

/// What the uses inside a function require of one [`Source`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Required {
    /// The classes every use permits.
    allowed: ClassMask,
    /// The tightest [`ExpectedClass`] among the uses.
    expected: Option<ExpectedClass>,
}

/// Inter-procedural class summary of one function, monotonically refined until
/// a fixed point.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FunctionSummary {
    /// What is required of each source, by [`Source::index`].
    required: Vec<Required>,
    /// What the function returns, by a return or as the answer of a tail
    /// transfer: concrete classes, and the sources it passes through.
    returned: Info,
}

impl FunctionSummary {
    fn new(function: &Function) -> Self {
        let count = usize::try_from(function.params).unwrap_or(0);
        let free = Required {
            allowed: ClassMask::ALL,
            expected: None,
        };
        Self {
            required: vec![free; count.saturating_mul(2)],
            returned: Info::default(),
        }
    }
}

/// Verifies `program` against V1 to V6, VT1 to VT3, VI1 and VS.
///
/// # Errors
///
/// The first violation found, in function, block, and instruction order.
pub fn verify(program: &Program) -> Result<(), VerifyError> {
    let root = |kind| VerifyError {
        function: None,
        block: None,
        kind,
    };
    if program.functions.is_empty() {
        return Err(root(VerifyErrorKind::NoFunctions));
    }
    let entry = program
        .function(program.entry)
        .ok_or_else(|| root(VerifyErrorKind::MissingRoot(program.entry)))?;
    if entry.env {
        return Err(root(VerifyErrorKind::RootTakesOperands(program.entry)));
    }
    let entry_params = usize::try_from(entry.params).unwrap_or(usize::MAX);
    if entry_params != program.entry_params.len() {
        return Err(root(VerifyErrorKind::EntryParamCount {
            expected: entry_params,
            found: program.entry_params.len(),
        }));
    }
    for id in program.globals.iter().copied() {
        let function = program
            .function(id)
            .ok_or_else(|| root(VerifyErrorKind::MissingRoot(id)))?;
        if function.entry_slots() != 0 {
            return Err(root(VerifyErrorKind::RootTakesOperands(id)));
        }
    }
    for (param, carried) in (0..).zip(&program.entry_params) {
        if let Some((some, none)) = carried.optional
            && !matches!((some, none), (0, 1) | (1, 0))
        {
            return Err(root(VerifyErrorKind::InvalidOptionIndices {
                param,
                some,
                none,
            }));
        }
    }
    // VT1 reads the two tables alone, and comes before any state of a function.
    check_table(&program.types, &program.type_heads)
        .map_err(|fault| root(fault.into()))?;
    // VI1 reads the tables alone too.
    let arities = program.type_arities();
    check_implementations(program, &arities).map_err(root)?;
    // Check frame bounds before allocating per-parameter summaries so V2 stays
    // bounded on untrusted inputs.
    for (index, function) in program.functions.iter().enumerate() {
        let id = FuncId(u32::try_from(index).unwrap_or(u32::MAX));
        let at = |kind| VerifyError {
            function: Some(id),
            block: None,
            kind,
        };
        if function.blocks.is_empty() {
            return Err(at(VerifyErrorKind::NoBlocks));
        }
        if function.slots < function.entry_slots() {
            return Err(at(VerifyErrorKind::FrameTooSmall));
        }
        if function.slots > MAX_SLOTS {
            return Err(at(VerifyErrorKind::FrameTooLarge));
        }
    }

    // The least fixed point of the summaries, reached from what nothing is
    // known of. It ends on every program, recursive ones included: a check
    // starts from the summary it refines, so a summary only gains returned
    // classes and sources and only loses permitted classes, and each of the
    // three is drawn from a finite set, the classes and the two sources of
    // each parameter. A violation found on the way stands at the fixed point,
    // because what is observed of a value only grows.
    let mut summaries: Vec<FunctionSummary> =
        program.functions.iter().map(FunctionSummary::new).collect();
    // VT2 asks of a node only whether a parameter is reachable from it.
    // The first sweep visits every function and records all reads of
    // callee summaries. Every block must be reached and the targets of
    // direct calls, plans and global reads are fixed by the program.
    // Subsequent sweeps keep the same index order for first-error parity.
    let mut readers = vec![Vec::new(); summaries.len()];
    let mut first = true;
    let mut pending = (0..summaries.len()).collect::<BTreeSet<_>>();
    let mut next = BTreeSet::new();
    while !pending.is_empty() {
        while let Some(index) = pending.pop_first() {
            let id = FuncId(u32::try_from(index).unwrap_or(u32::MAX));
            let (Some(function), Some(mut next_summary)) =
                (program.functions.get(index), summaries.get(index).cloned())
            else {
                continue;
            };
            Checker {
                program,
                function,
                id,
                summaries: &summaries,
                readers: first.then_some(&mut readers),
                arities: &arities,
                own_summary: &mut next_summary,
                infos: Infos::default(),
            }
            .check()?;
            if let Some(slot) = summaries.get_mut(index)
                && *slot != next_summary
            {
                *slot = next_summary;
                // Retain the original self-refinement step. A reader
                // earlier in the sweep must wait until the next round.
                next.insert(index);
                if let Some(callers) = readers.get(index) {
                    for &caller in callers {
                        if caller <= index {
                            next.insert(caller);
                        } else {
                            pending.insert(caller);
                        }
                    }
                }
            }
        }
        first = false;
        std::mem::swap(&mut pending, &mut next);
    }
    Ok(())
}

/// A [`Program`] that passed [`verify`]. The only way to build one is
/// [`verified`], so a consumer that takes `Verified` (the code generator and
/// the stepper) is handed a checked program by the compiler, not by convention.
///
/// It borrows the program, so the program cannot change while the proof is
/// held.
#[derive(Clone, Copy, Debug)]
pub struct Verified<'p>(&'p Program);

impl<'p> Verified<'p> {
    /// The verified program.
    #[must_use]
    pub const fn program(self) -> &'p Program {
        self.0
    }
}

/// Verifies `program` and, when it passes, wraps it as [`Verified`].
///
/// # Errors
///
/// The first violation, exactly as [`verify`] reports it.
pub fn verified(program: &Program) -> Result<Verified<'_>, VerifyError> {
    verify(program)?;
    Ok(Verified(program))
}

struct Checker<'p> {
    program: &'p Program,
    function: &'p Function,
    id: FuncId,
    summaries: &'p [FunctionSummary],
    readers: Option<&'p mut [Vec<usize>]>,
    /// The arity of each node of the type table.
    arities: &'p [u32],
    own_summary: &'p mut FunctionSummary,
    infos: Infos,
}

type Check<T = ()> = Result<T, VerifyErrorKind>;

impl<'p> Checker<'p> {
    fn check(&mut self) -> Result<(), VerifyError> {
        let func_id = self.id;
        let at = |block: Option<BlockId>| {
            move |kind| VerifyError {
                function: Some(func_id),
                block,
                kind,
            }
        };
        let slots = usize::try_from(self.function.slots).unwrap_or(usize::MAX);
        let params = usize::try_from(self.function.params).unwrap_or(usize::MAX);
        // A parameter of the program's entry is a grant or an `Option` of
        // one, a reference either way; of any other function's parameter
        // nothing is known but what its callers pass.
        let filled = if self.id == self.program.entry {
            ClassMask::OBJECT
        } else {
            ClassMask::ANY
        };
        let mut entry = vec![State::Empty; slots];
        for (index, state) in entry.iter_mut().take(params).enumerate() {
            let param = u32::try_from(index).unwrap_or(u32::MAX);
            *state = State::Full(self.infos.id(Info::parameter(param, filled)));
        }
        if self.function.env
            && let Some(env_slot) = entry.get_mut(params)
        {
            *env_slot = State::Full(self.known(ClassMask::OBJECT));
        }
        // The state on entry to each block, once some path has reached it.
        let mut reached: Vec<Option<Vec<State>>> =
            vec![None; self.function.blocks.len()];
        if let Some(first) = reached.first_mut() {
            *first = Some(entry);
        }
        let mut work = vec![BlockId(0)];
        while let Some(id) = work.pop() {
            let Some(block) = self.function.blocks.get(id.index()) else {
                return Err(at(Some(id))(VerifyErrorKind::UnknownBlock(id)));
            };
            let Some(Some(mut state)) = reached.get(id.index()).cloned() else {
                continue;
            };
            let successors = self.block(block, &mut state).map_err(at(Some(id)))?;
            for (target, state) in successors {
                let Some(known) = reached.get_mut(target.index()) else {
                    return Err(at(Some(id))(VerifyErrorKind::UnknownBlock(target)));
                };
                match known {
                    None => {
                        *known = Some(state);
                        work.push(target);
                    }
                    Some(known) => {
                        let mut changed = false;
                        for (old, new) in known.iter_mut().zip(&state) {
                            let joined = old.join(*new, &mut self.infos);
                            if joined != *old {
                                *old = joined;
                                changed = true;
                            }
                        }
                        if changed {
                            work.push(target);
                        }
                    }
                }
            }
        }
        // A block no path reaches has no state to check it in, and a code
        // generator would still emit it, so it is rejected rather than skipped.
        for (index, state) in reached.iter().enumerate() {
            if state.is_none() {
                let id = BlockId(u32::try_from(index).unwrap_or(u32::MAX));
                return Err(at(Some(id))(VerifyErrorKind::UnreachableBlock));
            }
        }
        Ok(())
    }

    /// Checks one block from `state` and answers the state it hands to each
    /// successor.
    fn block(
        &mut self,
        block: &Block,
        state: &mut [State],
    ) -> Result<Vec<(BlockId, Vec<State>)>, VerifyErrorKind> {
        for inst in &block.insts {
            self.inst(inst, state)?;
        }
        let mut out = Vec::new();
        match &block.term {
            Terminator::Jump(target) => out.push((*target, state.to_vec())),
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => {
                let info = read(state, *cond)?;
                self.require_class(*cond, info, ExpectedClass::IntScalar)?;
                out.push((*then_block, state.to_vec()));
                out.push((*else_block, state.to_vec()));
            }
            Terminator::Switch {
                value,
                targets,
                default,
            } => {
                let info = read(state, *value)?;
                self.require_class(*value, info, ExpectedClass::IntScalar)?;
                for target in targets.iter().chain(std::iter::once(default)) {
                    out.push((*target, state.to_vec()));
                }
            }
            Terminator::Call {
                callee,
                args,
                dst,
                resume,
            } => {
                let answer = self.callee(state, *callee, args)?;
                write(state, *dst, self.infos.id(answer))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::TailCall { callee, args } => {
                // The caller of this function is answered by the callee.
                let answer = self.callee(state, *callee, args)?;
                self.own_summary.returned.unite(&answer);
            }
            Terminator::TestWorld {
                op,
                args,
                dst,
                resume,
            } => {
                fits_frame(state, args)?;
                let expected = op.map_or(0, |member| member.row().labelled.len() + 1);
                if args.len() != expected {
                    return Err(VerifyErrorKind::Arity {
                        expected,
                        found: args.len(),
                    });
                }
                for &arg in args {
                    self.require_class(arg, read(state, arg)?, ExpectedClass::Ref)?;
                }
                write(state, *dst, self.known(ClassMask::OBJECT))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::Host {
                op,
                grant,
                args,
                shape,
                dst,
                resume,
            } => {
                self.host(state, *op, *grant, args, shape)?;
                write(state, *dst, self.known(ClassMask::OBJECT))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::Global {
                global,
                dst,
                resume,
            } => {
                let Some(init) = self.program.globals.get(global.index()).copied()
                else {
                    return Err(VerifyErrorKind::UnknownGlobal(global.0));
                };
                let value = self.answer(init, &[]);
                write(state, *dst, self.infos.id(value))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::Return { value } => {
                let consumed = consume(state, &[*value])?;
                if let Some(info) = consumed.first() {
                    self.own_summary.returned.unite(&self.infos.get(*info));
                }
            }
            Terminator::Trap { origin, .. } => self.origin(*origin)?,
        }
        for (target, _) in &out {
            if self.function.blocks.get(target.index()).is_none() {
                return Err(VerifyErrorKind::UnknownBlock(*target));
            }
        }
        Ok(out)
    }

    fn host(
        &mut self,
        state: &mut [State],
        op: HostOp,
        grant: Slot,
        args: &[Slot],
        shape: &ReplyShape,
    ) -> Check {
        let row = op.row();
        fits_frame(state, args)?;
        self.require_class(grant, read(state, grant)?, ExpectedClass::Ref)?;
        if args.len() != row.parameters.len() {
            return Err(VerifyErrorKind::Arity {
                expected: row.parameters.len(),
                found: args.len(),
            });
        }
        for (&arg, param) in args.iter().zip(row.parameters) {
            let class = match param.ty {
                HostType::U64 => ExpectedClass::Scalar(ScalarClass::I64),
                HostType::Str | HostType::Bytes | HostType::RelativePath => {
                    ExpectedClass::Ref
                }
                _ => return Err(VerifyErrorKind::InvalidReplyShape(op)),
            };
            self.require_class(arg, read(state, arg)?, class)?;
        }
        // Bound both scans by the registry, even for a malformed shape.
        let cases = row.error.cases();
        if !matches!((shape.ok, shape.err), (0, 1) | (1, 0))
            || shape.cases.len() != cases.len()
            || !cases.iter().zip(0..).all(|(name, index)| {
                shape.cases.iter().any(|(case, _)| case == name)
                    && shape.cases.iter().any(|(_, position)| *position == index)
            })
        {
            return Err(VerifyErrorKind::InvalidReplyShape(op));
        }
        Ok(())
    }

    fn inst(&mut self, inst: &Inst, state: &mut [State]) -> Check {
        match inst {
            Inst::Scalar { dst, class, .. } => {
                write(state, *dst, self.known(ClassMask::from_scalar(*class)))
            }
            Inst::Constant { dst, constant } => {
                if self.program.constants.get(constant.index()).is_none() {
                    return Err(VerifyErrorKind::UnknownConstant(constant.0));
                }
                write(state, *dst, self.known(ClassMask::OBJECT))
            }
            Inst::Reduce => Ok(()),
            Inst::Copy { dst, src } => {
                let info = read(state, *src)?;
                write(state, *dst, info)
            }
            Inst::Move { dst, src } => {
                let consumed = consume(state, &[*src])?;
                let info = consumed.first().copied();
                let info = info.unwrap_or_else(|| self.known(ClassMask::ANY));
                write(state, *dst, info)
            }
            Inst::Drop { slot } => {
                *slot_state(state, *slot)? = State::Empty;
                Ok(())
            }
            Inst::Op { dst, op, args } => {
                if args.len() != op.arity() {
                    return Err(VerifyErrorKind::Arity {
                        expected: op.arity(),
                        found: args.len(),
                    });
                }
                let expected = op.operand_classes();
                for (arg, class) in args.iter().zip(expected) {
                    let info = read(state, *arg)?;
                    self.require_class(*arg, info, ExpectedClass::Scalar(class))?;
                }
                write(
                    state,
                    *dst,
                    self.known(ClassMask::from_scalar(op.result_class())),
                )
            }
            Inst::Intrinsic {
                dst,
                intrinsic,
                args,
                origin,
            } => {
                fits_frame(state, args)?;
                if !intrinsic.is_row() {
                    return Err(VerifyErrorKind::UnknownIntrinsic(*intrinsic));
                }
                self.origin(*origin)?;
                let Some(rule) = intrinsic_rule(*intrinsic) else {
                    // A row without a rule: its operands are borrowed and its
                    // result has no known class.
                    for arg in args {
                        read(state, *arg)?;
                    }
                    return write(state, *dst, self.known(ClassMask::ANY));
                };
                if args.len() != rule.operands.len() {
                    return Err(VerifyErrorKind::Arity {
                        expected: rule.operands.len(),
                        found: args.len(),
                    });
                }
                for (arg, class) in args.iter().zip(rule.operands) {
                    let info = read(state, *arg)?;
                    self.require_class(*arg, info, *class)?;
                }
                write(state, *dst, self.known(rule.result.mask()))
            }
            Inst::Build {
                dst, kind, cells, ..
            } => {
                if kind.is_sealed() {
                    return Err(VerifyErrorKind::SealedKindBuilt(*kind));
                }
                if *kind == ObjectKind::Wrapper && cells.len() != 1 {
                    return Err(VerifyErrorKind::Arity {
                        expected: 1,
                        found: cells.len(),
                    });
                }
                // An interface value is the held value and the descriptor of
                // its type, and nothing else: the descriptor is held to its
                // class on every path, before the cells are taken.
                if *kind == ObjectKind::Interface {
                    let [_, descriptor] = cells.as_slice() else {
                        return Err(VerifyErrorKind::Arity {
                            expected: 2,
                            found: cells.len(),
                        });
                    };
                    let info = read(state, *descriptor)?;
                    self.require_class(*descriptor, info, ExpectedClass::Type)?;
                }
                consume(state, cells)?;
                write(state, *dst, self.known(ClassMask::OBJECT))
            }
            Inst::Cell { dst, object, .. } => {
                let info = read(state, *object)?;
                self.require_class(*object, info, ExpectedClass::Object)?;
                write(state, *dst, self.known(ClassMask::ANY))
            }
            Inst::Variant { dst, object } => {
                let info = read(state, *object)?;
                self.require_class(*object, info, ExpectedClass::Object)?;
                write(state, *dst, self.known(ClassMask::I32))
            }
            Inst::Plan {
                dst,
                function,
                captures,
            } => {
                // The destination must already be empty, even when it
                // appears among the captures consumed by the direct call.
                if *slot_state(state, *dst)? != State::Empty {
                    return Err(VerifyErrorKind::WriteOfFull(*dst));
                }
                let answer = self.callee(state, Callee::Direct(*function), captures)?;
                write(state, *dst, self.infos.id(Info::plan(&answer)))
            }
            Inst::Function {
                dst,
                function,
                captures,
            } => {
                let body = self
                    .program
                    .function(*function)
                    .ok_or(VerifyErrorKind::UnknownFunction(*function))?;
                if !body.env {
                    return Err(VerifyErrorKind::FunctionValueWithoutEnvironment(
                        *function,
                    ));
                }
                consume(state, captures)?;
                write(state, *dst, self.known(ClassMask::OBJECT))
            }
            Inst::Type { dst, ty } => {
                match self.arities.get(ty.index()).copied() {
                    None => return Err(VerifyErrorKind::UnknownType(*ty)),
                    Some(0) => {}
                    Some(arity) => {
                        return Err(VerifyErrorKind::OpenType { node: *ty, arity });
                    }
                }
                write(state, *dst, self.known(ClassMask::TYPE))
            }
            Inst::Instantiate { dst, ty, args } => {
                fits_frame(state, args)?;
                let Some(arity) = self.arities.get(ty.index()).copied() else {
                    return Err(VerifyErrorKind::UnknownType(*ty));
                };
                if usize::try_from(arity).ok() != Some(args.len()) {
                    return Err(VerifyErrorKind::TypeArity {
                        node: *ty,
                        expected: arity,
                        found: args.len(),
                    });
                }
                for arg in args {
                    let info = read(state, *arg)?;
                    self.require_class(*arg, info, ExpectedClass::Type)?;
                }
                write(state, *dst, self.known(ClassMask::TYPE))
            }
            Inst::Select {
                dst,
                interface,
                part,
                receiver,
                arguments,
            } => {
                fits_frame(state, arguments)?;
                let mut rows = self
                    .program
                    .implementations
                    .iter()
                    .filter(|row| row.interface == *interface)
                    .peekable();
                let Some(first) = rows.peek() else {
                    return Err(VerifyErrorKind::UnknownInterface(*interface));
                };
                // VI1 holds every row of the interface to the count of the first.
                if first.arguments.len() != arguments.len() {
                    return Err(VerifyErrorKind::Arity {
                        expected: first.arguments.len(),
                        found: arguments.len(),
                    });
                }
                let class = match *part {
                    Part::Member(member) => {
                        if !rows
                            .all(|row| row.members.iter().any(|(m, _)| *m == member))
                        {
                            return Err(VerifyErrorKind::MissingMember {
                                interface: *interface,
                                member,
                            });
                        }
                        ClassMask::OBJECT
                    }
                    Part::Choice(choice) => {
                        if usize::try_from(choice)
                            .map_or(true, |at| at >= first.choices.len())
                        {
                            return Err(VerifyErrorKind::UnknownChoice {
                                interface: *interface,
                                choice,
                            });
                        }
                        ClassMask::TYPE
                    }
                };
                for slot in std::iter::once(receiver).chain(arguments) {
                    let info = read(state, *slot)?;
                    self.require_class(*slot, info, ExpectedClass::Type)?;
                }
                write(state, *dst, self.known(class))
            }
            Inst::Sealed { dst, object } => {
                let info = read(state, *object)?;
                self.require_class(*object, info, ExpectedClass::Object)?;
                write(state, *dst, self.known(ClassMask::I32))
            }
        }
    }

    /// The slot's class is `mask`, and no parameter is known to reach it.
    fn known(&mut self, mask: ClassMask) -> InfoId {
        self.infos.id(Info::known(mask))
    }

    fn summary(&mut self, id: FuncId) -> Option<&'p FunctionSummary> {
        if let Some(readers) = self.readers.as_deref_mut()
            && let Some(users) = readers.get_mut(id.index())
            && users.last() != Some(&self.id.index())
        {
            users.push(self.id.index());
        }
        self.summaries.get(id.index())
    }

    /// What a transfer to `function` over `args` answers, as far as the
    /// summaries know.
    fn answer(&mut self, function: FuncId, args: &[InfoId]) -> Info {
        let summary = self.summary(function);
        let args = args.iter().map(|arg| self.infos.get(*arg));
        summary
            .map(|summary| summary.returned.over(&args.collect::<Vec<_>>()))
            .unwrap_or_default()
    }

    /// Checks a transfer to `callee` over `args`, and answers what is known
    /// of the value it gives.
    fn callee(
        &mut self,
        state: &mut [State],
        callee: Callee,
        args: &[Slot],
    ) -> Check<Info> {
        match callee {
            Callee::Direct(id) => {
                let function = self
                    .program
                    .function(id)
                    .ok_or(VerifyErrorKind::UnknownFunction(id))?;
                if function.env {
                    return Err(VerifyErrorKind::DirectCallNeedsEnvironment(id));
                }
                let expected = usize::try_from(function.params).unwrap_or(usize::MAX);
                if args.len() != expected {
                    return Err(VerifyErrorKind::Arity {
                        expected,
                        found: args.len(),
                    });
                }
                let consumed = consume(state, args)?;
                if let Some(summary) = self.summary(id) {
                    let sources = summary.required.chunks_exact(2);
                    for ((slot, info), required) in
                        args.iter().zip(&consumed).zip(sources)
                    {
                        let info = self.infos.get(*info);
                        let flows = [&info.value, &info.awaited];
                        for (flow, required) in flows.into_iter().zip(required) {
                            if let Some(expected) = required.expected {
                                self.require_flow(*slot, flow, expected)?;
                            }
                        }
                    }
                }
                Ok(self.answer(id, &consumed))
            }
            Callee::Plan { plan, origin } => {
                self.origin(origin)?;
                if args.contains(&plan) {
                    return Err(VerifyErrorKind::ConsumedTwice(plan));
                }
                if !args.is_empty() {
                    return Err(VerifyErrorKind::Arity {
                        expected: 0,
                        found: args.len(),
                    });
                }
                let info = read(state, plan)?;
                self.require_class(plan, info, ExpectedClass::Ref)?;
                self.require_class(plan, info, ExpectedClass::Plan)?;
                Ok(self.infos.get(info).answer())
            }
            // The arity of a function value is known only when it is called,
            // and the runtime checks it there.
            Callee::Indirect(slot, origin) => {
                self.origin(origin)?;
                if args.contains(&slot) {
                    return Err(VerifyErrorKind::ConsumedTwice(slot));
                }
                let info = read(state, slot)?;
                self.require_class(slot, info, ExpectedClass::Ref)?;
                consume(state, args)?;
                Ok(Info::default())
            }
        }
    }

    fn require_class(
        &mut self,
        slot: Slot,
        info: InfoId,
        expected: ExpectedClass,
    ) -> Check {
        let info = self.infos.get(info);
        self.require_flow(slot, &info.value, expected)
    }

    /// Holds `flow`, which `slot` gives, to `expected`: each class observed of
    /// it, and each source it may be, at every call.
    fn require_flow(
        &mut self,
        slot: Slot,
        flow: &Flow,
        expected: ExpectedClass,
    ) -> Check {
        let mismatch = |found| VerifyErrorKind::ClassMismatch {
            slot,
            expected,
            found,
        };
        let allowed = expected.mask();
        if let Some(found) = flow.mask.first_disallowed(allowed) {
            return Err(mismatch(found));
        }
        for source in &flow.sources {
            let Some(required) = self.own_summary.required.get_mut(source.index())
            else {
                continue;
            };
            let narrowed = required.allowed.intersect(allowed);
            if narrowed.is_empty() {
                let found = required.allowed.first_class();
                return Err(mismatch(
                    found.unwrap_or(ValueClass::Scalar(ScalarClass::I32)),
                ));
            }
            required.allowed = narrowed;
            required.expected = Some(tighter_expected(required.expected, expected));
        }
        Ok(())
    }

    fn origin(&self, origin: OriginId) -> Check {
        if origin == OriginId::NONE || self.program.origin(origin).is_some() {
            Ok(())
        } else {
            Err(VerifyErrorKind::UnknownOrigin(origin))
        }
    }
}

/// Checks VI1 of the implementation table of `program`, whose type table
/// passed VT1 and has the arities `arities`.
fn check_implementations(program: &Program, arities: &[u32]) -> Check {
    // The first row of each interface, which the others agree with, and the
    // operand count of the first entry of each member of each interface.
    let mut firsts: HashMap<u32, &Implementation> = HashMap::new();
    let mut signatures: HashMap<(u32, u32), u32> = HashMap::new();
    for (index, row) in program.implementations.iter().enumerate() {
        let implementation = u32::try_from(index).unwrap_or(u32::MAX);
        let shape = VerifyErrorKind::ImplementationShape { implementation };
        if row.binders > crate::MAX_TYPE_PARAMS {
            return Err(shape);
        }
        let keys = std::iter::once(&row.receiver).chain(&row.arguments);
        for node in keys.clone().chain(&row.choices) {
            let Some(arity) = arities.get(node.index()).copied() else {
                return Err(VerifyErrorKind::UnknownType(*node));
            };
            if arity > row.binders {
                return Err(VerifyErrorKind::ImplementationScope {
                    implementation,
                    node: *node,
                });
            }
        }
        let fixed = binders_of(program, keys);
        if let Some(binder) = (0..row.binders).find(|binder| !fixed.contains(binder)) {
            return Err(VerifyErrorKind::UnfixedBinder {
                implementation,
                binder,
            });
        }
        let first = *firsts.entry(row.interface).or_insert(row);
        if first.arguments.len() != row.arguments.len()
            || first.choices.len() != row.choices.len()
            || row
                .members
                .windows(2)
                .any(|pair| matches!(pair, [(left, _), (right, _)] if left >= right))
        {
            return Err(shape);
        }
        for (member, entry) in &row.members {
            let function = program
                .function(*entry)
                .ok_or(VerifyErrorKind::UnknownFunction(*entry))?;
            if !function.env {
                return Err(VerifyErrorKind::FunctionValueWithoutEnvironment(*entry));
            }
            let params = *signatures
                .entry((row.interface, *member))
                .or_insert(function.params);
            if params != function.params {
                return Err(VerifyErrorKind::MemberSignature {
                    interface: row.interface,
                    member: *member,
                });
            }
        }
    }
    Ok(())
}

/// The parameter positions reachable from `nodes` of the type table of
/// `program`, which passed VT1.
fn binders_of<'a>(
    program: &Program,
    nodes: impl Iterator<Item = &'a TypeRef>,
) -> BTreeSet<u32> {
    let mut seen = BTreeSet::new();
    let mut found = BTreeSet::new();
    let mut work: Vec<TypeRef> = nodes.copied().collect();
    while let Some(node) = work.pop() {
        if !seen.insert(node.0) {
            continue;
        }
        let Some(entry) = program.type_node(node) else {
            continue;
        };
        if entry.form == crate::TypeForm::Param {
            found.insert(entry.head);
        }
        work.extend(entry.components.iter().copied());
    }
    found
}

/// The one of two classes required of one value that permits less.
const fn tighter_expected(
    existing: Option<ExpectedClass>,
    incoming: ExpectedClass,
) -> ExpectedClass {
    match existing {
        Some(existing) if existing.mask().is_within(incoming.mask()) => existing,
        _ => incoming,
    }
}

/// Holds a borrowed operand list to the frame. The bridge bounds the list
/// before reading it, and borrowed slots can repeat, so checking each index
/// alone would not enforce that bound. A consumed list names no slot twice,
/// which bounds it already.
const fn fits_frame(state: &[State], args: &[Slot]) -> Check {
    if args.len() > state.len() {
        return Err(VerifyErrorKind::FrameTooSmall);
    }
    Ok(())
}

fn slot_state(state: &mut [State], slot: Slot) -> Result<&mut State, VerifyErrorKind> {
    state
        .get_mut(slot.index())
        .ok_or(VerifyErrorKind::UnknownSlot(slot))
}

fn read(state: &mut [State], slot: Slot) -> Check<InfoId> {
    match *slot_state(state, slot)? {
        State::Full(info) => Ok(info),
        State::Empty | State::Unknown => Err(VerifyErrorKind::ReadOfEmpty(slot)),
    }
}

fn write(state: &mut [State], slot: Slot, info: InfoId) -> Check {
    let state = slot_state(state, slot)?;
    match *state {
        State::Empty => {
            *state = State::Full(info);
            Ok(())
        }
        State::Full(_) | State::Unknown => Err(VerifyErrorKind::WriteOfFull(slot)),
    }
}

fn consume(state: &mut [State], slots: &[Slot]) -> Check<Vec<InfoId>> {
    for (position, slot) in slots.iter().enumerate() {
        if slots.iter().take(position).any(|earlier| earlier == slot) {
            return Err(VerifyErrorKind::ConsumedTwice(*slot));
        }
    }
    let mut out = Vec::with_capacity(slots.len());
    for slot in slots {
        let info = read(state, *slot)?;
        *slot_state(state, *slot)? = State::Empty;
        out.push(info);
    }
    Ok(out)
}
