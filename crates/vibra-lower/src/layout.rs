//! Decisions shared by admission and emission. All names and indices come
//! from the checked module set, including those of the standard library.

use vibra_exec::{HOST_ROWS, ObjectKind, ReplyShape, ScalarClass};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::external::host::HostOp;
use vibra_ir::{
    CallTarget, Case, CheckedFunction, CheckedModuleSet, CheckedProgram, Constant,
    Construction, Expr, HostBinding, IntentType, Library, NamedTypes, Node, Pattern,
    Substitution, Type, TypeBody, TypeDefinition, Value, select_implementation,
};

/// A constant the lowering writes: a scalar cell of a class and its bits, or
/// text or bytes.
#[derive(Clone, Copy)]
pub(super) enum Literal<'a> {
    Scalar(ScalarClass, u64),
    Text(&'a str),
    Bytes(&'a [u8]),
    Atom(&'a str),
}

/// The cell of a 32-bit carrier holding `bits`.
fn narrow(bits: u32) -> Literal<'static> {
    Literal::Scalar(ScalarClass::I32, u64::from(bits))
}

/// The cell of an integer of the checked width: a type of at most 32 bits is
/// an `I32` cell holding the value sign-extended when signed and
/// zero-extended when not, a 64-bit type an `I64` cell holding its two's
/// complement bits. This is the representation of `vibra_nexus::arith`, so
/// every minimum, maximum and the `U64` maximum keep their value.
fn integer(value: &Value) -> Option<Literal<'static>> {
    Some(match *value {
        Value::I8(value) => narrow(i32::from(value).cast_unsigned()),
        Value::I16(value) => narrow(i32::from(value).cast_unsigned()),
        Value::I32(value) => narrow(value.cast_unsigned()),
        Value::U8(value) => narrow(u32::from(value)),
        Value::U16(value) => narrow(u32::from(value)),
        Value::U32(value) => narrow(value),
        Value::I64(value) => Literal::Scalar(ScalarClass::I64, value.cast_unsigned()),
        Value::U64(value) => Literal::Scalar(ScalarClass::I64, value),
        _ => return None,
    })
}

fn constant_leaf<'a>(
    set: &CheckedModuleSet,
    ty: &Type,
    value: &'a Value,
) -> Option<Literal<'a>> {
    if let Some(integer) = integer(value) {
        return Some(integer);
    }
    match value {
        // A float is the bits the checker fixed for the literal, in the cell
        // of its width: no numeric cast, so a signed zero keeps its sign.
        Value::F32(bits) => Some(Literal::Scalar(ScalarClass::F32, u64::from(*bits))),
        Value::F64(bits) => Some(Literal::Scalar(ScalarClass::F64, *bits)),
        Value::Void => Some(narrow(0)),
        // A `Char` is the `I32` cell of its Unicode scalar value.
        Value::Char(character) => Some(narrow(u32::from(*character))),
        Value::Atom(name) => Some(Literal::Atom(name)),
        Value::Str(text) => Some(Literal::Text(text)),
        Value::Bytes(bytes) => Some(Literal::Bytes(bytes)),
        Value::Variant { case, .. } if is_bool(set, ty) => {
            Some(narrow(self::case(set, ty, case)?.0))
        }
        _ => None,
    }
}

pub(super) fn is_bool(set: &CheckedModuleSet, ty: &Type) -> bool {
    set.library().arguments_of(Library::Bool, ty).is_some()
}

/// Whether the process compares two values of `ty` kind by kind, as the
/// value walk reads them, and so as their canonical encodings compare: every
/// integer type, `F32` and `F64` (a NaN read as the one canonical NaN, so two
/// NaNs compare equal as their encodings do), `Char`, `Void`, the library's
/// `Bool` and `Str`, a list of one of these, and an interface value type,
/// whose values are equal when their descriptors are one index and their held
/// values are equal.
pub(super) fn observed(set: &CheckedModuleSet, ty: &Type) -> bool {
    match ty {
        Type::List(element) => observed(set, element),
        Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::F32
        | Type::F64
        | Type::Char
        | Type::Void
        | Type::Any
        | Type::Interface(..) => true,
        Type::Declared(id, arguments) if arguments.is_empty() => matches!(
            set.library().library_of(id),
            Some(Library::Bool | Library::Str)
        ),
        _ => false,
    }
}

pub(super) fn definition<'a>(
    set: &'a CheckedModuleSet,
    ty: &Type,
) -> Option<&'a TypeDefinition> {
    let Type::Declared(id, _) = ty else {
        return None;
    };
    set.types().definition(id)
}

pub(super) fn case<'a>(
    set: &'a CheckedModuleSet,
    ty: &Type,
    name: &str,
) -> Option<(u32, &'a Case)> {
    let TypeBody::Variant(cases) = definition(set, ty)?.body() else {
        return None;
    };
    let (index, case) = cases.iter().enumerate().find(|(_, c)| c.name == name)?;
    Some((u32::try_from(index).ok()?, case))
}

/// The `Ordered.compare` member that compares two keys of the dict type
/// `dict` (`docs/spec/02-type-system.md`, "Dict keys, equality, and order"):
/// the one member of a module function its key's implementation gives, as a
/// static contract call selects it. `None` for a key whose comparison is not
/// that call: an atom, a tuple or a record, which conform structurally, a key
/// open in a type parameter, and an implementation whose member takes type
/// arguments or labels.
pub(super) fn key_comparer(program: &CheckedProgram, dict: &Type) -> Option<usize> {
    let set = program.module_set();
    let [key, _] = set.library().arguments_of(Library::Dict, dict)? else {
        return None;
    };
    if key.is_open()
        || matches!(
            key,
            Type::Atom | Type::AtomSingleton(_) | Type::Tuple(_) | Type::Record(_)
        )
    {
        return None;
    }
    let call = vibra_ir::ContractCall {
        interface: set.library().get(Library::Ordered)?.clone(),
        member: "compare".to_owned(),
        receiver: key.clone(),
        arguments: Vec::new(),
        choices: NamedTypes::empty(),
        member_arguments: Vec::new(),
    };
    let id = program.static_contract_target(&call)?;
    let function = set.functions().get(id)?;
    (Scope::of(function).count() == 0 && function.defaults.is_empty()).then_some(id)
}

/// The `Ordered.compare` call that compares two keys of the dict type `dict`,
/// with the key as its receiver: where [`key_comparer`] names no function, a
/// selection at the key's descriptor gives the member.
pub(super) fn key_compare(
    set: &CheckedModuleSet,
    dict: &Type,
) -> Option<vibra_ir::ContractCall> {
    let [key, _] = set.library().arguments_of(Library::Dict, dict)? else {
        return None;
    };
    Some(vibra_ir::ContractCall {
        interface: set.library().get(Library::Ordered)?.clone(),
        member: "compare".to_owned(),
        receiver: key.clone(),
        arguments: Vec::new(),
        choices: NamedTypes::empty(),
        member_arguments: Vec::new(),
    })
}

/// The variant indices of the cases `less`, `equal` and `greater` of the
/// library's `Ordering`, in that order.
pub(super) fn ordering_cases(set: &CheckedModuleSet) -> Option<[u32; 3]> {
    let ordering = set.library().declared(Library::Ordering, Vec::new()).ok()?;
    let index = |name| case(set, &ordering, name).map(|(index, _)| index);
    Some([index("less")?, index("equal")?, index("greater")?])
}

/// The variant indices of the cases `some` and `none` of the library's
/// `Option`, in that order.
pub(super) fn option_cases(set: &CheckedModuleSet) -> Option<[u32; 2]> {
    let option = set
        .library()
        .declared(Library::Option, vec![Type::Void])
        .ok()?;
    let index = |name| case(set, &option, name).map(|(index, _)| index);
    Some([index("some")?, index("none")?])
}

/// A product type as the store holds it: its kind and its components in
/// storage order. A tuple is stored by index, a structural record in the
/// canonical order of its names, and a declared record in the order of its
/// declaration.
pub(super) struct Product {
    pub(super) kind: ObjectKind,
    /// The name of each cell of a record, in storage order.
    names: Option<Vec<String>>,
    /// The instantiated type of each cell, in storage order.
    types: Vec<Type>,
}

pub(super) fn product(set: &CheckedModuleSet, ty: &Type) -> Option<Product> {
    let record = |fields: &[(String, Type)], args: &[Type]| Product {
        kind: ObjectKind::Record,
        names: Some(fields.iter().map(|(name, _)| name.clone()).collect()),
        types: fields.iter().map(|(_, ty)| ty.instantiate(args)).collect(),
    };
    let tuple = |types: &[Type], args: &[Type]| Product {
        kind: ObjectKind::Tuple,
        names: None,
        types: types.iter().map(|ty| ty.instantiate(args)).collect(),
    };
    match ty {
        Type::Tuple(types) => Some(tuple(types, &[])),
        Type::Record(fields) => Some(record(fields.entries(), &[])),
        Type::Declared(_, args) => match definition(set, ty)?.body() {
            TypeBody::Tuple(types) => Some(tuple(types, args)),
            TypeBody::Record(fields) => Some(record(fields, args)),
            TypeBody::Wrapper(_) | TypeBody::Variant(_) => None,
        },
        _ => None,
    }
}

impl Product {
    /// The instantiated type of each cell, in storage order.
    pub(super) fn types(&self) -> &[Type] {
        &self.types
    }

    /// Storage indices in the order of the structural representation.
    pub(super) fn structural_order(&self) -> Vec<usize> {
        let mut indices: Vec<_> = (0..self.types.len()).collect();
        if let Some(names) = &self.names {
            indices.sort_unstable_by_key(|&i| names.get(i));
        }
        indices
    }

    /// The cell of each operand of `construction`, in written order, when the
    /// operands are the cells of the product one for one: every component of
    /// a tuple in order, and every field of a record once by its name.
    pub(super) fn operands<'n>(
        &self,
        construction: &'n Construction,
    ) -> Option<Vec<(usize, &'n Node)>> {
        let operands: Vec<(usize, &Node)> = match (construction, &self.names) {
            (Construction::Tuple(operands), None) => {
                operands.iter().enumerate().collect()
            }
            (Construction::Record(fields), Some(names)) => fields
                .iter()
                .map(|(name, node)| {
                    Some((names.iter().position(|cell| cell == name)?, node))
                })
                .collect::<Option<_>>()?,
            _ => return None,
        };
        let mut filled = vec![false; self.types.len()];
        for (cell, _) in &operands {
            if std::mem::replace(filled.get_mut(*cell)?, true) {
                return None;
            }
        }
        filled.iter().all(|filled| *filled).then_some(operands)
    }

    /// The value and the type of each cell of the constant `value`, in
    /// storage order, when the value is one of the product.
    fn cells<'v>(&self, value: &'v Value) -> Option<Vec<(Type, &'v Value)>> {
        let values: Vec<&Value> = match (value, &self.names) {
            (Value::Tuple(values), None) => values.iter().collect(),
            (Value::Record(fields), Some(names)) if fields.len() == names.len() => {
                names
                    .iter()
                    .map(|name| {
                        let (_, value) = fields.iter().find(|(key, _)| key == name)?;
                        Some(value)
                    })
                    .collect::<Option<_>>()?
            }
            _ => return None,
        };
        (values.len() == self.types.len())
            .then(|| self.types.iter().cloned().zip(values).collect())
    }
}

/// The storage index and instantiated type of `name` on the record `ty`.
/// `None` when `ty` is no record, or when it has no field of that name: a
/// missing field is rejected before any index is taken.
pub(super) fn field(
    set: &CheckedModuleSet,
    ty: &Type,
    name: &str,
) -> Option<(u32, Type)> {
    let product = product(set, ty)?;
    let names = product.names.as_ref()?;
    let index = names.iter().position(|cell| cell == name)?;
    Some((
        u32::try_from(index).ok()?,
        product.types.get(index)?.clone(),
    ))
}

/// Whether a value of `ty` can hold a plan in a cell: the type, a component
/// of it, or the representation of a declared type it names is an `Intent`.
/// An interface value says nothing of what it holds, and a callable holds no
/// plan before it is applied.
pub(super) fn holds_plan(set: &CheckedModuleSet, ty: &Type) -> bool {
    let mut seen = Vec::new();
    let mut pending = vec![ty.clone()];
    while let Some(ty) = pending.pop() {
        match &ty {
            Type::Intent(_) => return true,
            Type::List(element) => pending.push(element.as_ref().clone()),
            Type::Tuple(types) => pending.extend(types.iter().cloned()),
            Type::Record(fields) => {
                pending.extend(fields.entries().iter().map(|(_, ty)| ty.clone()));
            }
            Type::Declared(id, args) => {
                pending.extend(args.iter().cloned());
                if seen.contains(id) {
                    continue;
                }
                seen.push(id.clone());
                match set.types().definition(id).map(TypeDefinition::body) {
                    Some(TypeBody::Tuple(types)) => {
                        pending.extend(types.iter().cloned());
                    }
                    Some(TypeBody::Record(fields)) => {
                        pending.extend(fields.iter().map(|(_, ty)| ty.clone()));
                    }
                    Some(TypeBody::Wrapper(inner)) => pending.push(inner.clone()),
                    Some(TypeBody::Variant(cases)) => pending.extend(
                        cases
                            .iter()
                            .flat_map(|case| &case.fields)
                            .map(|(_, ty)| ty.clone()),
                    ),
                    None => {}
                }
            }
            _ => {}
        }
    }
    false
}

/// Literals and guard consequences are checked constants. Walk each value in
/// layout order, including any nested tuples, records, cases, lists, dicts or
/// wrappers. A product whose type states an invariant with a
/// consequence has no layout here; the checker admits no constant of one.
pub(super) enum Piece<'a> {
    Leaf(Literal<'a>),
    Object(ObjectKind, u32, usize),
}

pub(super) fn constant_pieces<'a>(
    set: &CheckedModuleSet,
    error: &'a Constant,
) -> Option<Vec<Piece<'a>>> {
    /// A value, or the pair of an entry of a dict.
    enum Pending<'a> {
        Value(Type, &'a Value),
        Pair([(Type, &'a Value); 2]),
    }
    let mut pieces = Vec::new();
    let mut pending = vec![Pending::Value(error.value_type().clone(), error.value())];
    while let Some(next) = pending.pop() {
        let (ty, value) = match next {
            Pending::Value(ty, value) => (ty, value),
            Pending::Pair([key, value]) => {
                pieces.push(Piece::Object(ObjectKind::Tuple, 0, 2));
                pending.extend([value, key].map(|(ty, of)| Pending::Value(ty, of)));
                continue;
            }
        };
        if let Some(leaf) = constant_leaf(set, &ty, value) {
            pieces.push(Piece::Leaf(leaf));
            continue;
        }
        match (&ty, value) {
            (Type::Declared(_, args), Value::Variant { case: name, fields }) => {
                let (variant, declared) = case(set, &ty, name)?;
                pieces.push(Piece::Object(ObjectKind::Enum, variant, fields.len()));
                for (name, field) in declared.fields.iter().rev() {
                    let (_, value) = fields.iter().find(|(key, _)| key == name)?;
                    pending.push(Pending::Value(field.instantiate(args), value));
                }
            }
            (Type::Declared(_, args), Value::Wrapper(inner)) => {
                let TypeBody::Wrapper(repr) = definition(set, &ty)?.body() else {
                    return None;
                };
                pieces.push(Piece::Object(ObjectKind::Wrapper, 0, 1));
                pending.push(Pending::Value(repr.instantiate(args), inner));
            }
            (_, Value::Tuple(_) | Value::Record(_)) => {
                if fallible(set, &ty).is_some() {
                    return None;
                }
                let product = product(set, &ty)?;
                let cells = product.cells(value)?;
                pieces.push(Piece::Object(product.kind, 0, cells.len()));
                pending.extend(
                    cells
                        .into_iter()
                        .rev()
                        .map(|(ty, value)| Pending::Value(ty, value)),
                );
            }
            // The checker folds the entries to one of each key, in key order:
            // the list of pairs a dict is stored as.
            (_, Value::Dict(entries)) => {
                let [key, item] = set.library().arguments_of(Library::Dict, &ty)?
                else {
                    return None;
                };
                pieces.push(Piece::Object(ObjectKind::List, 0, entries.len()));
                pending.extend(entries.iter().rev().map(|(k, v)| {
                    Pending::Pair([(key.clone(), k), (item.clone(), v)])
                }));
            }
            (Type::List(element), Value::List(values)) => {
                pieces.push(Piece::Object(ObjectKind::List, 0, values.len()));
                pending.extend(
                    values
                        .iter()
                        .rev()
                        .map(|v| Pending::Value(element.as_ref().clone(), v)),
                );
            }
            _ => return None,
        }
    }
    Some(pieces)
}

pub(super) fn fallible<'a>(
    set: &'a CheckedModuleSet,
    ty: &Type,
) -> Option<(usize, &'a Constant)> {
    let invariant = definition(set, ty)?.invariant()?;
    Some((invariant.predicate, invariant.consequence.as_ref()?))
}

pub(super) fn result_type(
    set: &CheckedModuleSet,
    ty: &Type,
    error: &Constant,
) -> Option<Type> {
    set.library()
        .declared(
            Library::Result,
            vec![ty.clone(), error.value_type().clone()],
        )
        .ok()
}

/// A direct target or a concrete implementation (including an inherited
/// default). A sealed receiver selects its host member.
pub(super) fn callee(
    program: &CheckedProgram,
    target: &CallTarget,
) -> Option<(usize, Type)> {
    let set = program.module_set();
    match target {
        CallTarget::Direct {
            function,
            type_arguments,
        } => {
            let signature = &set.functions().get(*function)?.signature;
            Some((*function, signature.type_info().instantiate(type_arguments)))
        }
        CallTarget::Contract(call) => {
            let index = program.static_contract_target(call)?;
            let member = set
                .interfaces()
                .get(&call.interface)?
                .member(&call.member)?;
            let mut binders = call.arguments.clone();
            binders.extend_from_slice(&call.member_arguments);
            let ty = member.signature.type_info().substitute(&Substitution {
                binders: &binders,
                self_type: Some(&call.receiver),
                associated: Some(&call.choices),
            });
            Some((index, ty))
        }
        CallTarget::Value(_) => None,
    }
}

/// The open forms of the types a function is written with, as the positions
/// of the descriptors its activation takes before its operands: each binder
/// of its signature, in order, and for a default member of an interface the
/// receiver type and then each associated type, in canonical name order
/// (`docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Generic
/// activations").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Scope {
    binders: usize,
    associated: Option<Vec<String>>,
}

impl Scope {
    pub(super) fn of(function: &CheckedFunction) -> Self {
        let signature = &function.signature;
        // Canonical name order: the UTF-8 bytes of the names.
        let associated = signature.associated().map(|names| {
            let mut names = names.to_vec();
            names.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
            names
        });
        Self {
            binders: signature.binders().len(),
            associated,
        }
    }

    /// Whether the activation is a default member's, which takes the
    /// receiver type and the associated types after its binders.
    pub(super) const fn is_default(&self) -> bool {
        self.associated.is_some()
    }

    /// How many descriptors the activation takes.
    pub(super) fn count(&self) -> usize {
        self.binders
            + self
                .associated
                .as_ref()
                .map_or(0, |names| names.len().saturating_add(1))
    }

    /// `ty` with every open form as the binder of its descriptor's position.
    /// `None` for an associated type the signature does not name.
    pub(super) fn positions(&self, ty: &Type) -> Option<Type> {
        let Some(names) = &self.associated else {
            return Some(ty.clone());
        };
        let receiver = Type::Binder(self.binders);
        let choices = NamedTypes::new(names.iter().enumerate().map(|(place, name)| {
            (
                name.clone(),
                Type::Binder(self.binders.saturating_add(1).saturating_add(place)),
            )
        }))
        .ok()?;
        Some(ty.substitute(&Substitution {
            binders: &[],
            self_type: Some(&receiver),
            associated: Some(&choices),
        }))
    }

    /// The types of the descriptors of an activation whose binders are
    /// `binders`, whose receiver type is `receiver` and whose associated
    /// types are `choices`: the last two for a default member alone.
    pub(super) fn arguments(
        &self,
        mut binders: Vec<Type>,
        receiver: &Type,
        choices: &NamedTypes,
    ) -> Option<Vec<Type>> {
        if let Some(names) = &self.associated {
            binders.push(receiver.clone());
            for name in names {
                binders.push(choices.get(name)?.clone());
            }
        }
        (binders.len() == self.count()).then_some(binders)
    }
}

/// The type of each descriptor the callee of `target` takes, in the terms
/// of the caller, in the order of the callee's [`Scope`]: the type
/// arguments of a direct call, and for a contract call the binders of the
/// implementation it selects and then the member's own, or, for a default
/// member, the interface's arguments and the member's own, the receiver, and
/// the choices.
pub(super) fn type_arguments(
    program: &CheckedProgram,
    target: &CallTarget,
) -> Option<Vec<Type>> {
    let set = program.module_set();
    match target {
        CallTarget::Direct {
            function,
            type_arguments,
        } => {
            let scope = Scope::of(set.functions().get(*function)?);
            (type_arguments.len() == scope.count()).then(|| type_arguments.clone())
        }
        CallTarget::Contract(call) => {
            let index = program.static_contract_target(call)?;
            let scope = Scope::of(set.functions().get(index)?);
            let of_interface = || {
                let mut binders = call.arguments.clone();
                binders.extend_from_slice(&call.member_arguments);
                binders
            };
            // A grant is its interface's value itself: the interface binds
            // the member, at the choices the call names.
            if call.receiver.is_interface_value() {
                return scope.arguments(of_interface(), &call.receiver, &call.choices);
            }
            let (implementation, mut binders) = select_implementation(
                set.implementations(),
                &call.receiver,
                &call.interface,
                &call.arguments,
                |_, _, _| None,
            )
            .ok()??;
            if implementation.member(&call.member) == Some(index) {
                binders.extend_from_slice(&call.member_arguments);
                return (binders.len() == scope.count()).then_some(binders);
            }
            let choices = NamedTypes::new(
                implementation
                    .choices()
                    .entries()
                    .iter()
                    .map(|(name, ty)| (name.clone(), ty.instantiate(&binders))),
            )
            .ok()?;
            scope.arguments(of_interface(), &call.receiver, &choices)
        }
        CallTarget::Value(_) => None,
    }
}

/// One more than the highest position of a binder in `ty`, and zero for a
/// type without one.
pub(super) fn arity(ty: &Type) -> usize {
    let mut count = 0_usize;
    ty.visit(&mut |inner| {
        if let Type::Binder(position) = inner {
            count = count.max(position.saturating_add(1));
        }
    });
    count
}

/// The checked default of `label` on the function a direct or static
/// contract call selects. A call of a value has no static declaration here.
pub(super) fn default_of<'a>(
    program: &'a CheckedProgram,
    target: &CallTarget,
    label: &str,
) -> Option<&'a Node> {
    let (index, _) = callee(program, target)?;
    program
        .module_set()
        .functions()
        .get(index)?
        .defaults
        .iter()
        .find_map(|(name, node)| (name == label).then_some(node))
}

/// The operands of a callable: one slot for each parameter, then one for
/// each label in canonical order.
pub(super) struct Inputs<'a> {
    pub(super) parameters: usize,
    labels: &'a NamedTypes,
}

impl Inputs<'_> {
    pub(super) fn count(&self) -> usize {
        self.parameters + self.labels.len()
    }

    pub(super) fn position(&self, label: &str) -> Option<usize> {
        let place = self
            .labels
            .entries()
            .binary_search_by(|(name, _)| name.as_str().cmp(label))
            .ok()?;
        Some(self.parameters + place)
    }
}

pub(super) fn inputs(callable: &Type) -> Option<Inputs<'_>> {
    let (parameters, labels) = match callable {
        Type::Fn(signature) => (&signature.parameters, &signature.labels),
        Type::Proc(signature) => (&signature.parameters, &signature.labels),
        _ => return None,
    };
    Some(Inputs {
        parameters: parameters.len(),
        labels,
    })
}

/// The operation of the host row `row` and the shape of its reply in the
/// result of `member`, the checked type of the member bound to it. `None` for
/// a row the runtime does not cover, or when the checked error type does not
/// have exactly the cases the registry gives the operation.
pub(super) fn host(
    set: &CheckedModuleSet,
    row: HostBinding,
    member: &Type,
) -> Option<(HostOp, ReplyShape)> {
    let HostBinding::Operation(op) = row else {
        return None;
    };
    let Type::Proc(signature) = member else {
        return None;
    };
    if !HOST_ROWS.contains(&op) {
        return None;
    }
    let result = &signature.result;
    let [_, error] = set.library().arguments_of(Library::Result, result)? else {
        return None;
    };
    let TypeBody::Variant(declared) = definition(set, error)?.body() else {
        return None;
    };
    let cases = op
        .row()
        .error
        .cases()
        .into_iter()
        .map(|name| {
            let (index, case) = case(set, error, name)?;
            case.fields.is_empty().then_some((name, index))
        })
        .collect::<Option<Vec<_>>>()?;
    let shape = ReplyShape {
        ok: case(set, result, "ok")?.0,
        err: case(set, result, "err")?.0,
        cases,
    };
    (shape.cases.len() == declared.len()).then_some((op, shape))
}

/// The grant shape of one entry parameter, as 04 Targets defines it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Grant {
    /// An operation interface value: one leaf. For `Option` of one, the
    /// indices of `some` and `none` in the checked `Option`.
    Leaf(Option<(u32, u32)>),
    /// A structural record whose fields are grant shapes: each field's name
    /// and shape, in storage order, which is the canonical order of the
    /// names.
    Record(Vec<(String, Grant)>),
}

impl Grant {
    /// The checked field names that lead from the parameter to each of its
    /// leaves, in storage order, depth first: one empty path for a leaf.
    pub(super) fn paths(&self) -> Vec<Vec<&str>> {
        match self {
            Self::Leaf(_) => vec![Vec::new()],
            Self::Record(fields) => fields
                .iter()
                .flat_map(|(name, shape)| {
                    shape.paths().into_iter().map(move |mut path| {
                        path.insert(0, name.as_str());
                        path
                    })
                })
                .collect(),
        }
    }

    /// The optional indices of each leaf, in the order of [`Self::paths`].
    pub(super) fn leaves(&self) -> Vec<Option<(u32, u32)>> {
        match self {
            Self::Leaf(optional) => vec![*optional],
            Self::Record(fields) => fields
                .iter()
                .flat_map(|(_, shape)| shape.leaves())
                .collect(),
        }
    }
}

/// The grant shape of each parameter of the entry type `callable`. `None`
/// when a parameter has none: the checker gives every binary entry one.
pub(super) fn entry_shapes(
    set: &CheckedModuleSet,
    callable: &Type,
) -> Option<Vec<Grant>> {
    let parameters = match callable {
        Type::Fn(signature) => &signature.parameters,
        Type::Proc(signature) => &signature.parameters,
        _ => return None,
    };
    parameters.iter().map(|ty| grant(set, ty)).collect()
}

/// The grant shape of `ty`. A record nests at most as deep as a type does.
fn grant(set: &CheckedModuleSet, ty: &Type) -> Option<Grant> {
    match ty {
        Type::Interface(..) => Some(Grant::Leaf(None)),
        Type::Record(fields) => fields
            .entries()
            .iter()
            .map(|(name, field)| Some((name.clone(), grant(set, field)?)))
            .collect::<Option<Vec<_>>>()
            .map(Grant::Record),
        _ => {
            let [Type::Interface(..)] =
                set.library().arguments_of(Library::Option, ty)?
            else {
                return None;
            };
            Some(Grant::Leaf(Some((
                case(set, ty, "some")?.0,
                case(set, ty, "none")?.0,
            ))))
        }
    }
}
/// The type a callable of type `callee` gives where it is applied: its
/// result, or the plan the application of a procedure builds.
fn applied(callee: &Type) -> Option<Type> {
    match callee {
        Type::Fn(signature) => Some(signature.result.clone()),
        Type::Proc(signature) => Some(Type::Intent(Box::new(IntentType {
            result: signature.result.clone(),
            effects: signature.effects.clone(),
        }))),
        _ => None,
    }
}

/// The type of a call's callee at the call's substitution.
pub(super) fn callee_type(set: &CheckedModuleSet, target: &CallTarget) -> Option<Type> {
    match target {
        CallTarget::Direct {
            function,
            type_arguments,
        } => {
            let signature = &set.functions().get(*function)?.signature;
            Some(signature.type_info().instantiate(type_arguments))
        }
        CallTarget::Value(callee) => type_of(set, callee),
        CallTarget::Contract(call) => {
            let member = set
                .interfaces()
                .get(&call.interface)?
                .member(&call.member)?;
            let mut binders = call.arguments.clone();
            binders.extend_from_slice(&call.member_arguments);
            Some(member.signature.type_info().substitute(&Substitution {
                binders: &binders,
                self_type: Some(&call.receiver),
                associated: Some(&call.choices),
            }))
        }
    }
}

/// The static type of `node`, open in the type parameters of its
/// activation: the type a widening of the node holds. Every node of a checked
/// program has one, and the operands it depends on are followed with a work
/// list. `None` for a node that is not what the checker produces.
pub(super) fn type_of(set: &CheckedModuleSet, node: &Node) -> Option<Type> {
    /// What is left to work out once the type of an operand is known.
    enum Pending<'n> {
        Else(&'n Node),
        Field(&'n str),
        Lookup,
        Try,
        Applied,
        Awaited,
    }
    let library = set.library();
    let mut pending = Vec::new();
    let mut expr = &node.expr;
    loop {
        let mut ty = loop {
            match expr {
                Expr::Sequence(statements) => expr = &statements.last()?.expr,
                Expr::Let { body, .. } | Expr::LetElse { body, .. } => {
                    expr = &body.expr;
                }
                Expr::If {
                    then_branch,
                    else_branch: Some(else_branch),
                    ..
                } => {
                    pending.push(Pending::Else(else_branch));
                    expr = &then_branch.expr;
                }
                Expr::Field { record, field } => {
                    pending.push(Pending::Field(field));
                    expr = &record.expr;
                }
                Expr::Lookup { collection, .. } => {
                    pending.push(Pending::Lookup);
                    expr = &collection.expr;
                }
                Expr::Try(value) => {
                    pending.push(Pending::Try);
                    expr = &value.expr;
                }
                Expr::Call {
                    target: CallTarget::Value(callee),
                    ..
                }
                | Expr::TailCall {
                    target: CallTarget::Value(callee),
                    ..
                } => {
                    pending.push(Pending::Applied);
                    expr = &callee.expr;
                }
                Expr::Await { plan } => {
                    pending.push(Pending::Awaited);
                    expr = &plan.expr;
                }
                Expr::Literal(constant) => break constant.value_type().clone(),
                Expr::Intrinsic {
                    intrinsic,
                    type_arguments,
                    ..
                } => {
                    break intrinsic
                        .row()
                        .result
                        .instantiate(library, type_arguments)
                        .ok()?;
                }
                Expr::Variable { value_type, .. }
                | Expr::Captured { value_type, .. }
                | Expr::Match { value_type, .. }
                | Expr::WidenToInterface { value_type, .. }
                | Expr::Default(value_type) => break value_type.clone(),
                Expr::Global(id) => break set.globals().get(*id)?.value_type.clone(),
                Expr::Function {
                    function,
                    type_arguments,
                } => {
                    let signature = &set.functions().get(*function)?.signature;
                    break signature.type_info().instantiate(type_arguments);
                }
                Expr::Closure { closure, .. } => break closure.value_type.clone(),
                Expr::If { .. } => break Type::Void,
                Expr::Construct { value_type, .. } => {
                    break match fallible(set, value_type) {
                        Some((_, error)) => result_type(set, value_type, error)?,
                        None => value_type.clone(),
                    };
                }
                Expr::Call { target, .. } | Expr::TailCall { target, .. } => {
                    break applied(&callee_type(set, target)?)?;
                }
                Expr::Return(_) => break Type::Never,
                Expr::WidenAtom(_) => break Type::Atom,
            }
        };
        loop {
            match pending.pop() {
                None => return Some(ty),
                Some(Pending::Else(else_branch)) => {
                    // A branch that leaves the activation gives no value: the
                    // other one gives the type.
                    if ty == Type::Never {
                        expr = &else_branch.expr;
                        break;
                    }
                }
                Some(Pending::Field(field)) => {
                    let product = product(set, &ty)?;
                    let cell =
                        product.names.as_ref()?.iter().position(|n| n == field)?;
                    ty = product.types.get(cell)?.clone();
                }
                Some(Pending::Lookup) => {
                    let item = if let Type::List(element) = &ty {
                        element.as_ref().clone()
                    } else if library.arguments_of(Library::Str, &ty).is_some() {
                        Type::Char
                    } else if library.arguments_of(Library::Bytes, &ty).is_some() {
                        Type::U8
                    } else {
                        let [_, value] = library.arguments_of(Library::Dict, &ty)?
                        else {
                            return None;
                        };
                        value.clone()
                    };
                    ty = library.declared(Library::Option, vec![item]).ok()?;
                }
                Some(Pending::Try) => {
                    ty = library
                        .arguments_of(Library::Option, &ty)
                        .or_else(|| library.arguments_of(Library::Result, &ty))?
                        .first()?
                        .clone();
                }
                Some(Pending::Applied) => ty = applied(&ty)?,
                Some(Pending::Awaited) => {
                    let Type::Intent(intent) = &ty else {
                        return None;
                    };
                    ty = intent.result.clone();
                }
            }
        }
    }
}

/// Follow only the expression that supplies the subject's value. Unsupported
/// operands have their own refusal in the walk.
pub(super) fn subject_type(program: &CheckedProgram, mut node: &Node) -> Option<Type> {
    let set = program.module_set();
    // Unwrap plans and carriers from the inside out. Keep alternatives
    // on the same stack so they retain only their enclosing projections.
    enum Projection<'a> {
        Await,
        Try,
        Field(String),
        Alternative(&'a Node),
    }
    let mut projections = Vec::new();
    'search: loop {
        let mut ty = loop {
            match &node.expr {
                Expr::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    let Some(other) = else_branch else {
                        break Type::Void;
                    };
                    projections.push(Projection::Alternative(other));
                    node = then_branch;
                }
                Expr::Return(_) | Expr::TailCall { .. } => break Type::Never,
                Expr::Sequence(nodes) => node = nodes.last()?,
                Expr::Let { body, .. } | Expr::LetElse { body, .. } => node = body,
                Expr::Await { plan } => {
                    projections.push(Projection::Await);
                    node = plan;
                }
                Expr::Try(value) => {
                    projections.push(Projection::Try);
                    node = value;
                }
                Expr::Field { record, field } => {
                    projections.push(Projection::Field(field.clone()));
                    node = record;
                }
                Expr::Construct { value_type, .. } => {
                    break match fallible(set, value_type) {
                        Some((_, error)) => result_type(set, value_type, error)?,
                        None => value_type.clone(),
                    };
                }
                Expr::Intrinsic {
                    intrinsic,
                    type_arguments,
                    ..
                } => {
                    break intrinsic
                        .row()
                        .result
                        .instantiate(set.library(), type_arguments)
                        .ok()?;
                }
                Expr::Match { value_type, .. }
                | Expr::Variable { value_type, .. }
                | Expr::Captured { value_type, .. } => {
                    break value_type.clone();
                }
                // A call of a value gives what its callee's type says.
                Expr::Call {
                    target: CallTarget::Value(callee),
                    ..
                } => break applied(&type_of(set, callee)?)?,
                // A lookup gives the `Option` of what the collection holds, and
                // the others state their type.
                Expr::Lookup { .. }
                | Expr::Function { .. }
                | Expr::Closure { .. }
                | Expr::WidenToInterface { .. }
                | Expr::Default(_) => break type_of(set, node)?,
                Expr::WidenAtom(_) => break Type::Atom,
                Expr::Global(id) => break set.globals().get(*id)?.value_type.clone(),
                Expr::Literal(value) => break value.value_type().clone(),
                Expr::Call { target, .. } => match callee_type(set, target)? {
                    Type::Fn(ref signature) => break signature.result.clone(),
                    Type::Proc(ref signature) => {
                        break Type::Intent(Box::new(IntentType {
                            result: signature.result.clone(),
                            effects: signature.effects.clone(),
                        }));
                    }
                    _ => return None,
                },
            }
        };
        while let Some(projection) = projections.pop() {
            if ty == Type::Never {
                if let Projection::Alternative(other) = projection {
                    node = other;
                    continue 'search;
                }
                continue;
            }
            ty = match projection {
                Projection::Alternative(_) => continue,
                Projection::Await => {
                    let Type::Intent(ref intent) = ty else {
                        return None;
                    };
                    intent.result.clone()
                }
                Projection::Try => set
                    .library()
                    .arguments_of(Library::Option, &ty)
                    .or_else(|| set.library().arguments_of(Library::Result, &ty))?
                    .first()?
                    .clone(),
                Projection::Field(name) => field(set, &ty, &name)?.1,
            };
        }
        return Some(ty);
    }
}

/// The checker requires the operand and the enclosing result to use the
/// same declaration. The success type can differ without changing the tags.
pub(super) fn carrier(
    set: &CheckedModuleSet,
    callable: &Type,
) -> Option<(u32, u32, bool)> {
    let result = match callable {
        Type::Fn(sig) => &sig.result,
        Type::Proc(sig) => &sig.result,
        _ => return None,
    };
    let (success, failure, has_error) = if set
        .library()
        .arguments_of(Library::Option, result)
        .is_some()
    {
        ("some", "none", false)
    } else {
        set.library().arguments_of(Library::Result, result)?;
        ("ok", "err", true)
    };
    Some((
        case(set, result, success)?.0,
        case(set, result, failure)?.0,
        has_error,
    ))
}

/// A parent is the subject (cell zero) or the result of an earlier read.
/// Tests precede reads so a missing payload is never inspected.
pub(super) enum Part<'a> {
    /// The list a library wrapper packs: the parent is a `Str` or a
    /// `Bytes`, and `row` (`str.toChars` or `bytes.toList`) builds the
    /// `List(Char)` or `List(U8)` it holds.
    Unpack {
        parent: usize,
        row: CompilerIntrinsic,
    },
    Test {
        parent: usize,
        variant: u32,
        scalar: bool,
    },
    /// The parent equals a leaf of a constant: an integer, a `Bool`, a `Str`,
    /// a `Bytes` or an atom, compared at its own type.
    Equal {
        parent: usize,
        literal: Literal<'a>,
    },
    /// The parent, a list, has exactly `length` elements. It precedes every
    /// read of an element.
    Length {
        parent: usize,
        length: u64,
    },
    Read {
        parent: usize,
        index: u32,
    },
    Bind {
        parent: usize,
        slot: usize,
    },
}

/// The leaf of a constant pattern: the value of an integer type, a `Char`
/// (compared as the `I32` cell of its scalar), a `Bool`, a `Str`, `Bytes` or an atom.
/// Any other leaf (`void`) has no comparison here and is refused; the
/// checker admits no float pattern.
fn pattern_leaf<'a>(
    set: &CheckedModuleSet,
    ty: &Type,
    value: &'a Value,
) -> Option<Literal<'a>> {
    if matches!(value, Value::Void) {
        return None;
    }
    constant_leaf(set, ty, value)
}

/// The parts of the constant `value` of type `ty` as a pattern over the cell
/// `parent`: the pattern of its value (02, "Constant expressions and constant
/// patterns"). A leaf is one equality; a case tests its variant, then reads
/// and expands each field; a product, a user wrapper and a list read and
/// expand each component, a list after testing its length. `reads` counts
/// the cells read so far.
fn constant_parts<'a>(
    set: &CheckedModuleSet,
    ty: Type,
    value: &'a Value,
    parent: usize,
    reads: &mut usize,
) -> Option<Vec<Part<'a>>> {
    let mut parts = Vec::new();
    let mut pending = vec![(ty, value, parent)];
    while let Some((ty, value, parent)) = pending.pop() {
        if let Some(literal) = pattern_leaf(set, &ty, value) {
            parts.push(Part::Equal { parent, literal });
            continue;
        }
        let mut read = |index: usize, parts: &mut Vec<Part<'a>>| -> Option<usize> {
            parts.push(Part::Read {
                parent,
                index: u32::try_from(index).ok()?,
            });
            *reads += 1;
            Some(*reads)
        };
        match (&ty, value) {
            (Type::Declared(_, args), Value::Variant { case: name, fields }) => {
                let (variant, declared) = case(set, &ty, name)?;
                parts.push(Part::Test {
                    parent,
                    variant,
                    scalar: false,
                });
                let mut children = Vec::new();
                for (index, (name, field)) in declared.fields.iter().enumerate() {
                    let (_, value) = fields.iter().find(|(key, _)| key == name)?;
                    let cell = read(index, &mut parts)?;
                    children.push((field.instantiate(args), value, cell));
                }
                pending.extend(children.into_iter().rev());
            }
            (Type::Declared(_, args), Value::Wrapper(inner)) => {
                // A library wrapper (`Str`, `Bytes`) is packed, not a cell.
                if let Type::Declared(id, _) = &ty
                    && set.library().library_of(id).is_some()
                {
                    return None;
                }
                let TypeBody::Wrapper(repr) = definition(set, &ty)?.body() else {
                    return None;
                };
                let cell = read(0, &mut parts)?;
                pending.push((repr.instantiate(args), inner, cell));
            }
            (_, Value::Tuple(_) | Value::Record(_)) => {
                let product = product(set, &ty)?;
                let cells = product.cells(value)?;
                let mut children = Vec::new();
                for (index, (cell_ty, value)) in cells.into_iter().enumerate() {
                    let cell = read(index, &mut parts)?;
                    children.push((cell_ty, value, cell));
                }
                pending.extend(children.into_iter().rev());
            }
            (Type::List(element), Value::List(values)) => {
                parts.push(Part::Length {
                    parent,
                    length: u64::try_from(values.len()).ok()?,
                });
                let mut children = Vec::new();
                for (index, value) in values.iter().enumerate() {
                    let cell = read(index, &mut parts)?;
                    children.push((element.as_ref().clone(), value, cell));
                }
                pending.extend(children.into_iter().rev());
            }
            _ => return None,
        }
    }
    Some(parts)
}

pub(super) fn pattern_parts<'p>(
    program: &'p CheckedProgram,
    subject: &Node,
    pattern: &'p Pattern,
    refutable: bool,
) -> Option<Vec<Part<'p>>> {
    let set = program.module_set();
    let mut parts = Vec::new();
    let mut reads = 0;
    let mut pending = vec![(pattern, subject_type(program, subject)?, 0)];
    while let Some((pat, ty, parent)) = pending.pop() {
        let args = match &ty {
            Type::Declared(_, args) => args.as_slice(),
            _ => &[],
        };
        match pat {
            Pattern::Discard => {}
            Pattern::Bind(slot) => parts.push(Part::Bind {
                parent,
                slot: *slot,
            }),
            Pattern::Wrapper(inner) => {
                let TypeBody::Wrapper(inner_ty) = definition(set, &ty)?.body() else {
                    return None;
                };
                if set.library().arguments_of(Library::Str, &ty).is_some() {
                    parts.push(Part::Unpack {
                        parent,
                        row: CompilerIntrinsic::StrToChars,
                    });
                } else if set.library().arguments_of(Library::Bytes, &ty).is_some() {
                    parts.push(Part::Unpack {
                        parent,
                        row: CompilerIntrinsic::BytesToList,
                    });
                } else {
                    parts.push(Part::Read { parent, index: 0 });
                }
                reads += 1;
                pending.push((inner, inner_ty.instantiate(args), reads));
            }
            Pattern::Case { case: name, fields } => {
                let (variant, declared) = case(set, &ty, name)?;
                if refutable {
                    parts.push(Part::Test {
                        parent,
                        variant,
                        scalar: is_bool(set, &ty),
                    });
                }
                for (name, sub) in fields {
                    let (index, (_, field_ty)) = declared
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, (field, _))| field == name)?;
                    parts.push(Part::Read {
                        parent,
                        index: u32::try_from(index).ok()?,
                    });
                    reads += 1;
                    pending.push((sub, field_ty.instantiate(args), reads));
                }
            }
            Pattern::Tuple(components) => {
                let product = product(set, &ty)?;
                if product.names.is_some() || components.len() != product.types.len() {
                    return None;
                }
                for (index, (sub, cell_ty)) in
                    components.iter().zip(&product.types).enumerate()
                {
                    parts.push(Part::Read {
                        parent,
                        index: u32::try_from(index).ok()?,
                    });
                    reads += 1;
                    pending.push((sub, cell_ty.clone(), reads));
                }
            }
            Pattern::Record(fields) => {
                let product = product(set, &ty)?;
                let names = product.names.as_ref()?;
                for (name, sub) in fields {
                    let index = names.iter().position(|cell| cell == name)?;
                    parts.push(Part::Read {
                        parent,
                        index: u32::try_from(index).ok()?,
                    });
                    reads += 1;
                    pending.push((sub, product.types.get(index)?.clone(), reads));
                }
            }
            Pattern::Literal(constant) => {
                // Expanded and checked in every context. Where the pattern
                // cannot fail (the checker proved it covers, as an atom
                // covers its singleton type) it tests and reads nothing.
                let mut counted = reads;
                let expanded = constant_parts(
                    set,
                    constant.value_type().clone(),
                    constant.value(),
                    parent,
                    &mut counted,
                )?;
                if refutable {
                    reads = counted;
                    parts.extend(expanded);
                }
            }
            Pattern::List(elements) => {
                let Type::List(element) = &ty else {
                    return None;
                };
                if refutable {
                    parts.push(Part::Length {
                        parent,
                        length: u64::try_from(elements.len()).ok()?,
                    });
                }
                // Elements are read in order, and expanded in order.
                let mut children = Vec::new();
                for (index, sub) in elements.iter().enumerate() {
                    parts.push(Part::Read {
                        parent,
                        index: u32::try_from(index).ok()?,
                    });
                    reads += 1;
                    children.push((sub, element.as_ref().clone(), reads));
                }
                pending.extend(children.into_iter().rev());
            }
        }
    }
    Some(parts)
}

pub(super) fn supported_pattern(
    program: &CheckedProgram,
    subject: &Node,
    pattern: &Pattern,
) -> bool {
    // If the subject itself cannot lower, let the walk name its first refusal.
    subject_type(program, subject).is_none()
        || pattern_parts(program, subject, pattern, false).is_some()
}
