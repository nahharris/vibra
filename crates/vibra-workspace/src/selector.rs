//! A test selector: the atom `@tests.math."adds one"` that names one test,
//! read and printed in one place.
//!
//! `docs/spec/05-tooling.md`, "Tests and selection", is the authority: a
//! selector is one atom, its parts before the last are words and the first
//! is `tests`, and its last part is the test's name as a string. The runner
//! selects with it, and an approval's `selection` holds it.

use std::fmt;

use vibra_diagnostics::ByteSpan;
use vibra_syntax::source::{Atom, AtomPart};
use vibra_syntax::{CstNode, canonical_string, parse_data};
/// The first part of every selector: the word of the `@tests` unit.
const TESTS_WORD: &str = "tests";

/// One selected test, the atom `@tests.math."adds one"`: the test module's
/// atom followed by the test's name as a string part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestSelector {
    module: String,
    name: String,
}

impl TestSelector {
    /// Reads a selector: the whole text is one atom, read by the reader's
    /// own atom grammar, whose parts before the last are words, the first
    /// `tests`, and whose last part is a string. Any spelling of that atom
    /// is the selector, so `@tests.math."\u{61}dds"` is
    /// `@tests.math."adds"`.
    ///
    /// # Errors
    ///
    /// The text is no such atom: invalid input.
    pub fn parse(text: &str) -> Result<Self, InvalidSelection> {
        let malformed = || InvalidSelection::Malformed(text.to_owned());
        let document = parse_data(None, text.as_bytes());
        if !document.diagnostics().is_empty() {
            return Err(malformed());
        }
        let whole = ByteSpan::new(0, text.len());
        let atom = match document.root().map(CstNode::children) {
            Some([node]) if node.span() == whole => Atom::of(node, text),
            _ => None,
        }
        .ok_or_else(malformed)?;
        let mut parts = atom.parts();
        let Some(AtomPart::Text(name)) = parts.pop() else {
            return Err(malformed());
        };
        let words = parts
            .iter()
            .map(|part| match part {
                AtomPart::Word(word) => Some(*word),
                AtomPart::Text(_) | AtomPart::Value(_) => None,
            })
            .collect::<Option<Vec<_>>>()
            .filter(|words| words.first() == Some(&TESTS_WORD))
            .ok_or_else(malformed)?;
        Ok(Self {
            module: format!("@{}", words.join(".")),
            name,
        })
    }

    /// The selector of the test `name` of the test module `module`, an atom
    /// such as `@tests.math`: a test the runner discovered.
    pub(crate) const fn new(module: String, name: String) -> Self {
        Self { module, name }
    }

    /// The test module's atom, such as `@tests.math`.
    #[must_use]
    pub fn module(&self) -> &str {
        &self.module
    }

    /// The decoded test name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// The selector's canonical text: the module's words, `.`, and the name as
/// its canonical string literal, which is the atom's one canonical text, so
/// [`TestSelector::parse`] reads it back as the same selector.
impl fmt::Display for TestSelector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}.{}",
            self.module,
            canonical_string(&self.name)
        )
    }
}

/// A selection that is invalid input: it has no diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvalidSelection {
    /// The selector is not well formed.
    Malformed(String),
    /// The selector names no test module, or no test of its module.
    Unknown(String),
}

impl fmt::Display for InvalidSelection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(text) => {
                write!(formatter, "`{text}` is not a test selector")
            }
            Self::Unknown(text) => write!(formatter, "`{text}` names no test"),
        }
    }
}

impl std::error::Error for InvalidSelection {}
