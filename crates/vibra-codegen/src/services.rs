//! What a function translation shares with its neighbours: the object module,
//! the imported routines, and the operand lists and the reply shapes in
//! read-only data.

use std::collections::BTreeMap;

use cranelift_codegen::ir::{AbiParam, Signature, Type, types};
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use vibra_nexus_bridge::{ROUTINES, Routine};

use crate::error::EmitError;

pub(crate) fn backend(error: impl std::fmt::Display) -> EmitError {
    EmitError::Backend(error.to_string())
}

/// The C type of one prototype entry, as a Cranelift type.
fn c_type(text: &str, pointer: Type) -> Option<Type> {
    if text.contains('*') {
        return Some(pointer);
    }
    match text.split_whitespace().next()? {
        "uint32_t" => Some(types::I32),
        "uint64_t" => Some(types::I64),
        _ => None,
    }
}

/// The Cranelift signature of a routine, read from its C prototype in the
/// bridge's `ROUTINES` table, which is therefore the only description of the
/// boundary.
fn signature(
    module: &ObjectModule,
    routine: &Routine,
) -> Result<(Signature, usize), EmitError> {
    let pointer = module.isa().pointer_type();
    let contract =
        |what: &str| EmitError::Contract(format!("`{}`: {what}", routine.signature));
    let (head, rest) = routine
        .signature
        .split_once('(')
        .ok_or_else(|| contract("no parameter list"))?;
    let parameters = rest
        .strip_suffix(')')
        .ok_or_else(|| contract("no closing parenthesis"))?;
    let returned = head
        .split_whitespace()
        .next()
        .and_then(|text| c_type(text, pointer))
        .ok_or_else(|| contract("an unknown return type"))?;
    let mut signature = module.make_signature();
    let mut arity = 0;
    for parameter in parameters.split(',') {
        let ty = c_type(parameter, pointer)
            .ok_or_else(|| contract("an unknown parameter type"))?;
        signature.params.push(AbiParam::new(ty));
        arity += 1;
    }
    signature.returns.push(AbiParam::new(returned));
    Ok((signature, arity))
}

/// The routines of `ROUTINES`, imported on first use so that the object's
/// undefined symbols are exactly the routines the program needs, in the order
/// the translation first needs them.
#[derive(Debug, Default)]
pub(crate) struct Imports {
    declared: BTreeMap<&'static str, (FuncId, usize)>,
}

impl Imports {
    /// The id and the parameter count of routine `name`, declaring it first
    /// if this is its first use.
    pub(crate) fn get(
        &mut self,
        module: &mut ObjectModule,
        name: &'static str,
    ) -> Result<(FuncId, usize), EmitError> {
        if let Some(known) = self.declared.get(name) {
            return Ok(*known);
        }
        let routine = ROUTINES
            .iter()
            .find(|routine| routine.name == name)
            .ok_or_else(|| {
                EmitError::Contract(format!("the bridge exports no routine `{name}`"))
            })?;
        let (signature, arity) = signature(module, routine)?;
        let id = module
            .declare_function(name, Linkage::Import, &signature)
            .map_err(backend)?;
        self.declared.insert(name, (id, arity));
        Ok((id, arity))
    }
}

/// The lists of one family a program's functions address: `u32` words in
/// read-only data, one object for each distinct list, named by the family and
/// the order of first use. A list is never a pointer into the stack, so the
/// bytes of the object do not depend on where the step function runs.
#[derive(Debug)]
pub(crate) struct Lists {
    family: &'static str,
    declared: BTreeMap<Vec<u32>, DataId>,
}

impl Lists {
    /// The empty family whose objects are named `<family>_<n>`.
    pub(crate) const fn new(family: &'static str) -> Self {
        Self {
            family,
            declared: BTreeMap::new(),
        }
    }

    /// The data object holding `values`, defining it first if it is new.
    pub(crate) fn get(
        &mut self,
        module: &mut ObjectModule,
        values: &[u32],
    ) -> Result<DataId, EmitError> {
        if let Some(known) = self.declared.get(values) {
            return Ok(*known);
        }
        let name = format!("{}_{}", self.family, self.declared.len());
        let id = module
            .declare_data(&name, Linkage::Local, false, false)
            .map_err(backend)?;
        let mut description = DataDescription::new();
        let bytes = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<u8>>();
        description.define(bytes.into_boxed_slice());
        description.set_align(4);
        module.define_data(id, &description).map_err(backend)?;
        self.declared.insert(values.to_vec(), id);
        Ok(id)
    }
}

/// The state shared by the translation of every function.
pub(crate) struct Services<'m> {
    pub(crate) module: &'m mut ObjectModule,
    pub(crate) recording: Option<Vec<Binding>>,
    pub(crate) imports: Imports,
    /// The operand lists and the targets of a switch: `vibra_list_<n>`.
    pub(crate) lists: Lists,
    /// The reply shapes of the host transfers: `vibra_shape_<n>`.
    pub(crate) shapes: Lists,
}

/// All module-dependent lookups performed by one translation, in issue
/// order. A different earlier function may shift either symbol namespace.
pub(crate) enum Binding {
    Routine(&'static str, FuncId),
    List(Box<[u32]>, DataId),
    Shape(Box<[u32]>, DataId),
}

impl Services<'_> {
    pub(crate) fn routine(
        &mut self,
        name: &'static str,
    ) -> Result<(FuncId, usize), EmitError> {
        let result = self.imports.get(self.module, name)?;
        if let Some(bindings) = &mut self.recording {
            bindings.push(Binding::Routine(name, result.0));
        }
        Ok(result)
    }

    pub(crate) fn list(&mut self, values: &[u32]) -> Result<DataId, EmitError> {
        let id = self.lists.get(self.module, values)?;
        if let Some(bindings) = &mut self.recording {
            bindings.push(Binding::List(values.into(), id));
        }
        Ok(id)
    }

    pub(crate) fn shape(&mut self, values: &[u32]) -> Result<DataId, EmitError> {
        let id = self.shapes.get(self.module, values)?;
        if let Some(bindings) = &mut self.recording {
            bindings.push(Binding::Shape(values.into(), id));
        }
        Ok(id)
    }

    // On a mismatch the prefix already declared is exactly what the
    // translator will request again. The three tables intern those requests.
    pub(crate) fn replay(&mut self, bindings: &[Binding]) -> Result<bool, EmitError> {
        for binding in bindings {
            let same = match binding {
                Binding::Routine(name, id) => {
                    self.imports.get(self.module, name)?.0 == *id
                }
                Binding::List(words, id) => self.lists.get(self.module, words)? == *id,
                Binding::Shape(words, id) => {
                    self.shapes.get(self.module, words)? == *id
                }
            };
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
