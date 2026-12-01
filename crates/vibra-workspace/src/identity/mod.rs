//! Declaration identities: the claim and the witness of every declaration
//! of the local units and of their dependencies. Steps 08 and 13 fill it.

pub mod claim;
pub mod witness;

use std::collections::BTreeMap;

use vibra_diagnostics::Diagnostic;
use vibra_resolve::{Resolution, ResolveInput};
use vibra_types::CheckResult;

use crate::entry::EntryFacts;
use crate::snapshot::SourceSnapshot;

/// The identities of one declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationIdentities {
    /// The claim identity ([`claim::ClaimRecord::identity`]).
    pub claim: String,
    /// The witness identity ([`witness::Witnesses::witness`]): its recursive
    /// group's.
    pub witness: String,
    /// The position of its recursive group in
    /// [`witness::Witnesses::groups`].
    pub group: usize,
}

/// The identities of every declaration of a checked snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identities {
    /// Every declaration of the local units and of their dependencies that
    /// has a claim, by declaration identity.
    pub declarations: BTreeMap<String, DeclarationIdentities>,
    /// Every other declaration of those units, by declaration identity, with
    /// the reason it has no claim: an unknown signature is not a public
    /// contract.
    pub omitted: BTreeMap<String, String>,
    /// The witnesses of every recursive group of the snapshot.
    pub witnesses: witness::Witnesses,
}

/// Why no identity of a snapshot could be computed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityError {
    /// The check did not run: the snapshot reached a limit, the pin was
    /// refused, or the standard library did not load.
    Unchecked,
    /// The witnesses could not be computed.
    Witness(witness::WitnessError),
}

impl std::fmt::Display for IdentityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unchecked => formatter.write_str("the snapshot was not checked"),
            Self::Witness(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for IdentityError {}

/// The identities of every declaration of every unit of `snapshot`, local
/// and dependency, in identity order, as `resolution` resolved `input` and
/// the checker checked it: `check` is its result, `None` when nothing was
/// checked, `entries` the entry facts of the binary targets it covered, and
/// `diagnostics` every diagnostic of the check
/// ([`crate::WorkspaceCheck::diagnostics`]). A declaration the check
/// reported an error in, or
/// whose claim needs a fact the check did not establish, has no claim:
/// [`Identities::omitted`] says why. The witnesses read the check's edges,
/// so the check runs first.
///
/// # Errors
///
/// [`IdentityError::Unchecked`] when `check` holds no check, and
/// [`IdentityError::Witness`] when the witnesses cannot be computed.
pub fn identities(
    snapshot: &SourceSnapshot,
    input: &ResolveInput,
    resolution: &Resolution,
    check: Option<&CheckResult>,
    entries: &[EntryFacts],
    diagnostics: &[Diagnostic],
) -> Result<Identities, IdentityError> {
    let checked = check.ok_or(IdentityError::Unchecked)?;
    let witnesses = witness::witnesses(input, resolution, checked.checked_edges())
        .map_err(IdentityError::Witness)?;
    let inputs = claim::ClaimInputs::new(snapshot, resolution, Some(checked), entries);
    let mut identities = Identities {
        declarations: BTreeMap::new(),
        omitted: BTreeMap::new(),
        witnesses,
    };
    for declaration in resolution.declarations() {
        if !inputs.declares(declaration) {
            continue;
        }
        let identity = declaration.identity().as_str().to_owned();
        let span = declaration.span();
        let faulty = diagnostics.iter().any(|diagnostic| {
            diagnostic.is_error()
                && diagnostic.source_id() == Some(declaration.source_id())
                && span.start() <= diagnostic.primary_span().start()
                && diagnostic.primary_span().end() <= span.end()
        });
        if faulty {
            identities
                .omitted
                .insert(identity, "the check reported an error in it".to_owned());
            continue;
        }
        let (Some(witness), Some(group)) = (
            identities.witnesses.witness(&identity).map(str::to_owned),
            identities.witnesses.group(&identity),
        ) else {
            identities
                .omitted
                .insert(identity, "it is in no recursive group".to_owned());
            continue;
        };
        match claim::claim_of(declaration, &inputs) {
            Ok(record) => {
                identities.declarations.insert(
                    identity,
                    DeclarationIdentities {
                        claim: record.identity(),
                        witness,
                        group,
                    },
                );
            }
            Err(omission) => {
                identities.omitted.insert(identity, omission.0);
            }
        }
    }
    Ok(identities)
}
