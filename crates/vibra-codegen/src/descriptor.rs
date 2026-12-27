//! The `vibra_program` descriptor and the read-only data it points to.
//!
//! The layout is the bridge's `#[repr(C)]` types: every size and offset below
//! is `size_of` or `offset_of` of those types, never a number typed here, and
//! every pointer field is a relocation. Strings and byte constants are data
//! objects of their own; empty tables are a null pointer and a zero length.

use std::mem::{offset_of, size_of};

use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use vibra_exec::{Constant, Program};
use vibra_ir::external::host::HOST_REGISTRY_MAJOR;
use vibra_nexus_bridge::launch_data::{MAX_LEAVES, MAX_ORIGIN_BYTES, MAX_RECORD_BYTES};
use vibra_nexus_bridge::{
    ABI_VERSION, CONSTANT_ATOM, CONSTANT_BYTES, CONSTANT_STR, MAX_DATA_LEN,
    MAX_TABLE_LEN, PROGRAM_SYMBOL, VibraConstant, VibraFunction, VibraImplementation,
    VibraParam, VibraProgram, VibraTable, VibraType,
};

use crate::error::EmitError;
use crate::services::backend;
use crate::target::Target;

/// What the caller states, because the execution IR alone does not determine
/// it. The generator writes it verbatim, and holds one part of it to the
/// program: `symbols` has every operation the program asks for. That needs the
/// functions, which the descriptor does not carry. Admission holds the rest,
/// the bytes to each other and to the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    /// The registry minor the program needs (`Program::registry_minor`, or
    /// more): `VibraProgram::registry_minor`.
    pub registry_minor: u32,
    /// The host symbols the runtime must have, in byte order: those of the
    /// program's own transfers (`Program::host_symbols`), each of which must be
    /// here, and those its startup performs.
    pub symbols: Vec<&'static str>,
    /// The launch record, as `launch_data::encode` writes it.
    pub launch_record: Vec<u8>,
    /// The origin table, as `launch_data::encode_origins` writes it.
    pub origins: Vec<u8>,
    /// The identity of `origins`, as `launch_data::origins_digest` gives it.
    pub origins_digest: String,
}

/// A relocation target inside a blob.
#[derive(Clone, Copy)]
enum Reloc {
    Function(FuncId),
    Data(DataId),
}

/// The bytes of one data object and the pointers inside them.
struct Blob {
    bytes: Vec<u8>,
    relocs: Vec<(usize, Reloc)>,
    align: u64,
}

impl Blob {
    fn zeroed(len: usize, align: u64) -> Self {
        Self {
            bytes: vec![0; len],
            relocs: Vec::new(),
            align,
        }
    }

    fn put(&mut self, at: usize, value: &[u8]) -> Result<(), EmitError> {
        let end = at.checked_add(value.len());
        let slot = end.and_then(|end| self.bytes.get_mut(at..end));
        slot.ok_or_else(|| {
            EmitError::Contract("a descriptor field lies outside its table".to_owned())
        })?
        .copy_from_slice(value);
        Ok(())
    }

    fn u32_at(&mut self, at: usize, value: u32) -> Result<(), EmitError> {
        self.put(at, &value.to_le_bytes())
    }

    fn u64_at(&mut self, at: usize, value: u64) -> Result<(), EmitError> {
        self.put(at, &value.to_le_bytes())
    }

    /// A `VibraTable` at `at`: the address of `target` and `len`.
    fn table(
        &mut self,
        at: usize,
        target: Option<DataId>,
        len: usize,
    ) -> Result<(), EmitError> {
        let len = u64::try_from(len).map_err(|_| EmitError::TooLarge("a table"))?;
        self.u64_at(at + offset_of!(VibraTable<u8>, len), len)?;
        if let Some(target) = target {
            self.relocs
                .push((at + offset_of!(VibraTable<u8>, ptr), Reloc::Data(target)));
        }
        Ok(())
    }
}

fn define(
    module: &mut ObjectModule,
    name: &str,
    linkage: Linkage,
    blob: Blob,
) -> Result<DataId, EmitError> {
    let id = module
        .declare_data(name, linkage, false, false)
        .map_err(backend)?;
    let mut description = DataDescription::new();
    description.define(blob.bytes.into_boxed_slice());
    description.set_align(blob.align);
    for (offset, target) in blob.relocs {
        let offset =
            u32::try_from(offset).map_err(|_| EmitError::TooLarge("a table"))?;
        match target {
            Reloc::Function(function) => {
                let reference = module.declare_func_in_data(function, &mut description);
                description.write_function_addr(offset, reference);
            }
            Reloc::Data(data) => {
                let global = module.declare_data_in_data(data, &mut description);
                description.write_data_addr(offset, global, 0);
            }
        }
    }
    module.define_data(id, &description).map_err(backend)?;
    Ok(id)
}

/// A UTF-8 or byte string as a data object; `None` for the empty one.
fn bytes(
    module: &mut ObjectModule,
    name: &str,
    content: &[u8],
) -> Result<Option<DataId>, EmitError> {
    if content.is_empty() {
        return Ok(None);
    }
    if u64::try_from(content.len()).map_or(true, |len| len > MAX_DATA_LEN) {
        return Err(EmitError::TooLarge("a string or byte constant"));
    }
    let blob = Blob {
        bytes: content.to_vec(),
        relocs: Vec::new(),
        align: 1,
    };
    define(module, name, Linkage::Local, blob).map(Some)
}

fn limit(len: usize, what: &'static str) -> Result<(), EmitError> {
    if u64::try_from(len).map_or(true, |len| len > MAX_TABLE_LEN) {
        return Err(EmitError::TooLarge(what));
    }
    Ok(())
}

/// Refuses a `what` of `len` elements that no decoder of the runtime takes.
const fn decodable(
    len: usize,
    bound: usize,
    what: &'static str,
) -> Result<(), EmitError> {
    if len > bound {
        return Err(EmitError::TooLarge(what));
    }
    Ok(())
}

fn index(position: usize) -> Result<u32, EmitError> {
    u32::try_from(position).map_err(|_| EmitError::TooLarge("a table"))
}

/// Defines the descriptor and everything it points to. `steps` is the step
/// function of each execution-IR function, by position.
pub(crate) fn define_program(
    module: &mut ObjectModule,
    program: &Program,
    target: &Target,
    inputs: &Inputs,
    steps: &[FuncId],
) -> Result<(), EmitError> {
    limit(program.functions.len(), "the function table")?;
    limit(program.globals.len(), "the module value table")?;
    limit(program.constants.len(), "the constant table")?;
    limit(inputs.symbols.len(), "the symbol table")?;
    limit(program.types.len(), "the type table")?;
    limit(program.implementations.len(), "the implementation table")?;
    decodable(
        inputs.origins.len(),
        MAX_ORIGIN_BYTES,
        "the encoded origin byte count",
    )?;
    decodable(
        inputs.launch_record.len(),
        MAX_RECORD_BYTES,
        "the launch record",
    )?;
    decodable(
        program.entry_params.len(),
        MAX_LEAVES,
        "the parameter table of the entry",
    )?;
    let blocks = program
        .functions
        .iter()
        .try_fold(0_u64, |sum, function| {
            sum.checked_add(u64::try_from(function.blocks.len()).ok()?)
        })
        .ok_or(EmitError::TooLarge("the block count"))?;

    let functions = functions(module, program, steps)?;
    let globals = globals(module, program)?;
    let constants = constants(module, program)?;
    let symbol_table = symbol_table(module, &inputs.symbols)?;
    let params = params(module, program)?;
    let (types, type_components, component_count) = types(module, program)?;
    let (implementations, words, word_count) = implementations(module, program)?;

    let mut descriptor = Blob::zeroed(size_of::<VibraProgram>(), 8);
    descriptor.u32_at(offset_of!(VibraProgram, abi), ABI_VERSION)?;
    descriptor.u32_at(
        offset_of!(VibraProgram, registry_major),
        HOST_REGISTRY_MAJOR,
    )?;
    descriptor.u32_at(
        offset_of!(VibraProgram, registry_minor),
        inputs.registry_minor,
    )?;
    descriptor.u32_at(offset_of!(VibraProgram, entry), program.entry.0)?;
    descriptor.u64_at(
        offset_of!(VibraProgram, function_count),
        u64::try_from(program.functions.len())
            .map_err(|_| EmitError::TooLarge("the function table"))?,
    )?;
    descriptor.u64_at(offset_of!(VibraProgram, block_count), blocks)?;
    descriptor.table(
        offset_of!(VibraProgram, functions),
        functions,
        program.functions.len(),
    )?;
    descriptor.table(
        offset_of!(VibraProgram, globals),
        globals,
        program.globals.len(),
    )?;
    descriptor.table(
        offset_of!(VibraProgram, constants),
        constants,
        program.constants.len(),
    )?;
    descriptor.table(
        offset_of!(VibraProgram, symbols),
        symbol_table,
        inputs.symbols.len(),
    )?;
    for (at, name, content) in [
        (
            offset_of!(VibraProgram, triple),
            "vibra_triple",
            target.triple().as_bytes(),
        ),
        (
            offset_of!(VibraProgram, baseline),
            "vibra_baseline",
            target.baseline().as_bytes(),
        ),
        (
            offset_of!(VibraProgram, origins_digest),
            "vibra_origins_digest",
            inputs.origins_digest.as_bytes(),
        ),
        (
            offset_of!(VibraProgram, origins),
            "vibra_origins",
            inputs.origins.as_slice(),
        ),
        (
            offset_of!(VibraProgram, launch_record),
            "vibra_launch_record",
            inputs.launch_record.as_slice(),
        ),
    ] {
        let data = bytes(module, name, content)?;
        descriptor.table(at, data, content.len())?;
    }
    descriptor.table(
        offset_of!(VibraProgram, params),
        params,
        program.entry_params.len(),
    )?;
    descriptor.table(offset_of!(VibraProgram, types), types, program.types.len())?;
    descriptor.table(
        offset_of!(VibraProgram, type_components),
        type_components,
        component_count,
    )?;
    descriptor.table(
        offset_of!(VibraProgram, implementations),
        implementations,
        program.implementations.len(),
    )?;
    descriptor.table(
        offset_of!(VibraProgram, implementation_words),
        words,
        word_count,
    )?;
    define(module, PROGRAM_SYMBOL, Linkage::Export, descriptor)?;
    Ok(())
}

fn functions(
    module: &mut ObjectModule,
    program: &Program,
    steps: &[FuncId],
) -> Result<Option<DataId>, EmitError> {
    if program.functions.is_empty() {
        return Ok(None);
    }
    let row = size_of::<VibraFunction>();
    let mut blob = Blob::zeroed(row * program.functions.len(), 8);
    for (position, (function, step)) in program.functions.iter().zip(steps).enumerate()
    {
        let at = row * position;
        blob.relocs
            .push((at + offset_of!(VibraFunction, step), Reloc::Function(*step)));
        blob.u32_at(at + offset_of!(VibraFunction, slots), function.slots)?;
        blob.u32_at(at + offset_of!(VibraFunction, params), function.params)?;
        blob.u32_at(at + offset_of!(VibraFunction, env), u32::from(function.env))?;
        blob.u32_at(
            at + offset_of!(VibraFunction, blocks),
            index(function.blocks.len())?,
        )?;
    }
    define(module, "vibra_functions", Linkage::Local, blob).map(Some)
}

fn globals(
    module: &mut ObjectModule,
    program: &Program,
) -> Result<Option<DataId>, EmitError> {
    if program.globals.is_empty() {
        return Ok(None);
    }
    let mut blob = Blob::zeroed(size_of::<u32>() * program.globals.len(), 4);
    for (position, initializer) in program.globals.iter().enumerate() {
        blob.u32_at(size_of::<u32>() * position, initializer.0)?;
    }
    define(module, "vibra_globals", Linkage::Local, blob).map(Some)
}

fn constants(
    module: &mut ObjectModule,
    program: &Program,
) -> Result<Option<DataId>, EmitError> {
    if program.constants.is_empty() {
        return Ok(None);
    }
    let row = size_of::<VibraConstant>();
    let mut blob = Blob::zeroed(row * program.constants.len(), 8);
    for (position, constant) in program.constants.iter().enumerate() {
        let at = row * position;
        let (kind, content) = match constant {
            Constant::Str(text) => (CONSTANT_STR, text.as_bytes()),
            Constant::Bytes(content) => (CONSTANT_BYTES, content.as_slice()),
            Constant::Atom(text) => (CONSTANT_ATOM, text.as_bytes()),
        };
        let data = bytes(module, &format!("vibra_constant_{position}"), content)?;
        blob.u32_at(at + offset_of!(VibraConstant, kind), kind)?;
        blob.table(at + offset_of!(VibraConstant, data), data, content.len())?;
    }
    define(module, "vibra_constants", Linkage::Local, blob).map(Some)
}

fn symbol_table(
    module: &mut ObjectModule,
    symbols: &[&'static str],
) -> Result<Option<DataId>, EmitError> {
    if symbols.is_empty() {
        return Ok(None);
    }
    let row = size_of::<VibraTable<u8>>();
    let mut blob = Blob::zeroed(row * symbols.len(), 8);
    for (position, symbol) in symbols.iter().enumerate() {
        let data = bytes(
            module,
            &format!("vibra_symbol_{position}"),
            symbol.as_bytes(),
        )?;
        blob.table(row * position, data, symbol.len())?;
    }
    define(module, "vibra_symbols", Linkage::Local, blob).map(Some)
}

/// The entry's parameters, a row for each.
fn params(
    module: &mut ObjectModule,
    program: &Program,
) -> Result<Option<DataId>, EmitError> {
    if program.entry_params.is_empty() {
        return Ok(None);
    }
    let row = size_of::<VibraParam>();
    let mut blob = Blob::zeroed(row * program.entry_params.len(), 8);
    for (position, param) in program.entry_params.iter().enumerate() {
        let at = row * position;
        let leaf = param.leaf.as_bytes();
        let data = bytes(module, &format!("vibra_leaf_{position}"), leaf)?;
        blob.table(at + offset_of!(VibraParam, leaf), data, leaf.len())?;
        if let Some((some, none)) = param.optional {
            blob.u32_at(at + offset_of!(VibraParam, optional), 1)?;
            blob.u32_at(at + offset_of!(VibraParam, some), some)?;
            blob.u32_at(at + offset_of!(VibraParam, none), none)?;
        }
    }
    define(module, "vibra_params", Linkage::Local, blob).map(Some)
}

/// The type table: a row for each node, and the component lists of all
/// nodes end to end, with the number of components. The nodes are written as
/// the verified program holds them, in index order.
fn types(
    module: &mut ObjectModule,
    program: &Program,
) -> Result<(Option<DataId>, Option<DataId>, usize), EmitError> {
    if program.types.is_empty() {
        return Ok((None, None, 0));
    }
    let row = size_of::<VibraType>();
    let mut nodes = Blob::zeroed(row * program.types.len(), 4);
    let mut components = Vec::new();
    for (position, node) in program.types.iter().enumerate() {
        let at = row * position;
        nodes.u32_at(at + offset_of!(VibraType, form), node.form.code())?;
        nodes.u32_at(at + offset_of!(VibraType, head), node.head)?;
        nodes.u32_at(at + offset_of!(VibraType, first), index(components.len())?)?;
        nodes.u32_at(
            at + offset_of!(VibraType, count),
            index(node.components.len())?,
        )?;
        components.extend(node.components.iter().map(|component| component.0));
    }
    limit(components.len(), "the type component table")?;
    let nodes = define(module, "vibra_types", Linkage::Local, nodes).map(Some)?;
    if components.is_empty() {
        return Ok((nodes, None, 0));
    }
    let mut blob = Blob::zeroed(size_of::<u32>() * components.len(), 4);
    for (position, component) in components.iter().enumerate() {
        blob.u32_at(size_of::<u32>() * position, *component)?;
    }
    let listed = define(module, "vibra_type_components", Linkage::Local, blob)?;
    Ok((nodes, Some(listed), components.len()))
}

/// The implementation table: a row for each implementation, and the words of
/// all rows end to end, with the number of words. A row's words are its
/// argument keys, its choices, and the number and entry of each member.
fn implementations(
    module: &mut ObjectModule,
    program: &Program,
) -> Result<(Option<DataId>, Option<DataId>, usize), EmitError> {
    if program.implementations.is_empty() {
        return Ok((None, None, 0));
    }
    let row = size_of::<VibraImplementation>();
    let mut rows = Blob::zeroed(row * program.implementations.len(), 4);
    let mut words: Vec<u32> = Vec::new();
    for (position, implementation) in program.implementations.iter().enumerate() {
        let at = row * position;
        let fields = [
            (
                offset_of!(VibraImplementation, interface),
                implementation.interface,
            ),
            (
                offset_of!(VibraImplementation, binders),
                implementation.binders,
            ),
            (
                offset_of!(VibraImplementation, receiver),
                implementation.receiver.0,
            ),
            (offset_of!(VibraImplementation, first), index(words.len())?),
            (
                offset_of!(VibraImplementation, arguments),
                index(implementation.arguments.len())?,
            ),
            (
                offset_of!(VibraImplementation, choices),
                index(implementation.choices.len())?,
            ),
            (
                offset_of!(VibraImplementation, members),
                index(implementation.members.len())?,
            ),
        ];
        for (offset, value) in fields {
            rows.u32_at(at + offset, value)?;
        }
        words.extend(implementation.arguments.iter().map(|key| key.0));
        words.extend(implementation.choices.iter().map(|choice| choice.0));
        for (member, entry) in &implementation.members {
            words.extend([*member, entry.0]);
        }
    }
    limit(words.len(), "the implementation words")?;
    let rows =
        define(module, "vibra_implementations", Linkage::Local, rows).map(Some)?;
    if words.is_empty() {
        return Ok((rows, None, 0));
    }
    let mut blob = Blob::zeroed(size_of::<u32>() * words.len(), 4);
    for (position, word) in words.iter().enumerate() {
        blob.u32_at(size_of::<u32>() * position, *word)?;
    }
    let listed = define(module, "vibra_implementation_words", Linkage::Local, blob)?;
    Ok((rows, Some(listed), words.len()))
}
