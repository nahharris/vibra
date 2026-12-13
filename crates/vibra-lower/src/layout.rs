//! Decisions shared by admission and emission. All names and indices come
//! from the checked module set, including those of the standard library.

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
    match constant.value() {
        Value::U8(value) => Some(Literal::Scalar(u32::from(*value))),
        Value::Void => Some(Literal::Scalar(0)),
        Value::Str(text) => Some(Literal::Text(text)),
        Value::Variant { case, .. } if is_bool(set, constant.value_type()) => Some(
            Literal::Scalar(self::case(set, constant.value_type(), case)?.0),
        ),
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
            Expr::Construct { value_type, .. }
                if definition(set, value_type)
                    .and_then(TypeDefinition::invariant)
                    .is_some() =>
            {
                return None;
            }
            Expr::Match { value_type, .. }
            | Expr::Variable { value_type, .. }
            | Expr::Construct { value_type, .. } => return Some(value_type.clone()),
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
