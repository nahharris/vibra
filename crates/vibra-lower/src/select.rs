//! Contract calls whose member the descriptors select at run time
//! (`docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Selection and dynamic
//! dispatch").
//!
//! A call on a receiver open in a type parameter of its activation names no
//! member statically. It writes the descriptor of the receiver's type and
//! those of the interface's positional arguments, and [`Inst::Select`]
//! matches them against the implementation table: the selected row gives a
//! function value over its entry for the member, which holds the descriptor
//! of each binder the match bound. The call then passes the descriptors of
//! the member's own type arguments and its operands to that value.
//!
//! An entry is a wrapper this module writes, one for each row and each member
//! a call selects. It reads the binders the key fixes from its environment,
//! fixes each other binder of the implementation as the choice a label of a
//! bound names, by a selection of that choice, and tail-calls the member's
//! function with every binder in front of the operands, as a static call of
//! that function passes them.

use std::collections::{BTreeMap, BTreeSet};

use vibra_exec::{
    Block, Callee, FUNCTION_CAPTURES, FuncId, Function, Implementation as Row, Inst,
    Part, Slot, Terminator, TypeForm, TypeHead, TypeInterner,
};
use vibra_ir::{
    CheckedFunction, CheckedModuleSet, ContractCall, FunctionBody, Implementation,
    Library, SourceOrigin, Type, TypeId,
};

use super::LowerError::{self, Malformed};
use super::compare::{self, Comparison, Shape};
use super::layout::{self, Scope};

type Result<T> = std::result::Result<T, LowerError>;

fn index(value: usize) -> Result<u32> {
    u32::try_from(value).map_err(|_| Malformed("index exceeds the execution IR range"))
}

/// A binder of an implementation that its key leaves open, fixed by the
/// label `label` of the bound of the binder `bounded`, whose interface is
/// `interface` at `arguments`: the choice the implementation of that bound
/// gives for the label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Derived {
    binder: usize,
    bounded: usize,
    interface: TypeId,
    arguments: Vec<Type>,
    label: String,
}

/// How an entry fixes the binders of an implementation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// The binders the key fixes, in ascending order: binder `key[j]` is the
    /// binder `j` of the row, which the entry reads from its environment.
    key: Vec<usize>,
    /// The other binders, in an order in which each derives from binders
    /// already fixed.
    derived: Vec<Derived>,
}

/// Each binder `ty` mentions.
fn mark(ty: &Type, fixed: &mut [bool]) {
    ty.visit(&mut |inner| {
        if let Type::Binder(position) = inner
            && let Some(slot) = fixed.get_mut(*position)
        {
            *slot = true;
        }
    });
}

/// Whether every binder `ty` mentions is fixed.
fn all_fixed(ty: &Type, fixed: &[bool]) -> bool {
    let mut all = true;
    ty.visit(&mut |inner| {
        if let Type::Binder(position) = inner {
            all &= fixed.get(*position).copied().unwrap_or(false);
        }
    });
    all
}

/// Whether the descriptor of `ty` can be written once `fixed` binders are:
/// a binder is its descriptor, and any other type is instantiated over the
/// descriptors of the binders below its arity, each of which is then fixed.
fn writable(ty: &Type, fixed: &[bool]) -> bool {
    match ty {
        Type::Binder(position) => fixed.get(*position).copied().unwrap_or(false),
        _ => (0..layout::arity(ty)).all(|position| fixed.get(position) == Some(&true)),
    }
}

/// How the entries of `implementation` fix its binders: `None` when a binder
/// is fixed neither by the key nor by a label of a bound that names it bare,
/// or when a bound's arguments cannot be written when it is read.
pub(super) fn plan(implementation: &Implementation) -> Option<Plan> {
    let binders = implementation.binders();
    let mut fixed = vec![false; binders.len()];
    mark(implementation.receiver(), &mut fixed);
    for argument in &implementation.contract().arguments {
        mark(argument, &mut fixed);
    }
    let key = (0..binders.len())
        .filter(|position| fixed.get(*position) == Some(&true))
        .collect::<Vec<_>>();
    let mut derived = Vec::new();
    let mut changed = true;
    while changed {
        changed = false;
        for (bounded, binder) in binders.iter().enumerate() {
            let Some(bound) = binder.bound() else {
                continue;
            };
            let arguments = &bound.contract.arguments;
            if fixed.get(bounded) != Some(&true)
                || !arguments.iter().all(|ty| all_fixed(ty, &fixed))
            {
                continue;
            }
            for (label, choice) in bound.choices.entries() {
                if all_fixed(choice, &fixed) {
                    continue;
                }
                // A label that names a binder inside another type would take
                // the choice apart, which no instruction does.
                let Type::Binder(position) = choice else {
                    return None;
                };
                if !arguments.iter().all(|ty| writable(ty, &fixed)) {
                    return None;
                }
                *fixed.get_mut(*position)? = true;
                derived.push(Derived {
                    binder: *position,
                    bounded,
                    interface: bound.contract.interface.clone(),
                    arguments: arguments.clone(),
                    label: label.clone(),
                });
                changed = true;
            }
        }
    }
    fixed
        .iter()
        .all(|fixed| *fixed)
        .then_some(Plan { key, derived })
}

/// `ty`, a type of an implementation open in its binders, as a type of its
/// row, open in the binders `key` lists: `None` when it mentions another.
fn over_key(ty: &Type, key: &[usize], binders: usize) -> Option<Type> {
    let mut fixed = vec![false; binders];
    for position in key {
        *fixed.get_mut(*position)? = true;
    }
    if !all_fixed(ty, &fixed) {
        return None;
    }
    let mut renamed = vec![Type::Never; binders];
    for (row, position) in key.iter().enumerate() {
        *renamed.get_mut(*position)? = Type::Binder(row);
    }
    Some(ty.instantiate(&renamed))
}

/// Whether the interface `interface` is one a type may implement with no
/// declaration.
fn structural(set: &CheckedModuleSet, interface: &TypeId) -> bool {
    compared(set, interface).is_some()
}

/// For `Equatable` and `Ordered`, whose structural rows the lowering writes,
/// the member those rows compare by and whether it orders.
fn compared(
    set: &CheckedModuleSet,
    interface: &TypeId,
) -> Option<(&'static str, bool)> {
    if set.library().get(Library::Equatable) == Some(interface) {
        Some(("equal", false))
    } else if set.library().get(Library::Ordered) == Some(interface) {
        Some(("compare", true))
    } else {
        None
    }
}

/// The shapes of the structural rows a program can select: each atom,
/// tuple and record shape of a type in `types`, the table of every
/// descriptor the program writes. A descriptor at run time is one of those
/// nodes or one instantiated from them, so its shape is among them.
fn shapes(types: &TypeInterner) -> Result<Vec<Shape>> {
    let heads = types.heads();
    let head = |at: u32| {
        heads
            .get(usize::try_from(at).unwrap_or(usize::MAX))
            .ok_or(Malformed("a type node without its head row"))
    };
    let mut found = BTreeSet::new();
    for node in types.nodes() {
        let shape = match node.form {
            TypeForm::Atom => Shape::Atom,
            TypeForm::AtomSingleton => match head(node.head)? {
                TypeHead::AtomSingleton(text) => Shape::Singleton(text.clone()),
                _ => return Err(Malformed("an atom node without its text")),
            },
            TypeForm::Tuple => Shape::Tuple(node.components.len()),
            TypeForm::Record => match head(node.head)? {
                TypeHead::Record(names) => Shape::Record(names.clone()),
                _ => return Err(Malformed("a record node without its names")),
            },
            _ => continue,
        };
        found.insert(shape);
    }
    Ok(found.into_iter().collect())
}

/// A row of the table: a declared implementation, or the structural one of
/// a shape.
enum Key<'s> {
    Declared(&'s Implementation),
    Structural(Shape),
}

/// What an entry reads of its row.
struct View {
    binders: usize,
    plan: Plan,
    receiver: Type,
    arguments: Vec<Type>,
    choices: Vec<(String, Type)>,
}

impl Key<'_> {
    fn view(&self) -> Result<View> {
        Ok(match self {
            Self::Declared(row) => View {
                binders: row.binders().len(),
                plan: plan(row).ok_or(Malformed("a binder no selection fixes"))?,
                receiver: row.receiver().clone(),
                arguments: row.contract().arguments.clone(),
                choices: row
                    .choices()
                    .entries()
                    .iter()
                    .map(|(name, ty)| (name.clone(), ty.clone()))
                    .collect(),
            },
            Self::Structural(shape) => View {
                binders: shape.binders(),
                plan: Plan {
                    key: (0..shape.binders()).collect(),
                    derived: Vec::new(),
                },
                receiver: shape.receiver()?,
                arguments: Vec::new(),
                choices: Vec::new(),
            },
        })
    }

    /// The function of the member `member` of `interface` this row enters:
    /// for a structural row, a default of the interface.
    fn target(
        &self,
        set: &CheckedModuleSet,
        interface: &TypeId,
        member: &str,
    ) -> Option<usize> {
        match self {
            Self::Declared(row) => target(set, row, member),
            Self::Structural(_) => {
                set.interfaces().get(interface)?.member(member)?.default
            }
        }
    }
}

/// The rows of `interface` in the table: its implementations in the order of
/// the module set, then, for `Equatable` and `Ordered`, the structural row of
/// each shape of `shapes`. A
/// declared row of the two whose members the program leaves out is left out
/// too: no descriptor the program writes matches its key (`crate::bodies`).
fn keys<'s>(
    set: &'s CheckedModuleSet,
    interface: &'s TypeId,
    shapes: &[Shape],
    ids: &BTreeMap<usize, FuncId>,
) -> Vec<Key<'s>> {
    let structural = structural(set, interface);
    let mut keys = rows(set, interface)
        .filter(|row| {
            !structural
                || row.members().is_empty()
                || row.members().iter().any(|(_, id)| ids.contains_key(id))
        })
        .map(Key::Declared)
        .collect::<Vec<_>>();
    if compared(set, interface).is_some() {
        keys.extend(shapes.iter().cloned().map(Key::Structural));
    }
    keys
}

/// The implementations of `interface`, in the order of the module set.
fn rows<'s>(
    set: &'s CheckedModuleSet,
    interface: &'s TypeId,
) -> impl Iterator<Item = &'s Implementation> + 's {
    set.implementations()
        .iter()
        .filter(move |row| row.contract().interface == *interface)
}

/// The associated types of `interface`, in canonical name order: the order
/// of the choices of its rows.
fn associated(set: &CheckedModuleSet, interface: &TypeId) -> Option<Vec<String>> {
    let mut names = set.interfaces().get(interface)?.associated().to_vec();
    names.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    Some(names)
}

/// Whether the label `label` of `interface` can be selected: the interface
/// has a row, has none without a declaration, and each row gives the label a
/// choice open in the binders of its key alone.
fn choice_selectable(set: &CheckedModuleSet, interface: &TypeId, label: &str) -> bool {
    if structural(set, interface) {
        return false;
    }
    let mut any = false;
    for row in rows(set, interface) {
        any = true;
        let Some(plan) = plan(row) else {
            return false;
        };
        let given = row.choices().get(label);
        if given
            .and_then(|choice| over_key(choice, &plan.key, row.binders().len()))
            .is_none()
        {
            return false;
        }
    }
    any
}

/// The checked source never replaces a declared default. A host-bound
/// declaration may still have a supplied implementation on a model.
fn target(set: &CheckedModuleSet, row: &Implementation, member: &str) -> Option<usize> {
    row.member(member).or_else(|| {
        set.interfaces()
            .get(&row.contract().interface)?
            .member(member)?
            .default
    })
}

/// The prefix of the signature belongs to the interface for an inherited
/// body and to the implementation otherwise. The rest belongs to the member.
fn own_binders(row: &Implementation, function: &CheckedFunction) -> Option<usize> {
    own(
        row.contract().arguments.len(),
        row.binders().len(),
        function,
    )
}

/// [`own_binders`] of a row with `arguments` positional arguments and
/// `binders` binders.
fn own(arguments: usize, binders: usize, function: &CheckedFunction) -> Option<usize> {
    let prefix = if Scope::of(function).is_default() {
        arguments
    } else {
        binders
    };
    function.signature.binders().len().checked_sub(prefix)
}

/// Every possible entry must be able to construct the selected activation.
pub(super) fn selectable(set: &CheckedModuleSet, call: &ContractCall) -> bool {
    if call.receiver.is_interface_value() {
        return false;
    }
    supplied_by_every_row(set, call)
}

/// Whether the contract call `call`, whose receiver is an interface value,
/// is lowered as a selection on the descriptor the value holds: the member
/// has a receiver slot, and every row of the interface can construct its
/// activation as [`selectable`] requires.
pub(super) fn held(set: &CheckedModuleSet, call: &ContractCall) -> bool {
    call.receiver.is_interface_value()
        && set
            .interfaces()
            .get(&call.interface)
            .and_then(|interface| interface.member(&call.member))
            .is_some_and(|member| member.signature.receiver().is_some())
        && supplied_by_every_row(set, call)
}

/// Whether no value can reach the contract call `call`: nothing implements its
/// interface, which no type implements without a declaration. A receiver open
/// in the activation is then never given a type, and an interface value never
/// holds one, so the call is checked and never runs. A call through an
/// interface value still names a member with a receiver slot, of an interface
/// without a host-bound member: a value of such an interface can hold a sealed
/// grant, which no row implements.
pub(super) fn vacant(set: &CheckedModuleSet, call: &ContractCall) -> bool {
    let Some(interface) = set.interfaces().get(&call.interface) else {
        return false;
    };
    let Some(member) = interface.member(&call.member) else {
        return false;
    };
    let sealed = || {
        interface
            .members()
            .iter()
            .filter_map(|member| set.functions().get(member.default?))
            .any(|function| matches!(function.body, FunctionBody::Host(_)))
    };
    let held = call.receiver.is_interface_value();
    (!held || member.signature.receiver().is_some() && !sealed())
        && !structural(set, &call.interface)
        && rows(set, &call.interface).next().is_none()
}

/// Whether the interface of `call` declares the member, has a row, and every
/// row can construct the activation of the member and give every choice its
/// entry selects. A structural row of `Equatable` or `Ordered` always can:
/// its `equal` or `compare` is written for it, and every other member is a
/// default of `Ordered`, which takes no binder of the row.
fn supplied_by_every_row(set: &CheckedModuleSet, call: &ContractCall) -> bool {
    if set
        .interfaces()
        .get(&call.interface)
        .and_then(|interface| interface.member(&call.member))
        .is_none()
    {
        return false;
    }
    let mut any = structural(set, &call.interface);
    for row in rows(set, &call.interface) {
        any = true;
        let Some(plan) = plan(row) else {
            return false;
        };
        if target(set, row, &call.member)
            .and_then(|id| set.functions().get(id))
            .and_then(|function| own_binders(row, function))
            != Some(call.member_arguments.len())
            || !plan.derived.iter().all(|derived| {
                choice_selectable(set, &derived.interface, &derived.label)
            })
        {
            return false;
        }
    }
    any
}

/// An omitted label gets a separate entry with the same dispatch key and
/// member descriptors, but no value operands. Each distinct body supplies
/// its checked constant under its own scope.
#[derive(Clone, Debug)]
struct Member {
    name: String,
    label: Option<String>,
    defaults: BTreeMap<usize, FuncId>,
}

/// An interface the program selects from.
#[derive(Debug)]
struct Named {
    interface: TypeId,
    /// The members its calls select, by member number.
    members: Vec<Member>,
    /// Whether an entry selects one of its choices.
    choices: bool,
}

/// The interfaces, members and choices the selections of a program name, by
/// the numbers [`Inst::Select`] gives them: an interface in the order first
/// named, and a member in the order first selected. A choice is numbered by
/// its name in canonical order.
#[derive(Debug, Default)]
pub(super) struct Table {
    named: Vec<Named>,
}

impl Table {
    fn interface(&mut self, interface: &TypeId, choices_only: bool) -> Result<usize> {
        if let Some(position) = self.named.iter().position(|named| {
            named.interface == *interface && (!choices_only || named.members.is_empty())
        }) {
            return Ok(position);
        }
        self.named.push(Named {
            interface: interface.clone(),
            members: Vec::new(),
            choices: false,
        });
        Ok(self.named.len() - 1)
    }

    /// The numbers of the interface `interface` and of its member `member`.
    pub(super) fn member(
        &mut self,
        set: &CheckedModuleSet,
        ids: &BTreeMap<usize, FuncId>,
        call: &ContractCall,
        label: Option<&str>,
        mut constant: impl FnMut(&CheckedFunction, &str) -> Result<FuncId>,
    ) -> Result<(u32, u32)> {
        let at = self.interface(&call.interface, false)?;
        let members = &mut self
            .named
            .get_mut(at)
            .ok_or(Malformed("unknown interface"))?
            .members;
        let number = match members
            .iter()
            .position(|m| m.name == call.member && m.label.as_deref() == label)
        {
            Some(number) => number,
            None => {
                let mut defaults = BTreeMap::new();
                if let Some(label) = label {
                    for row in rows(set, &call.interface) {
                        let id = target(set, row, &call.member)
                            .ok_or(Malformed("missing member"))?;
                        if !ids.contains_key(&id) {
                            continue;
                        }
                        if let std::collections::btree_map::Entry::Vacant(entry) =
                            defaults.entry(id)
                        {
                            let function = set
                                .functions()
                                .get(id)
                                .ok_or(Malformed("unknown member"))?;
                            entry.insert(constant(function, label)?);
                        }
                    }
                }
                members.push(Member {
                    name: call.member.clone(),
                    label: label.map(str::to_owned),
                    defaults,
                });
                members.len() - 1
            }
        };
        Ok((index(at)?, index(number)?))
    }

    /// The numbers of the interface `interface` and of its choice `label`.
    fn choice(
        &mut self,
        set: &CheckedModuleSet,
        interface: &TypeId,
        label: &str,
    ) -> Result<(u32, u32)> {
        let names = associated(set, interface).ok_or(Malformed("unknown interface"))?;
        let number = names
            .iter()
            .position(|name| name == label)
            .ok_or(Malformed("unknown associated type"))?;
        // A bound can ask for a choice of a key whose conversion is
        // never called. Keep its rows separate from the narrower set
        // of callable entries (VS requires every row to have the member).
        let destination = set.interfaces().get(interface).is_some_and(|definition| {
            matches!(definition.members(), [member]
                if member.signature.receiver().is_none() && member.default.is_none())
        });
        let at = self.interface(interface, destination)?;
        self.named
            .get_mut(at)
            .ok_or(Malformed("unknown interface"))?
            .choices = true;
        Ok((index(at)?, index(number)?))
    }

    /// Writes an entry for each row of each interface named and each member
    /// selected from it, after `functions`, and answers the implementation
    /// table. `origins` gains the origin of each instruction of an entry,
    /// the member's own, and `types` the keys and choices of the rows.
    pub(super) fn finish(
        mut self,
        set: &CheckedModuleSet,
        ids: &BTreeMap<usize, FuncId>,
        functions: &mut Vec<Function>,
        origins: &mut Vec<SourceOrigin>,
        types: &mut TypeInterner,
    ) -> Result<Vec<Row>> {
        let shapes = shapes(types)?;
        // The entry of a tuple or a record row selects the comparison of
        // each component, so the member it compares by is selected too.
        if shapes.iter().any(|shape| !shape.is_atom()) {
            for named in &mut self.named {
                if let Some((name, _)) = compared(set, &named.interface)
                    && !named.members.is_empty()
                    && !named
                        .members
                        .iter()
                        .any(|member| member.name == name && member.label.is_none())
                {
                    named.members.push(Member {
                        name: name.to_owned(),
                        label: None,
                        defaults: BTreeMap::new(),
                    });
                }
            }
        }
        // The entries of each row of each interface, by member number. An
        // entry may name another interface's choice, which adds that
        // interface last, with no member to write an entry for.
        let mut entries: Vec<Vec<Vec<(u32, FuncId)>>> = Vec::new();
        let mut at = 0;
        while let Some(named) = self.named.get(at) {
            let interface = named.interface.clone();
            let members = named.members.clone();
            let mut of_rows = Vec::new();
            for key in keys(set, &interface, &shapes, ids) {
                let view = key.view()?;
                let mut own = Vec::new();
                for (number, member) in members.iter().enumerate() {
                    let entry = match (&key, compared(set, &interface)) {
                        (Key::Structural(shape), Some((name, order)))
                            if member.name == name && member.label.is_none() =>
                        {
                            let comparison = if order {
                                Comparison::Order(
                                    layout::ordering_cases(set)
                                        .ok_or(Malformed("no Ordering"))?,
                                )
                            } else {
                                Comparison::Equal
                            };
                            let origin = rows(set, &interface)
                                .find_map(|row| row.member(name))
                                .and_then(|id| set.functions().get(id))
                                .map(|function| function.origin.clone())
                                .ok_or(Malformed(
                                    "a structural interface without a row",
                                ))?;
                            compare::entry(
                                shape,
                                comparison,
                                (index(at)?, index(number)?),
                                &origin,
                                origins,
                            )?
                        }
                        _ => {
                            let id = key
                                .target(set, &interface, &member.name)
                                .ok_or(Malformed("a row without the member"))?;
                            // A destination member with no reachable
                            // activation for this key has no function in the
                            // program.
                            if !ids.contains_key(&id) {
                                continue;
                            }
                            self.entry(set, ids, id, &view, member, origins, types)?
                        }
                    };
                    functions.push(entry);
                    own.push((index(number)?, FuncId(index(functions.len() - 1)?)));
                }
                of_rows.push(own);
            }
            entries.push(of_rows);
            at += 1;
        }
        let mut table = Vec::new();
        for (number, (named, entries)) in self.named.iter().zip(entries).enumerate() {
            let interface = index(number)?;
            let names = if named.choices {
                associated(set, &named.interface)
                    .ok_or(Malformed("unknown interface"))?
            } else {
                Vec::new()
            };
            for (row, members) in keys(set, &named.interface, &shapes, ids)
                .iter()
                .zip(entries)
            {
                if members.is_empty() && !named.choices {
                    continue;
                }
                let view = row.view()?;
                let mut key = |ty: &Type| {
                    let ty = over_key(ty, &view.plan.key, view.binders)
                        .ok_or(Malformed("a type of a row outside its key"))?;
                    types.intern(&ty).map_err(|_| {
                        Malformed("a type of a row is not held by the table")
                    })
                };
                let receiver = key(&view.receiver)?;
                let arguments = view
                    .arguments
                    .iter()
                    .map(&mut key)
                    .collect::<Result<Vec<_>>>()?;
                let choices = names
                    .iter()
                    .map(|name| {
                        let choice = view
                            .choices
                            .iter()
                            .find_map(|(given, ty)| (given == name).then_some(ty))
                            .ok_or(Malformed("a row without a choice"))?;
                        key(choice)
                    })
                    .collect::<Result<Vec<_>>>()?;
                table.push(Row {
                    interface,
                    binders: index(view.plan.key.len())?,
                    receiver,
                    arguments,
                    choices,
                    members,
                });
            }
        }
        Ok(table)
    }

    /// The entry of `member` for the row `view` gives, which enters the
    /// function `id`.
    #[allow(clippy::too_many_arguments)]
    fn entry(
        &mut self,
        set: &CheckedModuleSet,
        ids: &BTreeMap<usize, FuncId>,
        id: usize,
        view: &View,
        member: &Member,
        origins: &mut Vec<SourceOrigin>,
        types: &mut TypeInterner,
    ) -> Result<Function> {
        let binders = view.binders;
        let plan = &view.plan;
        let function = set
            .functions()
            .get(id)
            .ok_or(Malformed("unknown function"))?;
        let own = own(view.arguments.len(), binders, function)
            .ok_or(Malformed("wrong member binders"))?;
        let (callee, operands) = if member.label.is_some() {
            (
                *member
                    .defaults
                    .get(&id)
                    .ok_or(Malformed("missing label entry"))?,
                0,
            )
        } else {
            (
                *ids.get(&id).ok_or(Malformed("unreachable member"))?,
                layout::inputs(function.signature.type_info())
                    .ok_or(Malformed("expected a callable"))?
                    .count(),
            )
        };
        // The operands, the environment, a slot for each binder, then the
        // temporaries.
        let params = own + operands;
        let env = Slot(index(params)?);
        let first = params + 1;
        let binder = |position: usize| Ok(Slot(index(first + position)?));
        let mut next = first + binders;
        let mut insts = Vec::new();
        for (place, position) in plan.key.iter().enumerate() {
            insts.push(Inst::Cell {
                dst: binder(*position)?,
                object: env,
                index: FUNCTION_CAPTURES + index(place)?,
            });
        }
        for derived in &plan.derived {
            let mut arguments = Vec::new();
            for ty in &derived.arguments {
                let dst = Slot(index(next)?);
                next += 1;
                insts.push(descriptor(ty, dst, &binder, types)?);
                arguments.push(dst);
            }
            let (interface, choice) =
                self.choice(set, &derived.interface, &derived.label)?;
            insts.push(Inst::Select {
                dst: binder(derived.binder)?,
                interface,
                part: Part::Choice(choice),
                receiver: binder(derived.bounded)?,
                arguments: arguments.clone(),
            });
            insts.extend(arguments.into_iter().map(|slot| Inst::Drop { slot }));
        }
        let mut args = Vec::new();
        if Scope::of(function).is_default() {
            // Construct each descriptor over the full row, including any
            // binders derived above. Member arguments are already slots.
            let mut append = |args: &mut Vec<Slot>, ty: &Type| -> Result<()> {
                let dst = Slot(index(next)?);
                next += 1;
                insts.push(descriptor(ty, dst, &binder, types)?);
                args.push(dst);
                Ok(())
            };
            for ty in &view.arguments {
                append(&mut args, ty)?;
            }
            args.extend((0..index(own)?).map(Slot));
            append(&mut args, &view.receiver)?;
            for (_, ty) in &view.choices {
                append(&mut args, ty)?;
            }
        } else {
            args = (0..binders).map(binder).collect::<Result<Vec<_>>>()?;
            args.extend((0..index(own)?).map(Slot));
        }
        args.extend((index(own)?..index(params)?).map(Slot));
        origins.extend(std::iter::repeat_n(
            function.origin.clone(),
            insts.len() + 1,
        ));
        let block = Block {
            insts,
            term: Terminator::TailCall {
                callee: Callee::Direct(callee),
                args,
            },
        };
        Ok(Function::new(
            format!("{} entry", function.name),
            index(params)?,
            true,
            index(next)?,
            vec![block],
        ))
    }
}

/// The instruction that writes the descriptor of `ty`, a type open in the
/// binders of an implementation, to `dst`: a copy of the binder's
/// descriptor, the node of a closed type, or the node instantiated over the
/// descriptors of the binders below its arity.
fn descriptor(
    ty: &Type,
    dst: Slot,
    binder: &impl Fn(usize) -> Result<Slot>,
    types: &mut TypeInterner,
) -> Result<Inst> {
    if let Type::Binder(position) = ty {
        return Ok(Inst::Copy {
            dst,
            src: binder(*position)?,
        });
    }
    let arity = layout::arity(ty);
    let node = types
        .intern(ty)
        .map_err(|_| Malformed("a type of a bound is not held by the table"))?;
    if arity == 0 {
        return Ok(Inst::Type { dst, ty: node });
    }
    Ok(Inst::Instantiate {
        dst,
        ty: node,
        args: (0..arity).map(binder).collect::<Result<Vec<_>>>()?,
    })
}
