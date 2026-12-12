//! The syntax card of `vibra reference card` (Q38).
//!
//! The card is Markdown rendered from [`TEMPLATE`], whose every list comes
//! from data, never from the template: the reader's tables as the `grammar`
//! document states them ([`data::grammar`], decoded under its schema), the
//! prelude names, and the modules of the standard library's manifest. Each
//! code block of the card is the source of a checked example
//! ([`super::examples`]) that the engine accepts. So nothing the card says
//! about the grammar can differ from the reader.
//!
//! A placeholder of the template is `{{name}}` or `{{name:argument}}`:
//!
//! - `{{list:L}}`, the list `L` of [`Lists`] as backticked items separated
//!   by commas, where `L` is `reservedWords`, `sections`, `expressionWords`,
//!   `typeHeads`, `prelude`, or `modules`;
//! - `{{constructs}}`, each opener with its typed closer, as `fn ... endfn`;
//! - `{{admissibleSections}}`, a table of each declaration kind with the
//!   sections it admits;
//! - `{{tagSets}}`, a table of each section whose operand is a tag with its
//!   closed tag set;
//! - `{{example:P}}`, a `vibra` code block holding the source of the
//!   accepted example at path `P`, each fence alone on its line.
//!
//! Any other placeholder, an unclosed one, or an example that is not
//! registered as accepted is a defect of the toolchain.

use vibra_workspace::{PRELUDE, TypedNode, decode, load_stdlib};

use super::data::{self, Defect};
use super::examples::{self, Example, Verdict};

/// The template of the card, embedded in the toolchain.
pub const TEMPLATE: &str = include_str!("card-template.md");

/// Every list the card renders, each as its source holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lists {
    /// Every reserved word.
    pub reserved_words: Vec<String>,
    /// Each opener keyword with its typed closer.
    pub constructs: Vec<(String, String)>,
    /// The section keywords, in canonical order.
    pub sections: Vec<String>,
    /// Each declaration kind with the sections it admits.
    pub admissible_sections: Vec<(String, Vec<String>)>,
    /// Each section whose operand is a tag, with its closed tag set.
    pub tag_sets: Vec<(String, Vec<String>)>,
    /// The reserved type heads.
    pub type_heads: Vec<String>,
    /// The reserved words that are ordinary tokens of an expression.
    pub expression_words: Vec<String>,
    /// The names a program uses without an import.
    pub prelude: Vec<String>,
    /// The module paths of the standard library, in manifest order.
    pub modules: Vec<String>,
}

impl Lists {
    /// The lists of the toolchain: the `grammar` document, the prelude, and
    /// the embedded manifest's modules.
    ///
    /// # Errors
    ///
    /// The `grammar` document cannot be produced or read back, or the
    /// embedded standard library does not load.
    pub fn current() -> Result<Self, Defect> {
        let library = load_stdlib()
            .map_err(|error| Defect::new(format!("the standard library: {error}")))?;
        Self::read(
            &data::grammar()?,
            PRELUDE.iter().map(|name| (*name).to_owned()).collect(),
            library
                .modules()
                .iter()
                .map(|module| module.path().to_owned())
                .collect(),
        )
    }

    /// The lists of the `grammar` document `grammar`, with `prelude` and
    /// `modules`.
    ///
    /// # Errors
    ///
    /// `grammar` is not a `@referenceGrammar.v2` document.
    pub fn read(
        grammar: &str,
        prelude: Vec<String>,
        modules: Vec<String>,
    ) -> Result<Self, Defect> {
        let (document, _) =
            decode(&data::grammar_schema(), None, grammar.as_bytes()).into_parts();
        let document = document.ok_or_else(|| {
            Defect::new(format!(
                "the card reads no `{}` document",
                data::GRAMMAR_FORMAT
            ))
        })?;
        let root = document.root();
        Ok(Self {
            reserved_words: strings(root, "reservedWords")?,
            constructs: records(root, "constructs", "opener", "closer", |node| {
                text(node).map(str::to_owned)
            })?,
            sections: strings(root, "sections")?,
            admissible_sections: records(
                root,
                "admissibleSections",
                "kind",
                "sections",
                |node| node_strings(node, text),
            )?,
            tag_sets: records(root, "tagSets", "section", "tags", |node| {
                node_strings(node, TypedNode::as_atom)
            })?,
            type_heads: strings(root, "typeHeads")?,
            expression_words: strings(root, "expressionWords")?,
            prelude,
            modules,
        })
    }

    /// The list named `name` in a `{{list:name}}` placeholder.
    fn named(&self, name: &str) -> Option<&[String]> {
        match name {
            "reservedWords" => Some(&self.reserved_words),
            "sections" => Some(&self.sections),
            "expressionWords" => Some(&self.expression_words),
            "typeHeads" => Some(&self.type_heads),
            "prelude" => Some(&self.prelude),
            "modules" => Some(&self.modules),
            _ => None,
        }
    }
}

/// The card of the toolchain: [`TEMPLATE`] rendered with [`Lists::current`]
/// and the registered examples.
///
/// # Errors
///
/// A defect of the toolchain's data or of the template ([`render`]).
pub fn card() -> Result<String, Defect> {
    render(TEMPLATE, &Lists::current()?, &examples::registered()?)
}

/// `template` with every placeholder replaced from `lists` and `examples`.
///
/// # Errors
///
/// A placeholder is unclosed, unknown, or names an example that `examples`
/// does not register as accepted.
pub fn render(
    template: &str,
    lists: &Lists,
    examples: &[Example<'_>],
) -> Result<String, Defect> {
    let mut out = String::with_capacity(template.len() * 2);
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(rest.get(..start).unwrap_or_default());
        let after = rest.get(start + 2..).unwrap_or_default();
        let end = after.find("}}").ok_or_else(|| {
            Defect::new("the card template has an unclosed placeholder")
        })?;
        let placeholder = after.get(..end).unwrap_or_default();
        out.push_str(&expand(placeholder, lists, examples)?);
        rest = after.get(end + 2..).unwrap_or_default();
    }
    out.push_str(rest);
    Ok(out)
}

/// The text of the placeholder `{{placeholder}}`.
fn expand(
    placeholder: &str,
    lists: &Lists,
    examples: &[Example<'_>],
) -> Result<String, Defect> {
    let unknown =
        || Defect::new(format!("the card template names `{{{{{placeholder}}}}}`"));
    match placeholder.split_once(':') {
        Some(("list", name)) => lists.named(name).map(items_line).ok_or_else(unknown),
        Some(("example", path)) => examples
            .iter()
            .find(|example| {
                example.path == path && example.verdict == Verdict::Accepted
            })
            .map(|example| code_block(example.source))
            .ok_or_else(|| {
                Defect::new(format!(
                    "the card shows `{path}`, which is no accepted example"
                ))
            }),
        Some(_) => Err(unknown()),
        None => match placeholder {
            "constructs" => Ok(items_line(
                &lists
                    .constructs
                    .iter()
                    .map(|(opener, closer)| format!("{opener} ... {closer}"))
                    .collect::<Vec<_>>(),
            )),
            "admissibleSections" => Ok(table(
                ("Declaration", "Sections"),
                &lists.admissible_sections,
            )),
            "tagSets" => Ok(table(("Section", "Tags"), &lists.tag_sets)),
            _ => Err(unknown()),
        },
    }
}

/// The `vibra` code block of `source`: the opening fence, the source, and the
/// closing fence. Each fence stands alone on its line whatever `source` ends
/// with: a source with no final line break gets one before the closing fence.
fn code_block(source: &str) -> String {
    let line_break = if source.ends_with('\n') { "" } else { "\n" };
    format!("```vibra\n{source}{line_break}```")
}

/// `items` as backticked items separated by `, `; `none` for no item.
fn items_line<S: AsRef<str>>(items: &[S]) -> String {
    if items.is_empty() {
        return "none".to_owned();
    }
    items
        .iter()
        .map(|item| format!("`{}`", item.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A two-column Markdown table of `rows` under `header`, one row per entry.
fn table(header: (&str, &str), rows: &[(String, Vec<String>)]) -> String {
    let mut out = format!("| {} | {} |\n| --- | --- |", header.0, header.1);
    for (key, items) in rows {
        out.push_str(&format!("\n| `{key}` | {} |", items_line(items)));
    }
    out
}

/// The string `node` holds.
fn text(node: &TypedNode) -> Option<&str> {
    node.as_str()
}

/// The items of the list `node`, each read by `item`.
fn node_strings(
    node: &TypedNode,
    item: fn(&TypedNode) -> Option<&str>,
) -> Option<Vec<String>> {
    node.as_list()?
        .iter()
        .map(|element| item(element).map(str::to_owned))
        .collect()
}

/// The list of strings in the field `name` of `root`.
fn strings(root: &TypedNode, name: &str) -> Result<Vec<String>, Defect> {
    root.get(name)
        .and_then(|node| node_strings(node, text))
        .ok_or_else(|| missing(name))
}

/// The list of records in the field `name` of `root`, each read as its
/// string `key` and its `value` read by `read`.
fn records<T>(
    root: &TypedNode,
    name: &str,
    key: &str,
    value: &str,
    read: impl Fn(&TypedNode) -> Option<T>,
) -> Result<Vec<(String, T)>, Defect> {
    root.get(name)
        .and_then(TypedNode::as_list)
        .ok_or_else(|| missing(name))?
        .iter()
        .map(|record| {
            let key = record.get(key).and_then(TypedNode::as_str)?.to_owned();
            Some((key, read(record.get(value)?)?))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| missing(name))
}

/// The defect of a `grammar` field the card cannot read.
fn missing(name: &str) -> Defect {
    Defect::new(format!(
        "the card cannot read `{name}` of the grammar document"
    ))
}
