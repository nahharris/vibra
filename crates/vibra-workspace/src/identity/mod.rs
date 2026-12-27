//! Build identities of checked targets and declaration identities of local
//! units and their dependencies.
//!
//! A declaration identity exists exactly when every field of its record is decided: a
//! field computed from an input the checker recovered from is undecided,
//! and an error no field is computed from removes nothing
//! (`docs/spec/05-tooling.md`, "Claim and witness"). Each declaration's
//! claim and witness are therefore decided apart, beside any error
//! elsewhere.

pub mod build;
pub mod claim;
pub(crate) mod evidence;
pub mod witness;

use std::collections::BTreeMap;

use vibra_resolve::{Resolution, ResolveInput};
use vibra_types::CheckResult;

use crate::entry::EntryFacts;
use crate::snapshot::SourceSnapshot;

/// The identities of one declaration, each decided apart: an `Err` holds
/// the reason it has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationIdentities {
    /// The claim identity ([`claim::ClaimRecord::identity`]), or why the
    /// declaration has no claim: a field of it is not decided.
    pub claim: Result<String, String>,
    /// The witness identity ([`witness::Witnesses::witness`]): its recursive
    /// group's, or why the group has none.
    pub witness: Result<String, String>,
    /// The position of its recursive group in
    /// [`witness::Witnesses::groups`], when it is in one.
    pub group: Option<usize>,
}

impl DeclarationIdentities {
    /// The claim identity, when the declaration has a claim.
    #[must_use]
    pub fn claim(&self) -> Option<&str> {
        self.claim.as_deref().ok()
    }

    /// The witness identity, when the declaration has a witness.
    #[must_use]
    pub fn witness(&self) -> Option<&str> {
        self.witness.as_deref().ok()
    }
}

/// The identities of every declaration of a checked snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identities {
    /// Every declaration of the local units and of their dependencies, by
    /// declaration identity, with its claim and its witness or why it has
    /// none.
    pub declarations: BTreeMap<String, DeclarationIdentities>,
    /// The witnesses of every recursive group of the snapshot.
    pub witnesses: witness::Witnesses,
}

impl Identities {
    /// The claim identity of `declaration`, when it has a claim.
    #[must_use]
    pub fn claim(&self, declaration: &str) -> Option<&str> {
        self.declarations.get(declaration)?.claim()
    }

    /// The witness identity of `declaration`, when it has a witness.
    #[must_use]
    pub fn witness(&self, declaration: &str) -> Option<&str> {
        self.declarations.get(declaration)?.witness()
    }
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

/// The witnesses of `input` as `resolution` resolved it and `checked` checked
/// it, settled: a group with a member that is not sound has none.
///
/// # Errors
///
/// As [`witness::witnesses`].
fn settled_witnesses(
    input: &ResolveInput,
    resolution: &Resolution,
    checked: &CheckResult,
) -> Result<witness::Witnesses, witness::WitnessError> {
    let mut witnesses = witness::witnesses(input, resolution, checked.checked_edges())?;
    let facts = checked.facts();
    let spans = resolution
        .declarations()
        .iter()
        .map(|declaration| {
            (
                declaration.identity().as_str(),
                (declaration.source_id(), declaration.span()),
            )
        })
        .collect::<BTreeMap<_, _>>();
    witnesses.settle(|member| {
        let (source_id, span) = spans.get(member)?;
        (!facts.sound(source_id, *span)).then(|| {
            "the check found an error in it or in what it reads, so its body is not checked to the end".to_owned()
        })
    });
    Ok(witnesses)
}

/// The identities of every declaration of every unit of `snapshot`, local
/// and dependency, in identity order, as `resolution` resolved `input` and
/// the checker checked it: `check` is its result, `None` when nothing was
/// checked, `entries` the entry facts of the binary targets it covered, and
/// `covered` the names of those targets.
///
/// A declaration has a claim exactly when every field of it is decided
/// ([`claim::claim_of`]), and a witness exactly when its recursive group
/// has one: every member is sound, its names bound and its body checked to
/// the end with every choice made ([`vibra_types::Facts::sound`]), and
/// every group it depends on has a witness. The witnesses read the check's
/// edges, so the check runs first.
///
/// # Errors
///
/// [`IdentityError::Unchecked`] when `check` holds no check, and
/// [`IdentityError::Witness`] when the witnesses cannot be computed: a
/// workspace with a module that has no canonical text has no witness.
pub fn identities(
    snapshot: &SourceSnapshot,
    input: &ResolveInput,
    resolution: &Resolution,
    check: Option<&CheckResult>,
    entries: &[EntryFacts],
    covered: &[String],
) -> Result<Identities, IdentityError> {
    let checked = check.ok_or(IdentityError::Unchecked)?;
    let witnesses = settled_witnesses(input, resolution, checked)
        .map_err(IdentityError::Witness)?;
    let inputs = claim::ClaimInputs::new(snapshot, resolution, Some(checked), entries)
        .covering(covered);
    let mut declarations = BTreeMap::new();
    for declaration in resolution.declarations() {
        if !inputs.declares(declaration) {
            continue;
        }
        let identity = declaration.identity().as_str();
        let group = witnesses.group(identity);
        let witness = match (group, witnesses.witness(identity)) {
            (_, Some(witness)) => Ok(witness.to_owned()),
            (None, None) => Err("it is in no recursive group".to_owned()),
            (Some(_), None) => Err(witnesses
                .undecided(identity)
                .unwrap_or("its group has no witness")
                .to_owned()),
        };
        let claim = claim::claim_of(declaration, &inputs)
            .map(|record| record.identity())
            .map_err(|omission| omission.0);
        declarations.insert(
            identity.to_owned(),
            DeclarationIdentities {
                claim,
                witness,
                group,
            },
        );
    }
    Ok(Identities {
        declarations,
        witnesses,
    })
}
