//! The text form of a [`Program`]: what a test failure or a snapshot shows.
//!
//! The form is deterministic and complete. It prints every field the types
//! hold, in the order the types hold them, and it reads nothing but the
//! program: no address, no hash order, no clock. Two programs that differ in
//! any field print different text. Strings are printed with Rust's debug
//! escaping, so a name or constant cannot be confused with the layout around
//! it.
//!
//! ```text
//! program entry=f0 globals=[f1]
//!   params
//!     p0 "@dir" required
//!     p1 "@log" optional some=1 none=0
//!   constants
//!     c0 str "hi"
//!   origins
//!     o1 "a.vib" 0..4
//!   heads
//!     h0 record ["a", "b"]
//!   types
//!     t0 i32 0 []
//!     t1 list 0 [t0]
//!     t2 record h0 [t0, t1]
//!   implementations
//!     i0 interface=0 binders=0 receiver=t0 arguments=[] choices=[] members=[0=f1]
//! fn f0 "main" params=2 env=false slots=5
//!   b0:
//!     s2 = scalar I64 7
//!     s3 = const c0
//!     s4 = type t1
//!     return s3
//! ```
//!
//! The `params` section lists the entry's parameters, `p<n>` being the
//! parameter in slot `n` of the entry; a program whose entry has none prints
//! no such section. The `heads` and `types` sections list the head rows and
//! the nodes of the type table, and a program without one prints neither. A
//! node prints its form, its head, as `h<n>` when it names a head row, and
//! its components. The `implementations` section lists the rows of the
//! implementation table, `i<n>` being row `n`, and a program without one
//! prints none.
//! Slots print as `s<n>`, blocks as `b<n>`, functions as `f<n>`, constants as
//! `c<n>`, module values as `g<n>`, and origin ordinals as `o<n>`, where `o0`
//! is "no origin", and type nodes as `t<n>`. An indirect callee prints as
//! `*s<n>` followed by `o<n>` when its call origin is known.

use std::fmt::{self, Display, Formatter};

use crate::{
    Callee, Constant, Function, Inst, OriginId, Part, Program, Slot, Terminator,
    TypeHead, TypeRef,
};

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "program entry=f{} globals=", self.entry.0)?;
        list(f, self.globals.iter().map(|id| format!("f{}", id.0)))?;
        writeln!(f)?;
        if !self.entry_params.is_empty() {
            writeln!(f, "  params")?;
        }
        for (index, param) in self.entry_params.iter().enumerate() {
            write!(f, "    p{index} {:?} ", param.leaf)?;
            match param.optional {
                Some((some, none)) => writeln!(f, "optional some={some} none={none}")?,
                None => writeln!(f, "required")?,
            }
        }
        writeln!(f, "  constants")?;
        for (index, constant) in self.constants.iter().enumerate() {
            match constant {
                Constant::Str(text) => writeln!(f, "    c{index} str {text:?}")?,
                Constant::Bytes(bytes) => writeln!(f, "    c{index} bytes {bytes:?}")?,
                Constant::Atom(name) => writeln!(f, "    c{index} atom {name:?}")?,
            }
        }
        writeln!(f, "  origins")?;
        for (index, origin) in self.origins.iter().enumerate() {
            writeln!(
                f,
                "    o{} {:?} {:?}",
                index.saturating_add(1),
                origin.source_id(),
                origin.span()
            )?;
        }
        if !self.type_heads.is_empty() {
            writeln!(f, "  heads")?;
        }
        for (index, head) in self.type_heads.iter().enumerate() {
            write!(f, "    h{index} ")?;
            head_text(f, head)?;
            writeln!(f)?;
        }
        if !self.types.is_empty() {
            writeln!(f, "  types")?;
        }
        for (index, node) in self.types.iter().enumerate() {
            write!(f, "    t{index} {} ", node.form.name())?;
            if node.form.has_head_row() {
                write!(f, "h{} ", node.head)?;
            } else {
                write!(f, "{} ", node.head)?;
            }
            list(f, node.components.iter().map(|id| format!("t{}", id.0)))?;
            writeln!(f)?;
        }
        if !self.implementations.is_empty() {
            writeln!(f, "  implementations")?;
        }
        for (index, row) in self.implementations.iter().enumerate() {
            write!(
                f,
                "    i{index} interface={} binders={} receiver=t{} arguments=",
                row.interface, row.binders, row.receiver.0
            )?;
            list(f, type_refs(&row.arguments))?;
            write!(f, " choices=")?;
            list(f, type_refs(&row.choices))?;
            write!(f, " members=")?;
            list(
                f,
                row.members
                    .iter()
                    .map(|(member, entry)| format!("{member}=f{}", entry.0)),
            )?;
            writeln!(f)?;
        }
        for (index, function) in self.functions.iter().enumerate() {
            function_text(f, index, function)?;
        }
        Ok(())
    }
}

fn type_refs(refs: &[TypeRef]) -> impl Iterator<Item = String> + '_ {
    refs.iter().map(|id| format!("t{}", id.0))
}

fn head_text(f: &mut Formatter<'_>, head: &TypeHead) -> fmt::Result {
    let entities = |f: &mut Formatter<'_>, effects: &[vibra_ir::EntityRef]| {
        list(
            f,
            effects
                .iter()
                .map(|entity| format!("{:?} {:?}", entity.path(), entity.seed())),
        )
    };
    match head {
        TypeHead::AtomSingleton(text) => write!(f, "atomSingleton {text:?}"),
        TypeHead::Record(names) => write!(f, "record {names:?}"),
        TypeHead::Fn { positional, labels } => {
            write!(f, "fn positional={positional} {labels:?}")
        }
        TypeHead::Proc {
            positional,
            labels,
            effects,
        } => {
            write!(f, "proc positional={positional} {labels:?} ")?;
            entities(f, effects)
        }
        TypeHead::Intent { effects } => {
            write!(f, "intent ")?;
            entities(f, effects)
        }
        TypeHead::Declared { entity, arguments } => write!(
            f,
            "declared {:?} {:?} arguments={arguments}",
            entity.path(),
            entity.seed()
        ),
        TypeHead::Interface {
            entity,
            positional,
            associated,
        } => write!(
            f,
            "interface {:?} {:?} positional={positional} {associated:?}",
            entity.path(),
            entity.seed()
        ),
    }
}

fn function_text(
    f: &mut Formatter<'_>,
    index: usize,
    function: &Function,
) -> fmt::Result {
    writeln!(
        f,
        "fn f{index} {:?} params={} env={} slots={}",
        function.name, function.params, function.env, function.slots
    )?;
    for (block_index, block) in function.blocks.iter().enumerate() {
        writeln!(f, "  b{block_index}:")?;
        for inst in &block.insts {
            write!(f, "    ")?;
            inst_text(f, inst)?;
            writeln!(f)?;
        }
        write!(f, "    ")?;
        term_text(f, &block.term)?;
        writeln!(f)?;
    }
    Ok(())
}

fn inst_text(f: &mut Formatter<'_>, inst: &Inst) -> fmt::Result {
    match inst {
        Inst::Scalar { dst, class, bits } => {
            write!(f, "{} = scalar {class:?} {bits}", slot(*dst))
        }
        Inst::Constant { dst, constant } => {
            write!(f, "{} = const c{}", slot(*dst), constant.0)
        }
        Inst::Reduce => f.write_str("reduce"),
        Inst::Copy { dst, src } => write!(f, "{} = copy {}", slot(*dst), slot(*src)),
        Inst::Move { dst, src } => write!(f, "{} = move {}", slot(*dst), slot(*src)),
        Inst::Drop { slot: dropped } => write!(f, "drop {}", slot(*dropped)),
        Inst::Op { dst, op, args } => {
            write!(f, "{} = op {op:?} ", slot(*dst))?;
            slots(f, args)
        }
        Inst::Intrinsic {
            dst,
            intrinsic,
            args,
            origin,
        } => {
            write!(f, "{} = intrinsic {:?} ", slot(*dst), intrinsic.symbol())?;
            slots(f, args)?;
            write!(f, " {}", origin_text(*origin))
        }
        Inst::Build {
            dst,
            kind,
            variant,
            cells,
        } => {
            write!(f, "{} = build {kind:?} variant={variant} ", slot(*dst))?;
            slots(f, cells)
        }
        Inst::Cell { dst, object, index } => {
            write!(f, "{} = cell {} .{index}", slot(*dst), slot(*object))
        }
        Inst::Variant { dst, object } => {
            write!(f, "{} = variant {}", slot(*dst), slot(*object))
        }
        Inst::Function {
            dst,
            function,
            captures,
        } => {
            write!(f, "{} = function f{} ", slot(*dst), function.0)?;
            slots(f, captures)
        }
        Inst::Plan {
            dst,
            function,
            captures,
        } => {
            write!(f, "{} = plan f{} ", slot(*dst), function.0)?;
            slots(f, captures)
        }
        Inst::Type { dst, ty } => write!(f, "{} = type t{}", slot(*dst), ty.0),
        Inst::Instantiate { dst, ty, args } => {
            write!(f, "{} = instantiate t{} ", slot(*dst), ty.0)?;
            slots(f, args)
        }
        Inst::Select {
            dst,
            interface,
            part,
            receiver,
            arguments,
        } => {
            let part = match part {
                Part::Member(member) => format!("member={member}"),
                Part::Choice(choice) => format!("choice={choice}"),
            };
            write!(
                f,
                "{} = select interface={interface} {part} {} ",
                slot(*dst),
                slot(*receiver)
            )?;
            slots(f, arguments)
        }
        Inst::Sealed { dst, object } => {
            write!(f, "{} = sealed {}", slot(*dst), slot(*object))
        }
    }
}

fn term_text(f: &mut Formatter<'_>, term: &Terminator) -> fmt::Result {
    match term {
        Terminator::Jump(target) => write!(f, "jump b{}", target.0),
        Terminator::Branch {
            cond,
            then_block,
            else_block,
        } => write!(
            f,
            "branch {} then b{} else b{}",
            slot(*cond),
            then_block.0,
            else_block.0
        ),
        Terminator::Switch {
            value,
            targets,
            default,
        } => {
            write!(f, "switch {} ", slot(*value))?;
            list(f, targets.iter().map(|target| format!("b{}", target.0)))?;
            write!(f, " default b{}", default.0)
        }
        Terminator::Call {
            callee,
            args,
            dst,
            resume,
        } => {
            write!(f, "{} = call {} ", slot(*dst), callee_text(*callee))?;
            slots(f, args)?;
            write!(f, " -> b{}", resume.0)
        }
        Terminator::TailCall { callee, args } => {
            write!(f, "tailcall {} ", callee_text(*callee))?;
            slots(f, args)
        }
        Terminator::TestWorld {
            op,
            args,
            dst,
            resume,
        } => {
            write!(
                f,
                "{} = world {:?} ",
                slot(*dst),
                op.map_or("root", |member| member.symbol())
            )?;
            slots(f, args)?;
            write!(f, " -> b{}", resume.0)
        }
        Terminator::Host {
            op,
            grant,
            args,
            shape,
            dst,
            resume,
        } => {
            write!(
                f,
                "{} = host {:?} grant={} ",
                slot(*dst),
                op.symbol(),
                slot(*grant)
            )?;
            slots(f, args)?;
            write!(f, " ok={} err={} ", shape.ok, shape.err)?;
            list(
                f,
                shape
                    .cases
                    .iter()
                    .map(|(name, index)| format!("{name}={index}")),
            )?;
            write!(f, " -> b{}", resume.0)
        }
        Terminator::Global {
            global,
            dst,
            resume,
        } => write!(f, "{} = global g{} -> b{}", slot(*dst), global.0, resume.0),
        Terminator::Return { value } => write!(f, "return {}", slot(*value)),
        Terminator::Trap { trap, origin } => {
            write!(f, "trap {trap:?} {}", origin_text(*origin))
        }
    }
}

fn slot(slot: Slot) -> String {
    format!("s{}", slot.0)
}

fn origin_text(origin: OriginId) -> String {
    format!("o{}", origin.0)
}

fn callee_text(callee: Callee) -> String {
    match callee {
        Callee::Direct(id) => format!("f{}", id.0),
        Callee::Indirect(held, OriginId::NONE) => format!("*{}", slot(held)),
        Callee::Indirect(held, at) => format!("*{} {}", slot(held), origin_text(at)),
        Callee::Plan { plan, origin } => {
            format!("await {} {}", slot(plan), origin_text(origin))
        }
    }
}

fn slots(f: &mut Formatter<'_>, items: &[Slot]) -> fmt::Result {
    list(f, items.iter().map(|item| slot(*item)))
}

fn list(f: &mut Formatter<'_>, items: impl Iterator<Item = String>) -> fmt::Result {
    write!(f, "[")?;
    for (position, item) in items.enumerate() {
        if position > 0 {
            write!(f, ", ")?;
        }
        write!(f, "{item}")?;
    }
    write!(f, "]")
}
