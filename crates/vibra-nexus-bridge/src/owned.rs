//! A descriptor as data, for a reader of an emitted object. The crates that
//! emit one hold no `unsafe`, and [`admit`] takes a descriptor whose addresses
//! are memory of the process, so this module gives the addresses to what such
//! a reader read and asks the one admission.

use crate::abi::{
    NexusContext, STATUS_WAIT, VibraConstant, VibraFunction, VibraImplementation,
    VibraParam, VibraProgram, VibraTable, VibraType,
};
use crate::admission::{Admitted, Refusal, admit};

/// The contents of a descriptor, every table of them owned. For tests of
/// emitted objects only: it has no step function of the program.
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct OwnedProgram {
    /// The fields that are no table. [`Self::admit`] reads no table of it.
    pub head: VibraProgram,
    /// The functions. Only whether a row has a step is read of its step.
    pub functions: Vec<VibraFunction>,
    /// The initializers of the module values.
    pub globals: Vec<u32>,
    /// The constants, each with its data in place of its table.
    pub constants: Vec<(VibraConstant, Vec<u8>)>,
    /// The host registry symbols.
    pub symbols: Vec<Vec<u8>>,
    /// The target triple.
    pub triple: Vec<u8>,
    /// The CPU baseline.
    pub baseline: Vec<u8>,
    /// The digest of the origin table.
    pub origins_digest: Vec<u8>,
    /// The origin table.
    pub origins: Vec<u8>,
    /// The launch record.
    pub launch_record: Vec<u8>,
    /// The entry's parameters, each with its leaf in place of its table.
    pub params: Vec<(VibraParam, Vec<u8>)>,
    /// The nodes of the type table.
    pub types: Vec<VibraType>,
    /// The component lists of the nodes, end to end.
    pub type_components: Vec<u32>,
    /// The rows of the implementation table.
    pub implementations: Vec<VibraImplementation>,
    /// The words of the rows, end to end.
    pub implementation_words: Vec<u32>,
}

/// The step of every function of an admitted [`OwnedProgram`]: it does
/// nothing and answers the reserved status, which stops the program as a
/// defect.
extern "C" fn inert(_ctx: *mut NexusContext, _resume: u32) -> u32 {
    STATUS_WAIT
}

impl OwnedProgram {
    /// [`admit`]s the descriptor. Each step of an admitted program is one that
    /// runs nothing.
    ///
    /// # Errors
    ///
    /// As [`admit`].
    pub fn admit(&self) -> Result<Admitted, Refusal> {
        let functions = self
            .functions
            .iter()
            .map(|row| VibraFunction {
                step: row.step.and(Some(inert)),
                ..*row
            })
            .collect::<Vec<_>>();
        let constants = self
            .constants
            .iter()
            .map(|(row, data)| VibraConstant {
                data: VibraTable::new(data),
                ..*row
            })
            .collect::<Vec<_>>();
        let symbols = self
            .symbols
            .iter()
            .map(|symbol| VibraTable::new(symbol))
            .collect::<Vec<_>>();
        let params = self
            .params
            .iter()
            .map(|(row, leaf)| VibraParam {
                leaf: VibraTable::new(leaf),
                ..*row
            })
            .collect::<Vec<_>>();
        let program = VibraProgram {
            functions: VibraTable::new(&functions),
            globals: VibraTable::new(&self.globals),
            constants: VibraTable::new(&constants),
            symbols: VibraTable::new(&symbols),
            triple: VibraTable::new(&self.triple),
            baseline: VibraTable::new(&self.baseline),
            origins_digest: VibraTable::new(&self.origins_digest),
            origins: VibraTable::new(&self.origins),
            launch_record: VibraTable::new(&self.launch_record),
            params: VibraTable::new(&params),
            types: VibraTable::new(&self.types),
            type_components: VibraTable::new(&self.type_components),
            implementations: VibraTable::new(&self.implementations),
            implementation_words: VibraTable::new(&self.implementation_words),
            ..self.head
        };
        // SAFETY: every table of `program`, and every string a row of one
        // addresses, is made above from a slice of `self` or of a local that
        // lives to the end of this function, and none is mutated. The step of
        // every function is `inert`, which touches no memory.
        unsafe { admit(&program) }
    }
}
