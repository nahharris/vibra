//! Decisions shared by admission and emission. All names and indices come
//! from the checked module set, including those of the standard library.

use vibra_exec::ObjectKind;
use vibra_ir::{
    CallTarget, Case, CheckedModuleSet, Constant, Expr, Library, Node, Pattern,
    Substitution, Type, TypeBody, TypeDefinition, Value,
};

pub(super) enum Literal<'a> {
    Scalar(u32),
    Text(&'a str),
}

pub(super) fn literal<'a>(
    set: &CheckedModuleSet,
    constant: &'a Constant,
) -> Option<Literal<'a>> {
    scalar_or_text(set, constant.value_type(), constant.value())
}

fn scalar_or_text<'a>(
    set: &CheckedModuleSet,
    ty: &Type,
    value: &'a Value,
) -> Option<Literal<'a>> {
    match value {
        Value::U8(value) => Some(Literal::Scalar(u32::from(*value))),
        Value::Void => Some(Literal::Scalar(0)),
        Value::Str(text) => Some(Literal::Text(text)),
        Value::Variant { case, .. } if is_bool(set, ty) => {
            Some(Literal::Scalar(self::case(set, ty, case)?.0))
        }
        _ => None,
    }
}

pub(super) fn is_bool(set: &CheckedModuleSet, ty: &Type) -> bool {
    set.library().arguments_of(Library::Bool, ty).is_some()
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

/// A consequence is already a checked constant. Walk its value in layout
/// order, including any nested cases, lists or wrappers of the slice.
pub(super) enum Piece<'a> {
    Leaf(Literal<'a>),
    Object(ObjectKind, u32, usize),
}

pub(super) fn consequence<'a>(
    set: &CheckedModuleSet,
    error: &'a Constant,
) -> Option<Vec<Piece<'a>>> {
    let mut pieces = Vec::new();
    let mut pending = vec![(error.value_type().clone(), error.value())];
    while let Some((ty, value)) = pending.pop() {
        if let Some(leaf) = scalar_or_text(set, &ty, value) {
            pieces.push(Piece::Leaf(leaf));
            continue;
        }
        match (&ty, value) {
            (Type::Declared(_, args), Value::Variant { case: name, fields }) => {
                let (variant, declared) = case(set, &ty, name)?;
                pieces.push(Piece::Object(ObjectKind::Enum, variant, fields.len()));
                for (name, field) in declared.fields.iter().rev() {
                    let (_, value) = fields.iter().find(|(key, _)| key == name)?;
                    pending.push((field.instantiate(args), value));
                }
            }
            (Type::Declared(_, args), Value::Wrapper(inner)) => {
                let TypeBody::Wrapper(repr) = definition(set, &ty)?.body() else {
                    return None;
                };
                pieces.push(Piece::Object(ObjectKind::Wrapper, 0, 1));
                pending.push((repr.instantiate(args), inner));
            }
            (Type::List(element), Value::List(values)) => {
                pieces.push(Piece::Object(ObjectKind::List, 0, values.len()));
                pending
                    .extend(values.iter().rev().map(|v| (element.as_ref().clone(), v)));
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
/// default). An interface value or an open receiver needs runtime dispatch.
pub(super) fn callee(
    set: &CheckedModuleSet,
    target: &CallTarget,
) -> Option<(usize, Type)> {
    match target {
        CallTarget::Direct {
            function,
            type_arguments,
        } => {
            let signature = &set.functions().get(*function)?.signature;
            Some((*function, signature.type_info().instantiate(type_arguments)))
        }
        CallTarget::Contract(call) => {
            let index = set.static_contract_target(call)?;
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

/// Follow only the expression that supplies the subject's value. Unsupported
/// operands have their own refusal in the walk.
fn subject_type(set: &CheckedModuleSet, mut node: &Node) -> Option<Type> {
    loop {
        match &node.expr {
            Expr::Sequence(nodes) => node = nodes.last()?,
            Expr::Let { body, .. } | Expr::LetElse { body, .. } => node = body,
            Expr::Construct { value_type, .. } => {
                return match fallible(set, value_type) {
                    Some((_, error)) => result_type(set, value_type, error),
                    None => Some(value_type.clone()),
                };
            }
            Expr::Intrinsic {
                intrinsic,
                type_arguments,
                ..
            } => {
                return intrinsic
                    .row()
                    .result
                    .instantiate(set.library(), type_arguments)
                    .ok();
            }
            Expr::Match { value_type, .. } | Expr::Variable { value_type, .. } => {
                return Some(value_type.clone());
            }
            Expr::Global(id) => {
                return Some(set.globals().get(*id)?.value_type.clone());
            }
            Expr::Literal(value) => return Some(value.value_type().clone()),
            Expr::Call { target, .. } => {
                let (_, Type::Fn(ref signature)) = callee(set, target)? else {
                    return None;
                };
                return Some(signature.result.clone());
            }
            _ => return None,
        }
    }
}

/// A parent is the subject (cell zero) or the result of an earlier read.
/// Tests precede reads so a missing payload is never inspected.
pub(super) enum Part {
    Test {
        parent: usize,
        variant: u32,
        scalar: bool,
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

pub(super) fn pattern_parts(
    set: &CheckedModuleSet,
    subject: &Node,
    pattern: &Pattern,
    refutable: bool,
) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut reads = 0;
    let mut pending = vec![(pattern, subject_type(set, subject)?, 0)];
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
                if set.library().arguments_of(Library::Str, &ty).is_some()
                    || set.library().arguments_of(Library::Bytes, &ty).is_some()
                {
                    return None;
                }
                let TypeBody::Wrapper(inner_ty) = definition(set, &ty)?.body() else {
                    return None;
                };
                parts.push(Part::Read { parent, index: 0 });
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
            Pattern::Tuple(_)
            | Pattern::Record(_)
            | Pattern::Literal(_)
            | Pattern::List(_) => return None,
        }
    }
    Some(parts)
}

pub(super) fn supported_pattern(
    set: &CheckedModuleSet,
    subject: &Node,
    pattern: &Pattern,
) -> bool {
    // If the subject itself cannot lower, let the walk name its first refusal.
    subject_type(set, subject).is_none()
        || pattern_parts(set, subject, pattern, false).is_some()
}
