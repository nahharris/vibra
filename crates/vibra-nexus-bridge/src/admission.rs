//! Admission of a [`VibraProgram`]: every fact of the descriptor is checked,
//! in the order of [`ADMISSION_FACTS`], and what the runtime needs of it is
//! copied into owned, safe data, before any driver is built and before any
//! step function is called.
//!
//! After [`admit`] returns, the runtime holds no pointer into the descriptor:
//! the tables are copied, and the only raw pointers that are read later are the
//! operand lists generated code passes to the routines.
//!
//! Whether the profile has a driver for what the launch record asks is no fact
//! of this list. The launch sequence asks the driver, as it does for every
//! executor.

use std::collections::BTreeSet;
use std::fmt;

use vibra_host::launch_data::{
    self, LaunchRecord, MAX_LEAVES, MAX_ORIGIN_BYTES, MAX_RECORD_BYTES, RecordError,
};
use vibra_host::recipe::{BindingPlan, LeafName};
use vibra_host::startup::EntryShape;
use vibra_ir::SourceOrigin;
use vibra_ir::external::host::{HOST_REGISTRY_MAJOR, HostOp, host_row};
use vibra_nexus::entry::EntryParam;
use vibra_nexus::select::{Implementation, Member};
use vibra_nexus::{
    AdmitError, Implementations, MAX_FRAME_SLOTS, Requirements, TypeNode, TypeTable,
    admit as admit_requirements,
};

use crate::abi::{
    ARCHIVE_BASELINE, ARCHIVE_TRIPLE, CONSTANT_ATOM, CONSTANT_BYTES, CONSTANT_STR,
    VibraConstant, VibraFunction, VibraParam, VibraProgram, VibraStep, VibraTable,
    VibraType,
};

/// The most functions, module values, constants, symbols, type nodes, or type
/// components a descriptor may declare.
pub const MAX_TABLE_LEN: u64 = 1 << 24;
/// The most bytes one string or byte constant of a descriptor may have.
pub const MAX_DATA_LEN: u64 = 1 << 30;

/// One fact of a descriptor that admission checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fact {
    /// The version is the archive's.
    Abi,
    /// The host registry has the major, the minor, and each required symbol.
    Registry,
    /// The function and block counts are those of the tables, and the tables
    /// they count are well formed.
    Counts,
    /// The type table is well formed: its form codes are known, its component
    /// lists tile the component table, and its nodes satisfy the canonical
    /// rules.
    Types,
    /// The implementation table is well formed: its rows tile the word table,
    /// their keys and choices are nodes of the type table open in at most
    /// their binders, a key fixes each binder, and each member names a
    /// function that takes an environment.
    Implementations,
    /// The triple and the CPU baseline are the archive's.
    Target,
    /// The digest is that of the origin table, and the table decodes.
    Origins,
    /// The launch record decodes, and each recipe identity recomputes.
    LaunchRecord,
    /// Each recipe decodes, its policy with it, and the required host symbols
    /// are what the launch record asks and allows: each operation startup
    /// performs is listed, and the interface of each listed operation is in
    /// the ceiling.
    Policy,
    /// The entry's parameters are the leaves of the launch record.
    EntryShape,
}

/// The order of admission: [`admit`] checks these facts, one after the other,
/// and stops at the first that does not hold. Each needs only what the facts
/// before it established.
pub const ADMISSION_FACTS: [Fact; 10] = [
    Fact::Abi,
    Fact::Registry,
    Fact::Counts,
    Fact::Types,
    Fact::Implementations,
    Fact::Target,
    Fact::Origins,
    Fact::LaunchRecord,
    Fact::Policy,
    Fact::EntryShape,
];

// A reference to the descriptor is formed for every other fact, and only the
// version says that the descriptor has the layout of one.
const _: () = assert!(matches!(ADMISSION_FACTS, [Fact::Abi, ..]));

impl fmt::Display for Fact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Abi => "runtime ABI",
            Self::Registry => "registry",
            Self::Counts => "function and block counts",
            Self::Types => "type table",
            Self::Implementations => "implementation table",
            Self::Target => "target and CPU profile",
            Self::Origins => "source-origin mapping",
            Self::LaunchRecord => "launch record",
            Self::Policy => "binding policy requirements",
            Self::EntryShape => "entry's shape",
        })
    }
}

/// What a descriptor has where the runtime wants something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// What was read.
    pub what: String,
    /// The value found.
    pub found: String,
    /// The value wanted.
    pub wanted: String,
}

impl Mismatch {
    /// The mismatch of `what`, which is `found` and not `wanted`.
    #[must_use]
    pub fn new(
        what: impl Into<String>,
        found: impl fmt::Display,
        wanted: impl fmt::Display,
    ) -> Self {
        Self {
            what: what.into(),
            found: found.to_string(),
            wanted: wanted.to_string(),
        }
    }
}

/// Holds `found` and `wanted` equal.
fn same<T: PartialEq + fmt::Display>(
    what: &str,
    found: T,
    wanted: T,
) -> Result<(), Mismatch> {
    if found == wanted {
        Ok(())
    } else {
        Err(Mismatch::new(what, found, wanted))
    }
}

/// Why the runtime refuses a program, none of which then runs: the first fact
/// of [`ADMISSION_FACTS`] that does not hold, and the value that breaks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// [`Fact::Abi`] does not hold.
    Abi(Mismatch),
    /// [`Fact::Registry`] does not hold.
    Registry(Mismatch),
    /// [`Fact::Counts`] does not hold.
    Counts(Mismatch),
    /// [`Fact::Types`] does not hold.
    Types(Mismatch),
    /// [`Fact::Implementations`] does not hold.
    Implementations(Mismatch),
    /// [`Fact::Target`] does not hold.
    Target(Mismatch),
    /// [`Fact::Origins`] does not hold.
    Origins(Mismatch),
    /// [`Fact::LaunchRecord`] does not hold.
    LaunchRecord(Mismatch),
    /// [`Fact::Policy`] does not hold.
    Policy(Mismatch),
    /// [`Fact::EntryShape`] does not hold.
    EntryShape(Mismatch),
}

impl Refusal {
    const fn parts(&self) -> (Fact, &Mismatch) {
        match self {
            Self::Abi(mismatch) => (Fact::Abi, mismatch),
            Self::Registry(mismatch) => (Fact::Registry, mismatch),
            Self::Counts(mismatch) => (Fact::Counts, mismatch),
            Self::Types(mismatch) => (Fact::Types, mismatch),
            Self::Implementations(mismatch) => (Fact::Implementations, mismatch),
            Self::Target(mismatch) => (Fact::Target, mismatch),
            Self::Origins(mismatch) => (Fact::Origins, mismatch),
            Self::LaunchRecord(mismatch) => (Fact::LaunchRecord, mismatch),
            Self::Policy(mismatch) => (Fact::Policy, mismatch),
            Self::EntryShape(mismatch) => (Fact::EntryShape, mismatch),
        }
    }

    /// The fact that does not hold.
    #[must_use]
    pub const fn fact(&self) -> Fact {
        self.parts().0
    }

    /// The value found and the value wanted.
    #[must_use]
    pub const fn mismatch(&self) -> &Mismatch {
        self.parts().1
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (
            fact,
            Mismatch {
                what,
                found,
                wanted,
            },
        ) = self.parts();
        write!(formatter, "{fact}: {what}: found {found}, wanted {wanted}")
    }
}

/// A function of an admitted program.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FunctionInfo {
    pub(crate) step: VibraStep,
    pub(crate) slots: u32,
    pub(crate) params: u32,
    pub(crate) env: bool,
    pub(crate) blocks: u32,
}

/// A constant of an admitted program.
#[derive(Clone, Debug)]
pub(crate) enum ConstantData {
    Str(String),
    Atom(String),
    Bytes(Vec<u8>),
}

/// The functions and the data of an admitted object, as safe owned data: what
/// its steps run on, whatever the record field of the descriptor holds.
#[derive(Debug)]
pub(crate) struct Image {
    pub(crate) functions: Vec<FunctionInfo>,
    pub(crate) entry: u32,
    pub(crate) globals: Vec<u32>,
    pub(crate) constants: Vec<ConstantData>,
    pub(crate) origins: Vec<SourceOrigin>,
    /// The type table, which every run installs in its context.
    pub(crate) types: TypeTable,
    /// The implementation table, installed after the type table.
    pub(crate) implementations: Implementations,
    /// The operations of the required host symbols: the only ones the program
    /// may ask for.
    pub(crate) operations: BTreeSet<HostOp>,
}

/// A program that passed admission, as safe owned data.
#[derive(Debug)]
pub struct Admitted {
    pub(crate) image: Image,
    params: Vec<EntryParam>,
    record: LaunchRecord,
    plan: BindingPlan,
    shape: EntryShape,
}

impl Admitted {
    /// The origin table: ordinal `n` names row `n - 1`.
    #[must_use]
    pub fn origins(&self) -> &[SourceOrigin] {
        &self.image.origins
    }

    /// The type table: the nodes the object carries, as owned data.
    #[must_use]
    pub const fn types(&self) -> &TypeTable {
        &self.image.types
    }

    /// The implementation table, as owned data.
    #[must_use]
    pub const fn implementations(&self) -> &Implementations {
        &self.image.implementations
    }

    /// The number of module values of the program.
    #[must_use]
    pub fn globals(&self) -> usize {
        self.image.globals.len()
    }

    /// The entry's parameters, in order: the leaves of [`Self::shape`], each
    /// with the variant indices of its `Option` when it is optional.
    #[must_use]
    pub fn entry_params(&self) -> &[EntryParam] {
        &self.params
    }

    /// The binding plan, in startup order.
    #[must_use]
    pub const fn plan(&self) -> &BindingPlan {
        &self.plan
    }

    /// The entry's row and its leaves, in parameter order.
    #[must_use]
    pub const fn shape(&self) -> &EntryShape {
        &self.shape
    }

    /// The launch record: the target and where it is named, the identities of
    /// its trace header, and its static admission ceiling.
    #[must_use]
    pub const fn launch_record(&self) -> &LaunchRecord {
        &self.record
    }
}

/// Reads a table as a slice. Its length is checked before its address is
/// looked at.
///
/// # Safety
///
/// A table with `len > 0` must address `len` initialized elements that are
/// valid for reads for `'a` and are not mutated during it.
unsafe fn read<'a, T>(
    table: &VibraTable<T>,
    what: &str,
    limit: u64,
) -> Result<&'a [T], Mismatch> {
    let count = format_args!("{} elements", table.len);
    let len = usize::try_from(table.len)
        .ok()
        .filter(|_| table.len <= limit)
        .ok_or_else(|| Mismatch::new(what, count, format_args!("at most {limit}")))?;
    if len == 0 {
        return Ok(&[]);
    }
    if table.ptr.is_null() {
        let found = format_args!("a null address of {count}");
        return Err(Mismatch::new(what, found, "an address"));
    }
    if !table.ptr.is_aligned() {
        return Err(Mismatch::new(
            what,
            "a misaligned address",
            "an aligned address",
        ));
    }
    // SAFETY: the pointer is non-null and aligned, and the length is at most
    // `limit`, which keeps the byte size below `isize::MAX`. That the memory
    // is initialized, readable, and unchanging for `'a` is the caller's
    // contract: the code generator emitted the table as read-only data.
    Ok(unsafe { std::slice::from_raw_parts(table.ptr, len) })
}

/// Reads a table of bytes as UTF-8 text.
///
/// # Safety
///
/// As [`read`].
unsafe fn read_text<'a>(
    table: &VibraTable<u8>,
    what: &str,
) -> Result<&'a str, Mismatch> {
    // SAFETY: forwarded; the caller's contract is that of `read`.
    let bytes = unsafe { read(table, what, MAX_DATA_LEN) }?;
    std::str::from_utf8(bytes)
        .map_err(|_| Mismatch::new(what, "bytes that are not UTF-8", "UTF-8 text"))
}

/// The bound `limit` of a decoder as the length of a table.
const fn bound(limit: usize) -> u64 {
    limit as u64
}

/// What the facts checked so far established.
#[derive(Default)]
struct Established {
    operations: BTreeSet<HostOp>,
    functions: Vec<FunctionInfo>,
    globals: Vec<u32>,
    constants: Vec<ConstantData>,
    types: TypeTable,
    implementations: Implementations,
    origins: Vec<SourceOrigin>,
    launch: Option<(LaunchRecord, BindingPlan, EntryShape)>,
    /// The leaf whose recipe did not decode, in a record that is otherwise
    /// whole.
    undecoded: Option<LeafName>,
    params: Vec<EntryParam>,
}

impl Established {
    fn function(&self, index: u32) -> Option<&FunctionInfo> {
        self.functions.get(usize::try_from(index).ok()?)
    }

    /// Checks `fact` of `program` and keeps what it read.
    ///
    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn check(
        &mut self,
        fact: Fact,
        program: *const VibraProgram,
    ) -> Result<(), Refusal> {
        // SAFETY: forwarded to each check; the caller's contract covers every
        // table of the descriptor. The version is the first fact, and no other
        // is checked when it does not hold, so each reference is to a whole
        // descriptor of this version.
        unsafe {
            match fact {
                Fact::Abi => abi(program).map_err(Refusal::Abi),
                Fact::Registry => self.registry(&*program).map_err(Refusal::Registry),
                Fact::Counts => self.counts(&*program).map_err(Refusal::Counts),
                Fact::Types => self.types(&*program).map_err(Refusal::Types),
                Fact::Implementations => self
                    .implementations(&*program)
                    .map_err(Refusal::Implementations),
                Fact::Target => target(&*program).map_err(Refusal::Target),
                Fact::Origins => self.origins(&*program).map_err(Refusal::Origins),
                Fact::LaunchRecord => {
                    self.launch_record(&*program).map_err(Refusal::LaunchRecord)
                }
                Fact::Policy => self.policy().map_err(Refusal::Policy),
                Fact::EntryShape => {
                    self.entry_shape(&*program).map_err(Refusal::EntryShape)
                }
            }
        }
    }

    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn registry(&mut self, program: &VibraProgram) -> Result<(), Mismatch> {
        same(
            "the registry major",
            program.registry_major,
            HOST_REGISTRY_MAJOR,
        )?;
        // SAFETY: the caller's contract covers every table of the descriptor.
        let symbols =
            unsafe { read(&program.symbols, "the symbol table", MAX_TABLE_LEN) }?;
        let mut host_symbols = Vec::with_capacity(symbols.len());
        for (index, symbol) in symbols.iter().enumerate() {
            // SAFETY: the caller's contract covers every string.
            let name = unsafe { read_text(symbol, &format!("host symbol {index}")) }?;
            host_symbols.push(name);
        }
        self.operations = host_symbols
            .iter()
            .filter_map(|symbol| host_row(symbol))
            .map(|row| row.op)
            .collect();
        admit_requirements(&Requirements {
            abi: program.abi,
            registry_minor: program.registry_minor,
            host_symbols,
        })
        .map_err(requirement)
    }

    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn counts(&mut self, program: &VibraProgram) -> Result<(), Mismatch> {
        same(
            "the function count",
            program.function_count,
            program.functions.len,
        )?;
        if program.functions.len == 0 {
            return Err(Mismatch::new(
                "the function table",
                "0 elements",
                "a function",
            ));
        }
        // SAFETY: the caller's contract covers every table of the descriptor.
        let functions =
            unsafe { read(&program.functions, "the function table", MAX_TABLE_LEN) }?;
        let mut blocks = 0_u64;
        for (index, row) in functions.iter().enumerate() {
            blocks = blocks.saturating_add(u64::from(row.blocks));
            self.functions.push(function(index, row)?);
        }
        same("the block count", program.block_count, blocks)?;
        if self.function(program.entry).is_none() {
            return Err(Mismatch::new(
                "the entry",
                format_args!("function {}", program.entry),
                format_args!("a function below {}", functions.len()),
            ));
        }

        // SAFETY: the caller's contract covers every table of the descriptor.
        let globals =
            unsafe { read(&program.globals, "the module value table", MAX_TABLE_LEN) }?;
        for (global, initializer) in globals.iter().enumerate() {
            let what = format!("the initializer of module value {global}");
            match self.function(*initializer) {
                None => {
                    return Err(Mismatch::new(
                        what,
                        format_args!("function {initializer}"),
                        format_args!("a function below {}", functions.len()),
                    ));
                }
                Some(info) if info.params != 0 || info.env => {
                    return Err(Mismatch::new(
                        what,
                        "a function that takes operands",
                        "a function that takes none",
                    ));
                }
                Some(_) => {}
            }
        }
        self.globals = globals.to_vec();

        // SAFETY: the caller's contract covers every table of the descriptor.
        let constants =
            unsafe { read(&program.constants, "the constant table", MAX_TABLE_LEN) }?;
        for (index, row) in constants.iter().enumerate() {
            // SAFETY: the caller's contract covers every string and every byte
            // constant.
            self.constants.push(unsafe { constant(index, row) }?);
        }
        Ok(())
    }

    /// Both lengths are checked before either address is looked at, and the
    /// rows are copied before any is read as a node. The form codes, the
    /// tiling and the canonical rules are then those of
    /// [`TypeTable::new`], which reads a component only within the copied
    /// table.
    ///
    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn types(&mut self, program: &VibraProgram) -> Result<(), Mismatch> {
        let (nodes, components) = ("the type table", "the type component table");
        lengths([
            (nodes, program.types.len),
            (components, program.type_components.len),
        ])?;
        // SAFETY: the caller's contract covers every table of the descriptor.
        let rows = unsafe { read(&program.types, nodes, MAX_TABLE_LEN) }?;
        // SAFETY: the caller's contract covers every table of the descriptor.
        let listed =
            unsafe { read(&program.type_components, components, MAX_TABLE_LEN) }?;
        let rows = rows
            .iter()
            .map(|row: &VibraType| TypeNode {
                form: row.form,
                head: row.head,
                first: row.first,
                count: row.count,
            })
            .collect();
        self.types = TypeTable::new(rows, listed.to_vec())
            .map_err(|fault| Mismatch::new(fault.what, fault.found, fault.wanted))?;
        Ok(())
    }

    /// Both lengths are checked before either address is looked at. Each
    /// row's words are read only within the copied word table, and the rows
    /// are then held to [`Implementations::new`] over the admitted type
    /// table.
    ///
    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn implementations(
        &mut self,
        program: &VibraProgram,
    ) -> Result<(), Mismatch> {
        let (table, words) = ("the implementation table", "the implementation words");
        lengths([
            (table, program.implementations.len),
            (words, program.implementation_words.len),
        ])?;
        // SAFETY: the caller's contract covers every table of the descriptor.
        let rows = unsafe { read(&program.implementations, table, MAX_TABLE_LEN) }?;
        // SAFETY: the caller's contract covers every table of the descriptor.
        let listed =
            unsafe { read(&program.implementation_words, words, MAX_TABLE_LEN) }?;
        let mut next = 0_u64;
        let mut decoded = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            let what = |field: &str| format!("the {field} of implementation {index}");
            same(&what("reserved field"), row.reserved, 0)?;
            same(&what("first word"), u64::from(row.first), next)?;
            let pairs = u64::from(row.members).saturating_mul(2);
            let count = u64::from(row.arguments)
                .saturating_add(u64::from(row.choices))
                .saturating_add(pairs);
            next = next.saturating_add(count);
            let end = usize::try_from(next)
                .ok()
                .filter(|end| *end <= listed.len());
            let Some(end) = end else {
                return Err(Mismatch::new(
                    what("words"),
                    format_args!("{count} from {}", row.first),
                    format_args!("an end within the {} words", listed.len()),
                ));
            };
            let start = usize::try_from(row.first).unwrap_or(end);
            let own = listed.get(start..end).unwrap_or_default();
            let (arguments, rest) =
                own.split_at(usize::try_from(row.arguments).unwrap_or(0));
            let (choices, pairs) =
                rest.split_at(usize::try_from(row.choices).unwrap_or(0));
            let mut members = Vec::with_capacity(pairs.len() / 2);
            for pair in pairs.chunks_exact(2) {
                let [member, entry] =
                    [pair.first(), pair.get(1)].map(|word| *word.unwrap_or(&0));
                match self.function(entry) {
                    Some(info) if info.env => members.push(Member {
                        member,
                        function: entry,
                        slots: info.slots,
                        params: info.params,
                    }),
                    Some(_) => {
                        return Err(Mismatch::new(
                            what("member entries"),
                            "a function that takes no environment",
                            "a function that takes an environment",
                        ));
                    }
                    None => {
                        return Err(Mismatch::new(
                            what("member entries"),
                            format_args!("function {entry}"),
                            format_args!("a function below {}", self.functions.len()),
                        ));
                    }
                }
            }
            decoded.push(Implementation {
                interface: row.interface,
                binders: row.binders,
                receiver: row.receiver,
                arguments: arguments.to_vec(),
                choices: choices.to_vec(),
                members,
            });
        }
        same(words, u64::try_from(listed.len()).unwrap_or(u64::MAX), next)?;
        self.implementations = Implementations::new(decoded, &self.types)
            .map_err(|fault| Mismatch::new(table, fault, "a table a match can read"))?;
        Ok(())
    }

    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn origins(&mut self, program: &VibraProgram) -> Result<(), Mismatch> {
        // SAFETY: the caller's contract covers every string.
        let digest = unsafe { read_text(&program.origins_digest, "the digest") }?;
        let what = "the origin table";
        // SAFETY: the caller's contract covers every table of the descriptor.
        let bytes = unsafe { read(&program.origins, what, bound(MAX_ORIGIN_BYTES)) }?;
        let computed = launch_data::origins_digest(bytes);
        same("the digest of the origin table", digest, computed.as_str())?;
        self.origins = launch_data::decode_origins(bytes)
            .map_err(|error| undecodable(what, &error, "a canonical origin table"))?;
        Ok(())
    }

    /// Decodes the whole record. An undecodable recipe is kept for the fact
    /// after this one: the decoder answers it only of a record whose envelope
    /// and recipe identities hold.
    ///
    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn launch_record(&mut self, program: &VibraProgram) -> Result<(), Mismatch> {
        let what = "the launch record";
        // SAFETY: the caller's contract covers every table of the descriptor.
        let bytes =
            unsafe { read(&program.launch_record, what, bound(MAX_RECORD_BYTES)) }?;
        match launch_data::decode(bytes) {
            Ok(launch) => self.launch = Some(launch),
            Err(RecordError::Recipe(leaf)) => self.undecoded = Some(leaf),
            Err(error) => {
                return Err(undecodable(what, &error, "a canonical launch record"));
            }
        }
        Ok(())
    }

    /// Each recipe decoded, and the required host symbols are what the decoded
    /// record asks and allows. Both comparisons need the record, which the
    /// decoder answers only with every recipe, so they are made here and not
    /// where the symbols are read.
    fn policy(&self) -> Result<(), Mismatch> {
        if let Some(leaf) = &self.undecoded {
            return Err(Mismatch::new(
                format!("the recipe of `{leaf}`"),
                "a recipe that does not decode",
                "a recipe of the registry with a policy the broker decodes",
            ));
        }
        let Some((record, plan, _)) = &self.launch else {
            return Ok(());
        };
        let what = "the required host symbols";
        let performed = plan.startup_operations();
        if let Some(op) = performed.difference(&self.operations).next() {
            return Err(Mismatch::new(
                what,
                format_args!("a list without `{}`", op.symbol()),
                "every operation startup performs",
            ));
        }
        for op in &self.operations {
            let path = op.interface().owner().path();
            let root = path.trim_start_matches('@');
            if !record.ceiling.roots().iter().any(|it| it.path() == root) {
                return Err(Mismatch::new(
                    what,
                    format_args!("`{}`, an operation of `{root}`", op.symbol()),
                    "operations of the launch record's ceiling",
                ));
            }
        }
        Ok(())
    }

    /// # Safety
    ///
    /// As [`admit`].
    unsafe fn entry_shape(&mut self, program: &VibraProgram) -> Result<(), Mismatch> {
        let what = "the entry's parameter table";
        // SAFETY: the caller's contract covers every table of the descriptor.
        let rows = unsafe { read(&program.params, what, bound(MAX_LEAVES)) }?;
        for (index, row) in rows.iter().enumerate() {
            // SAFETY: the caller's contract covers every string.
            self.params.push(unsafe { parameter(index, row) }?);
        }
        let leaves = self
            .launch
            .as_ref()
            .map_or(&[][..], |(_, _, shape)| &shape.leaves);
        for index in 0..rows.len().max(leaves.len()) {
            let found = self
                .params
                .get(index)
                .map(|param| (param.leaf.as_str(), param.optional.is_some()));
            let wanted = leaves
                .get(index)
                .map(|leaf| (leaf.name.as_str(), leaf.optional));
            if found != wanted {
                return Err(Mismatch::new(
                    format!("parameter {index} of the entry"),
                    describe(found),
                    describe(wanted),
                ));
            }
        }
        if let Some(entry) = self.function(program.entry) {
            if entry.env {
                return Err(Mismatch::new(
                    "the entry",
                    "a function that takes an environment",
                    "a function that takes its leaves alone",
                ));
            }
            same(
                "the parameter count of the entry",
                u64::from(entry.params),
                program.params.len,
            )?;
        }
        Ok(())
    }

    /// The program every fact was established of.
    fn admitted(self, entry: u32) -> Result<Admitted, Refusal> {
        let (record, plan, shape) = self.launch.ok_or_else(|| {
            Refusal::LaunchRecord(Mismatch::new(
                "the launch record",
                "no record",
                "a canonical launch record",
            ))
        })?;
        Ok(Admitted {
            image: Image {
                functions: self.functions,
                entry,
                globals: self.globals,
                constants: self.constants,
                origins: self.origins,
                types: self.types,
                implementations: self.implementations,
                operations: self.operations,
            },
            params: self.params,
            record,
            plan,
            shape,
        })
    }
}

/// Holds each table length of `tables` to [`MAX_TABLE_LEN`], before any of
/// their addresses is read.
fn lengths<const N: usize>(tables: [(&str, u64); N]) -> Result<(), Mismatch> {
    for (what, len) in tables {
        if len > MAX_TABLE_LEN {
            return Err(Mismatch::new(
                what,
                format_args!("{len} elements"),
                format_args!("at most {MAX_TABLE_LEN}"),
            ));
        }
    }
    Ok(())
}

/// What a decoder rejected.
fn undecodable(what: &str, error: &RecordError, wanted: &str) -> Mismatch {
    let found = match error {
        RecordError::Field(field) => format!("bytes whose {field} is rejected"),
        RecordError::Leaf(leaf, field) => {
            format!("a leaf `{leaf}` whose {field} is rejected")
        }
        RecordError::Recipe(leaf) => {
            format!("a leaf `{leaf}` whose recipe does not decode")
        }
    };
    Mismatch::new(what, found, wanted)
}

/// A leaf, by its name and its optionality.
fn describe(leaf: Option<(&str, bool)>) -> String {
    match leaf {
        None => "no leaf".to_owned(),
        Some((name, true)) => format!("the optional leaf `{name}`"),
        Some((name, false)) => format!("the required leaf `{name}`"),
    }
}

/// The version alone, read by its address: what follows it may be of another
/// layout, so no reference to a [`VibraProgram`] is formed.
///
/// # Safety
///
/// As [`admit`].
unsafe fn abi(program: *const VibraProgram) -> Result<(), Mismatch> {
    // SAFETY: the version is the first field of a descriptor of every version,
    // and the caller's contract says that it is aligned and readable.
    let version = unsafe { (&raw const (*program).abi).read() };
    admit_requirements(&Requirements {
        abi: version,
        registry_minor: 0,
        host_symbols: Vec::new(),
    })
    .map_err(requirement)
}

/// The requirement the runtime does not meet.
fn requirement(error: AdmitError) -> Mismatch {
    match error {
        AdmitError::Abi { runtime, program } => {
            Mismatch::new("the version", program, runtime)
        }
        AdmitError::RegistryMinor { runtime, program } => Mismatch::new(
            "the registry minor",
            program,
            format_args!("at most {runtime}"),
        ),
        AdmitError::UnknownSymbol(symbol) => Mismatch::new(
            "a required host symbol",
            format_args!("`{symbol}`"),
            "a symbol of the registry",
        ),
    }
}

/// # Safety
///
/// As [`admit`].
unsafe fn target(program: &VibraProgram) -> Result<(), Mismatch> {
    // SAFETY: the caller's contract covers every string.
    let triple = unsafe { read_text(&program.triple, "the target triple") }?;
    same("the target triple", triple, ARCHIVE_TRIPLE)?;
    // SAFETY: the caller's contract covers every string.
    let baseline = unsafe { read_text(&program.baseline, "the CPU baseline") }?;
    same("the CPU baseline", baseline, ARCHIVE_BASELINE)
}

/// The function at `index` of the function table.
fn function(index: usize, row: &VibraFunction) -> Result<FunctionInfo, Mismatch> {
    let step = row.step.ok_or_else(|| {
        Mismatch::new(
            format!("the step of function {index}"),
            "a null address",
            "an address",
        )
    })?;
    if row.env > 1 {
        let what = format!("the environment flag of function {index}");
        return Err(Mismatch::new(what, row.env, "0 or 1"));
    }
    if row.blocks == 0 {
        let what = format!("the blocks of function {index}");
        return Err(Mismatch::new(what, 0, "at least 1"));
    }
    let what = format!("the frame of function {index}");
    let found = format_args!("{} slots", row.slots);
    if row.slots > MAX_FRAME_SLOTS {
        let wanted = format_args!("at most {MAX_FRAME_SLOTS}");
        return Err(Mismatch::new(what, found, wanted));
    }
    let operands = u64::from(row.params) + u64::from(row.env);
    if operands > u64::from(row.slots) {
        let wanted = format_args!("at least {operands}");
        return Err(Mismatch::new(what, found, wanted));
    }
    Ok(FunctionInfo {
        step,
        slots: row.slots,
        params: row.params,
        env: row.env == 1,
        blocks: row.blocks,
    })
}

/// The constant at `index` of the constant table.
///
/// # Safety
///
/// As [`read`], for the data of the constant.
unsafe fn constant(
    index: usize,
    row: &VibraConstant,
) -> Result<ConstantData, Mismatch> {
    if row.reserved != 0 {
        let what = format!("the reserved field of constant {index}");
        return Err(Mismatch::new(what, row.reserved, 0));
    }
    let what = format!("the data of constant {index}");
    // SAFETY: forwarded; the caller's contract is that of `read`.
    unsafe {
        match row.kind {
            CONSTANT_STR => {
                Ok(ConstantData::Str(read_text(&row.data, &what)?.to_owned()))
            }
            CONSTANT_ATOM => {
                Ok(ConstantData::Atom(read_text(&row.data, &what)?.to_owned()))
            }
            CONSTANT_BYTES => Ok(ConstantData::Bytes(
                read(&row.data, &what, MAX_DATA_LEN)?.to_vec(),
            )),
            kind => Err(Mismatch::new(
                format!("the kind of constant {index}"),
                kind,
                "the kind of a string, an atom, or bytes",
            )),
        }
    }
}

/// The entry's parameter at `index` of the parameter table.
///
/// # Safety
///
/// As [`read`], for the name of the leaf.
unsafe fn parameter(index: usize, row: &VibraParam) -> Result<EntryParam, Mismatch> {
    // SAFETY: forwarded; the caller's contract is that of `read`.
    let leaf =
        unsafe { read_text(&row.leaf, &format!("the leaf of parameter {index}")) }?;
    let optional = match (row.optional, row.some, row.none, row.reserved) {
        (0, 0, 0, 0) => None,
        // The `Option` of an optional leaf has two variants, `0` and `1`.
        (1, some @ (0 | 1), none @ (0 | 1), 0) if some != none => Some((some, none)),
        (optional, some, none, reserved) => {
            return Err(Mismatch::new(
                format!("parameter {index} of the entry"),
                format_args!(
                    "optional {optional}, some {some}, none {none}, reserved {reserved}"
                ),
                "a required leaf with no variant, or an optional one with the variants 0 and 1",
            ));
        }
    };
    Ok(EntryParam {
        leaf: leaf.to_owned(),
        optional,
    })
}

/// Checks each fact of [`ADMISSION_FACTS`] in order, and copies what the
/// runtime needs of the descriptor.
///
/// The version is checked first, and nothing else is read from a program of
/// another version: its layout may differ, so `program` is an address, and a
/// reference is formed only when the version is this archive's. No address of
/// the descriptor is read before its length is checked.
///
/// # Errors
///
/// The first fact that does not hold.
///
/// # Safety
///
/// `program` must be the address, aligned to 8 bytes, of a descriptor: of its
/// version and, when that is [`ABI_VERSION`](vibra_nexus::ABI_VERSION), of a
/// whole [`VibraProgram`]. That descriptor, every table it addresses, and every
/// string those tables address must be initialized memory that is valid for
/// reads and is not mutated for the duration of the call. The code generator
/// guarantees it by emitting the descriptor and its tables as read-only data of
/// the program. Admission does not call the steps. The caller must ensure
/// that whenever the returned program can be executed, every step remains
/// callable and honors the routine contract for every such call. This
/// obligation extends beyond admission: safe code can turn an [`Admitted`]
/// into a [`crate::Generated`] and run it after the tables are gone.
pub unsafe fn admit(program: *const VibraProgram) -> Result<Admitted, Refusal> {
    let mut established = Established::default();
    for fact in ADMISSION_FACTS {
        // SAFETY: forwarded; the caller's contract is this function's.
        unsafe { established.check(fact, program) }?;
    }
    // SAFETY: every fact holds, the version with them, so `program` is the
    // address of a whole descriptor of this version.
    let entry = unsafe { (*program).entry };
    established.admitted(entry)
}

/// The facts a root shares with an entry, in the order of
/// [`ADMISSION_FACTS`]: every fact before the one of the record field.
#[cfg(feature = "harness")]
const SHARED_FACTS: [Fact; 7] = [
    Fact::Abi,
    Fact::Registry,
    Fact::Counts,
    Fact::Types,
    Fact::Implementations,
    Fact::Target,
    Fact::Origins,
];

/// Admits the object of a root: one whose record field holds a root record
/// where the object of a binary holds its launch record.
///
/// The facts a root shares with an entry are checked first, in their order,
/// and one that does not hold refuses the object as [`admit`] does, whichever
/// kind of object it is. `Ok(None)` says that they hold and that the record
/// field holds no root record. Such an object is admitted or refused as the
/// object of a binary, by [`admit`].
///
/// Once the record field holds a root record, of whatever version, the object
/// is a root's or is refused, and is never launched. The record is read at the
/// fact of the launch record. A root has no host and no startup, so its list
/// of host symbols is empty, which is the fact of the policy requirements. Its
/// entry function takes no operand and no environment and has no parameter
/// row, which is the fact of the entry's shape.
///
/// # Errors
///
/// The first fact that does not hold.
///
/// # Safety
///
/// As [`admit`].
#[cfg(feature = "harness")]
pub(crate) unsafe fn admit_root(
    program: *const VibraProgram,
) -> Result<Option<(Image, vibra_host::root_data::RootRecord)>, Refusal> {
    use vibra_host::root_data::{RootKind, decode_record, is_root_record};

    let mut established = Established::default();
    for fact in SHARED_FACTS {
        // SAFETY: forwarded; the caller's contract is that of `admit`.
        unsafe { established.check(fact, program) }?;
    }
    // SAFETY: the version holds, so `program` is the address of a whole
    // descriptor of this version.
    let program = unsafe { &*program };
    let what = "the root record";
    // SAFETY: the caller's contract covers every table of the descriptor.
    let read = unsafe { read(&program.launch_record, what, bound(MAX_RECORD_BYTES)) };
    let bytes = match read {
        Ok(bytes) if is_root_record(bytes) => bytes,
        _ => return Ok(None),
    };
    let record = decode_record(bytes).map_err(|field| {
        Refusal::LaunchRecord(Mismatch::new(
            what,
            format_args!("bytes whose {field} is rejected"),
            "a canonical root record",
        ))
    })?;
    if record.root == RootKind::Expression
        && let Some(op) = established.operations.iter().next()
    {
        return Err(Refusal::Policy(Mismatch::new(
            "the required host symbols",
            format_args!("`{}`", op.symbol()),
            "no symbol: a root has no host",
        )));
    }
    let shape = |found: &str, wanted: &str| {
        Err(Refusal::EntryShape(Mismatch::new(
            "the root", found, wanted,
        )))
    };
    if program.params.len != 0 {
        return Err(Refusal::EntryShape(Mismatch::new(
            "the entry's parameter table",
            format_args!("{} rows", program.params.len),
            "no row: a root takes no parameter",
        )));
    }
    // The entry of an expression root, and every test of a test table, is a
    // root function: one of the program, which takes nothing.
    let roots = match record.root {
        RootKind::Expression => vec![program.entry],
        RootKind::Test => record.tests.clone(),
    };
    for function in roots {
        match established.function(function) {
            Some(root) if root.params != 0 => {
                return shape(
                    "a function that takes operands",
                    "a function that takes none",
                );
            }
            Some(root) if root.env => {
                return shape(
                    "a function that takes an environment",
                    "a function that takes none",
                );
            }
            Some(_) => {}
            None => {
                return shape(
                    "a test the program does not have",
                    "a function of the program",
                );
            }
        }
    }
    Ok(Some((
        Image {
            functions: established.functions,
            entry: program.entry,
            globals: established.globals,
            constants: established.constants,
            origins: established.origins,
            types: established.types,
            implementations: established.implementations,
            operations: established.operations,
        },
        record,
    )))
}
