//! Emission: the whole object, or an [`EmitError`].

use std::collections::BTreeMap;

use cranelift_codegen::CodegenError;
use cranelift_codegen::ir::{AbiParam, types};
use cranelift_frontend::FunctionBuilderContext;
use cranelift_module::{FuncId, Linkage, Module, ModuleError};
use cranelift_object::{ObjectBuilder, ObjectModule};
use vibra_exec::{Inst, InstKind, Program, Verified};

use crate::cache::{self, Reuse, Slot};
use crate::descriptor::{Inputs, define_program};
use crate::error::EmitError;
use crate::function::{Callees, row_number, translate};
use crate::services::{Imports, Lists, Services, backend};
use crate::target::Target;

fn function_error(error: ModuleError) -> EmitError {
    match error {
        ModuleError::Compilation(CodegenError::CodeTooLarge) => {
            EmitError::TooLarge("the generated function's code size")
        }
        ModuleError::Compilation(CodegenError::ImplLimitExceeded) => {
            EmitError::TooLarge("the native function representation")
        }
        other => backend(other),
    }
}

/// The object file a program was emitted to: PE/COFF for Windows, ELF for
/// Linux, and Mach-O for macOS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Object {
    target: Target,
    bytes: Vec<u8>,
}

impl Object {
    /// The target the object was emitted for.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    /// The bytes of the file.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of the file, by value.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// The Cranelift IR of each function as text, and the routine each imported
/// declaration is. For tests of the shape of the generated code only.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// `Function::display()` of each step function, by position.
    pub functions: Vec<String>,
    /// The routine each external declaration (`u0:<id>`) calls.
    pub routines: BTreeMap<u32, &'static str>,
    /// The operand list or the reply shape each global value (`gv<n>`) of each
    /// step function addresses, by position of the function.
    pub lists: Vec<BTreeMap<u32, Vec<u32>>>,
    /// The bytes of the native frame of each step function, without the saved
    /// frame pointer and the return address.
    pub frames: Vec<u32>,
}

/// Emits `program` for `target`.
///
/// The output is a function of `(program, target, inputs)` alone. The object
/// defines one global symbol, `vibra_program`, and one local function
/// `vibra_fn_<n>` for each function of the program; it imports only routines
/// of the bridge's `ROUTINES` table, and no generated function calls another.
///
/// # Errors
///
/// [`EmitError`] for a program that holds a kind outside [`GENERATED`] or an
/// intrinsic instruction whose row the bridge does not run, a list of required
/// host symbols that lacks an operation of the program, a target the generator
/// does not know, or a size the descriptor cannot state. No object is produced
/// in that case.
pub fn emit(
    program: Verified<'_>,
    target: &Target,
    inputs: &Inputs,
) -> Result<Object, EmitError> {
    cache::with_slots(program.program().functions.len(), |slots| {
        build(program, target, inputs, false, slots).map(|(object, _)| object)
    })
}

/// As [`emit`], and the Cranelift IR of every function as well.
///
/// # Errors
///
/// As [`emit`].
#[doc(hidden)]
pub fn emit_with_listing(
    program: Verified<'_>,
    target: &Target,
    inputs: &Inputs,
) -> Result<(Object, Listing), EmitError> {
    build(program, target, inputs, true, &mut []).and_then(|(object, listing)| {
        listing
            .map(|listing| (object, listing))
            .ok_or_else(|| EmitError::Contract("no listing was kept".to_owned()))
    })
}

/// The kinds the generator emits. [`emit`] refuses a program that holds any
/// other kind, by the kind's name, before it generates anything.
///
/// `EntryParams` is the kind of a program whose entry has parameters. It is
/// no instruction, and no code is emitted for it: a parameter is a row of the
/// descriptor and one of the first slots of the frame the entry's function
/// declares, which the run of the entry fills before the first step. `Types`
/// is the kind of a program with a type table, which is no instruction
/// either: the table is two tables of the descriptor. So is
/// `Implementations`, the kind of a program with an implementation table.
pub const GENERATED: &[InstKind] = &[
    InstKind::Scalar,
    InstKind::Constant,
    InstKind::Reduce,
    InstKind::Copy,
    InstKind::Move,
    InstKind::Drop,
    InstKind::Op,
    InstKind::Intrinsic,
    InstKind::Build,
    InstKind::Cell,
    InstKind::Variant,
    InstKind::Function,
    InstKind::Plan,
    InstKind::Type,
    InstKind::Instantiate,
    InstKind::Select,
    InstKind::Sealed,
    InstKind::Jump,
    InstKind::Branch,
    InstKind::Switch,
    InstKind::Call,
    InstKind::TailCall,
    InstKind::TestWorld,
    InstKind::Host,
    InstKind::Global,
    InstKind::Return,
    InstKind::Trap,
    InstKind::EntryParams,
    InstKind::Await,
    InstKind::Types,
    InstKind::Implementations,
];

/// Refuses, before anything is generated, a program that holds a kind
/// outside [`GENERATED`], or an intrinsic instruction, reachable or not, whose
/// row is outside the bridge's `INTRINSICS`: an object is never a part of a
/// program.
fn refuse_unsupported(program: &Program) -> Result<(), EmitError> {
    if let Some(kind) = program
        .kinds()
        .into_iter()
        .find(|kind| !GENERATED.contains(kind))
    {
        return Err(EmitError::Unsupported(kind.name()));
    }
    let unsupported = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .find_map(|inst| match inst {
            Inst::Intrinsic { intrinsic, .. } if row_number(*intrinsic).is_none() => {
                Some(*intrinsic)
            }
            _ => None,
        });
    match unsupported {
        Some(row) => Err(EmitError::UnsupportedIntrinsic(row.symbol())),
        None => Ok(()),
    }
}

/// Refuses a list of required host symbols that lacks an operation a function
/// of the program asks for, reachable or not: the runtime performs no operation
/// the list lacks. The list may hold more, because the operations startup
/// performs are in no function.
fn refuse_unlisted(program: &Program, inputs: &Inputs) -> Result<(), EmitError> {
    program
        .host_symbols()
        .into_iter()
        .find(|symbol| !inputs.symbols.contains(symbol))
        .map_or(Ok(()), |symbol| Err(EmitError::UnlistedOperation(symbol)))
}

// Translation assigns imports and data symbols in source order. Only
// machine-code generation is independent. Bound live contexts even for
// very large programs, then commit bytes and failures in source order.
const BATCH: usize = 64;
const WORKERS: usize = 4;

struct Pending<'a> {
    reuse: Reuse<'a>,
    id: FuncId,
    context: cranelift_codegen::Context,
    result: Option<Result<(), EmitError>>,
}

fn flush(
    module: &mut ObjectModule,
    pending: &mut Vec<Pending<'_>>,
    parallel: bool,
) -> Result<(), EmitError> {
    if pending.is_empty() {
        return Ok(());
    }
    let isa = module.isa();
    let compile = |job: &mut Pending<'_>| {
        job.result = Some(
            job.context
                .compile(isa, &mut Default::default())
                .map(|_| ())
                .map_err(|error| function_error(ModuleError::Compilation(error.inner))),
        );
    };
    if parallel {
        let width = pending.len().div_ceil(WORKERS);
        std::thread::scope(|scope| {
            for chunk in pending.chunks_mut(width) {
                if chunk.iter().all(|job| matches!(job.reuse, Reuse::Hit(_))) {
                    continue;
                }
                // Failed spawns leave fresh contexts for the module path below.
                let _worker = std::thread::Builder::new()
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(scope, move || {
                        for job in chunk {
                            if !matches!(job.reuse, Reuse::Hit(_)) {
                                compile(job);
                            }
                        }
                    });
            }
        });
    } else {
        for job in pending.iter_mut() {
            if matches!(job.reuse, Reuse::Save(..)) {
                compile(job);
            }
        }
    }
    for Pending {
        reuse,
        id,
        mut context,
        result,
    } in pending.drain(..)
    {
        if let Reuse::Hit(entry) = reuse {
            module
                .define_function_bytes(id, entry.alignment, &entry.bytes, &entry.relocs)
                .map_err(function_error)?;
            continue;
        }
        let Some(result) = result else {
            module
                .define_function(id, &mut context)
                .map_err(function_error)?;
            continue;
        };
        result?;
        let code = context.compiled_code().ok_or_else(|| {
            EmitError::Contract("missing compiled function".to_owned())
        })?;
        let buffer = &code.buffer;
        let relocs = buffer
            .relocs()
            .iter()
            .map(|reloc| {
                cranelift_module::ModuleReloc::from_mach_reloc(reloc, &context.func, id)
            })
            .collect::<Vec<_>>();
        module
            .define_function_bytes(
                id,
                u64::from(buffer.alignment),
                buffer.data(),
                &relocs,
            )
            .map_err(function_error)?;
        if let Reuse::Save(slot, key) = reuse {
            slot.save(*key, u64::from(buffer.alignment), buffer.data(), relocs);
        }
    }
    Ok(())
}

fn build(
    verified: Verified<'_>,
    target: &Target,
    inputs: &Inputs,
    keep_listing: bool,
    slots: &mut [Slot],
) -> Result<(Object, Option<Listing>), EmitError> {
    let program = verified.program();
    refuse_unsupported(program)?;
    refuse_unlisted(program, inputs)?;

    let isa = target.isa()?;
    let builder =
        ObjectBuilder::new(isa, "vibra", cranelift_module::default_libcall_names())
            .map_err(backend)?;
    let mut module = ObjectModule::new(builder);

    let pointer = module.isa().pointer_type();
    let mut step = module.make_signature();
    step.params.push(AbiParam::new(pointer));
    step.params.push(AbiParam::new(types::I32));
    step.returns.push(AbiParam::new(types::I32));

    let mut steps: Vec<FuncId> = Vec::with_capacity(program.functions.len());
    for position in 0..program.functions.len() {
        let id = module
            .declare_function(&format!("vibra_fn_{position}"), Linkage::Local, &step)
            .map_err(backend)?;
        steps.push(id);
    }

    let mut services = Services {
        module: &mut module,
        imports: Imports::default(),
        recording: None,
        lists: Lists::new("vibra_list"),
        shapes: Lists::new("vibra_shape"),
    };
    let mut builder_context = FunctionBuilderContext::new();
    let mut callees = Callees::new();
    let mut texts = Vec::new();
    let mut lists = Vec::new();
    let mut frames = Vec::new();
    let parallel = !keep_listing && steps.len() >= 32;
    let mut pending = Vec::new();
    let mut slots = slots.iter_mut();
    for (function, id) in program.functions.iter().zip(&steps) {
        let mut context = services.module.make_context();
        context.func.signature = step.clone();
        let slot = slots.next();
        if let Some(cached) = slot.as_deref()
            && cached.replay(*target, *id, function, &mut services)?
        {
            pending.push(Pending {
                reuse: slot.map_or(Reuse::Skip, |s| s.replayed()),
                id: *id,
                context,
                result: None,
            });
            if !parallel || pending.len() == BATCH {
                flush(services.module, &mut pending, parallel)?;
            }
            continue;
        }
        services.recording =
            (slot.is_some() && cache::recordable(function)).then(Vec::new);
        let operands = match translate(
            &mut services,
            function,
            &mut context.func,
            &mut builder_context,
            &mut callees,
        ) {
            Ok(operands) => operands,
            Err(error) => {
                flush(services.module, &mut pending, parallel)?;
                return Err(error);
            }
        };
        let reuse = slot.map_or(Reuse::Skip, |slot| {
            slot.remember(function, services.recording.take());
            slot.lookup(*target, *id, &context.func)
        });
        if parallel || !matches!(reuse, Reuse::Skip) {
            pending.push(Pending {
                reuse,
                id: *id,
                context,
                result: None,
            });
            if !parallel || pending.len() == BATCH {
                flush(services.module, &mut pending, parallel)?;
            }
            continue;
        }
        if keep_listing {
            texts.push(context.func.display().to_string());
            lists.push(operands);
        }
        services
            .module
            .define_function(*id, &mut context)
            .map_err(function_error)?;
        if keep_listing {
            let layout = context
                .compiled_code()
                .and_then(|code| code.buffer.frame_layout())
                .ok_or_else(|| EmitError::Contract("no frame layout".to_owned()))?;
            frames.push(layout.frame_to_fp_offset);
        }
        services.module.clear_context(&mut context);
    }
    flush(services.module, &mut pending, parallel)?;
    drop(services);

    define_program(&mut module, program, target, inputs, &steps)?;

    let bytes = module.finish().emit().map_err(backend)?;
    let listing = keep_listing.then_some(Listing {
        functions: texts,
        routines: callees,
        lists,
        frames,
    });
    let object = Object {
        target: *target,
        bytes,
    };
    Ok((object, listing))
}

#[test]
fn native_function_limits_are_distinct_from_backend_defects() {
    use cranelift_module::ModuleError::Compilation;

    for limit in [CodegenError::CodeTooLarge, CodegenError::ImplLimitExceeded] {
        assert!(matches!(
            function_error(Compilation(limit)),
            EmitError::TooLarge(_)
        ));
    }
    let other = CodegenError::Unsupported("unknown instruction".into());
    assert!(matches!(
        function_error(Compilation(other)),
        EmitError::Backend(_)
    ));
}
