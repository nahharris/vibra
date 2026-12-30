//! The VIBON projection of a JSON document of the tool's domain.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs", and `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q30 and Q60: the
//! projection is a function of the JSON text alone, on the lexical domain
//! the tool's own documents use, and it refuses anything outside it.
//!
//! | JSON | VIBON |
//! | --- | --- |
//! | an object with at least one member, every key a non-empty identifier that is not a reserved word | a record |
//! | any other object, the empty object included | a dict from `Str`; `{}` is `[:]` |
//! | an array | a list |
//! | a string | a string |
//! | an integer with no fraction and no exponent, `0` to `9007199254740991` | its `u64` literal |
//! | the same, `-9007199254740991` to `-1` | its `i64` literal |
//! | `true`, `false` | the booleans |
//! | `null` | `@null` |
//!
//! The fields of a record and the entries of a dict are sorted by the UTF-8
//! bytes of their keys, so two serializations of one object project alike.
//! Any other number, an object that names one key twice, and text that is
//! not one JSON document are refused: the case is malformed and nothing is
//! compared. A projected result is compared with an expectation file as
//! decoded values ([`same_value`]), so the file's layout and comments do not
//! matter.
//!
//! Both the reader and the writer keep their own stack and every node in one
//! arena, so a deeply nested document costs no host stack.

use std::fmt;

use vibra_syntax::{canonical_string, is_identifier, is_reserved_word, parse_data};

/// The largest magnitude of an integer in the domain: `2^53 - 1`, the
/// integers a JSON reader represents exactly.
pub const SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// A JSON text outside the projection's domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionError {
    message: String,
}

impl ProjectionError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Why the text was refused.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "outside the projection's domain: {}",
            self.message
        )
    }
}

impl std::error::Error for ProjectionError {}

/// One JSON value; its children are indexes into the arena.
enum Node {
    Null,
    Bool(bool),
    Integer { negative: bool, magnitude: u64 },
    String(String),
    Array(Vec<usize>),
    Object(Vec<(String, usize)>),
}

/// A container being read.
enum Frame {
    Array(Vec<usize>),
    Object {
        members: Vec<(String, usize)>,
        key: String,
    },
}

/// What reading the start of a value gave.
enum Start {
    /// A complete value.
    Value(usize),
    /// A container was opened and its first element is next.
    Opened,
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    nodes: Vec<Node>,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), ProjectionError> {
        self.skip_space();
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.unexpected())
        }
    }

    fn unexpected(&self) -> ProjectionError {
        ProjectionError::new(format!("not a JSON document at byte {}", self.at))
    }

    fn push(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    fn word(&mut self, word: &str, node: Node) -> Result<Start, ProjectionError> {
        if self.text.get(self.at..self.at + word.len()) == Some(word) {
            self.at += word.len();
            Ok(Start::Value(self.push(node)))
        } else {
            Err(self.unexpected())
        }
    }

    fn start(&mut self, stack: &mut Vec<Frame>) -> Result<Start, ProjectionError> {
        self.skip_space();
        match self.peek() {
            Some(b'{') => {
                self.at += 1;
                self.skip_space();
                if self.peek() == Some(b'}') {
                    self.at += 1;
                    return Ok(Start::Value(self.push(Node::Object(Vec::new()))));
                }
                let key = self.key()?;
                stack.push(Frame::Object {
                    members: Vec::new(),
                    key,
                });
                Ok(Start::Opened)
            }
            Some(b'[') => {
                self.at += 1;
                self.skip_space();
                if self.peek() == Some(b']') {
                    self.at += 1;
                    return Ok(Start::Value(self.push(Node::Array(Vec::new()))));
                }
                stack.push(Frame::Array(Vec::new()));
                Ok(Start::Opened)
            }
            Some(b'"') => {
                let text = self.string()?;
                Ok(Start::Value(self.push(Node::String(text))))
            }
            Some(b't') => self.word("true", Node::Bool(true)),
            Some(b'f') => self.word("false", Node::Bool(false)),
            Some(b'n') => self.word("null", Node::Null),
            Some(b'-' | b'0'..=b'9') => {
                let node = self.number()?;
                Ok(Start::Value(self.push(node)))
            }
            _ => Err(self.unexpected()),
        }
    }

    /// A member's key and its colon.
    fn key(&mut self) -> Result<String, ProjectionError> {
        self.skip_space();
        if self.peek() != Some(b'"') {
            return Err(self.unexpected());
        }
        let key = self.string()?;
        self.expect(b':')?;
        Ok(key)
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - from
    }

    fn number(&mut self) -> Result<Node, ProjectionError> {
        let from = self.at;
        let negative = self.peek() == Some(b'-');
        if negative {
            self.at += 1;
        }
        let integer_from = self.at;
        let count = self.digits();
        let integer = self.text.get(integer_from..self.at).unwrap_or("");
        if count == 0 || (count > 1 && integer.starts_with('0')) {
            return Err(self.unexpected());
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            let spelled = self.text.get(from..).unwrap_or("");
            let end = spelled
                .find(|character: char| {
                    !matches!(character, '0'..='9' | '.' | 'e' | 'E' | '+' | '-')
                })
                .unwrap_or(spelled.len());
            return Err(ProjectionError::new(format!(
                "`{}` has a fraction or an exponent",
                spelled.get(..end).unwrap_or(spelled)
            )));
        }
        let magnitude = integer
            .parse::<u64>()
            .ok()
            .filter(|magnitude| *magnitude <= SAFE_INTEGER)
            .ok_or_else(|| {
                ProjectionError::new(format!(
                    "`{}` is beyond the integers from -{SAFE_INTEGER} to {SAFE_INTEGER}",
                    self.text.get(from..self.at).unwrap_or("")
                ))
            })?;
        Ok(Node::Integer {
            negative: negative && magnitude != 0,
            magnitude,
        })
    }

    fn hex4(&mut self) -> Result<u32, ProjectionError> {
        let digits = self
            .text
            .get(self.at..self.at + 4)
            .ok_or_else(|| self.unexpected())?;
        let value = u32::from_str_radix(digits, 16).map_err(|_| self.unexpected())?;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(self.unexpected());
        }
        self.at += 4;
        Ok(value)
    }

    /// A string, its opening quote next.
    fn string(&mut self) -> Result<String, ProjectionError> {
        self.at += 1;
        let mut decoded = String::new();
        let mut run = self.at;
        loop {
            match self.peek() {
                None => return Err(self.unexpected()),
                Some(b'"') => {
                    decoded.push_str(self.text.get(run..self.at).unwrap_or(""));
                    self.at += 1;
                    return Ok(decoded);
                }
                Some(byte) if byte < 0x20 => return Err(self.unexpected()),
                Some(b'\\') => {
                    decoded.push_str(self.text.get(run..self.at).unwrap_or(""));
                    self.at += 1;
                    let escape = self.peek().ok_or_else(|| self.unexpected())?;
                    self.at += 1;
                    match escape {
                        b'"' => decoded.push('"'),
                        b'\\' => decoded.push('\\'),
                        b'/' => decoded.push('/'),
                        b'b' => decoded.push('\u{8}'),
                        b'f' => decoded.push('\u{c}'),
                        b'n' => decoded.push('\n'),
                        b'r' => decoded.push('\r'),
                        b't' => decoded.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let scalar = if (0xD800..0xDC00).contains(&first) {
                                if self.text.get(self.at..self.at + 2) != Some("\\u") {
                                    return Err(self.unexpected());
                                }
                                self.at += 2;
                                let second = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&second) {
                                    return Err(self.unexpected());
                                }
                                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                            } else {
                                first
                            };
                            decoded.push(
                                char::from_u32(scalar)
                                    .ok_or_else(|| self.unexpected())?,
                            );
                        }
                        _ => return Err(self.unexpected()),
                    }
                    run = self.at;
                }
                Some(_) => self.at += 1,
            }
        }
    }

    /// Reads the whole text as one document and returns the root's index.
    fn document(&mut self) -> Result<usize, ProjectionError> {
        let mut stack = Vec::new();
        loop {
            let Start::Value(mut value) = self.start(&mut stack)? else {
                continue;
            };
            loop {
                let Some(frame) = stack.last_mut() else {
                    self.skip_space();
                    if self.at != self.text.len() {
                        return Err(self.unexpected());
                    }
                    return Ok(value);
                };
                self.skip_space();
                let next = self.peek();
                self.at += 1;
                match (frame, next) {
                    (Frame::Array(items), Some(b',')) => {
                        items.push(value);
                        break;
                    }
                    (Frame::Object { members, key }, Some(b',')) => {
                        members.push((std::mem::take(key), value));
                        *key = self.key()?;
                        break;
                    }
                    (Frame::Array(items), Some(b']')) => {
                        items.push(value);
                        let items = std::mem::take(items);
                        stack.pop();
                        value = self.push(Node::Array(items));
                    }
                    (Frame::Object { members, key }, Some(b'}')) => {
                        members.push((std::mem::take(key), value));
                        let members = std::mem::take(members);
                        stack.pop();
                        value = self.push(Node::Object(members));
                    }
                    _ => {
                        self.at -= 1;
                        return Err(self.unexpected());
                    }
                }
            }
        }
    }
}

/// What the writer does next.
enum Task {
    Node(usize),
    Text(String),
}

/// The VIBON text of the JSON document `json`, as the table of this module
/// gives it.
///
/// # Errors
///
/// [`ProjectionError`] for text that is not one JSON document, a number
/// outside the domain, or an object that names one key twice.
pub fn to_vibon(json: &str) -> Result<String, ProjectionError> {
    let mut reader = Reader {
        text: json,
        at: 0,
        nodes: Vec::new(),
    };
    let root = reader.document()?;
    let nodes = reader.nodes;
    let mut written = String::new();
    let mut tasks = vec![Task::Node(root)];
    while let Some(task) = tasks.pop() {
        let index = match task {
            Task::Text(text) => {
                written.push_str(&text);
                continue;
            }
            Task::Node(index) => index,
        };
        let node = nodes
            .get(index)
            .ok_or_else(|| ProjectionError::new("a value the reader did not keep"))?;
        match node {
            Node::Null => written.push_str("@null"),
            Node::Bool(value) => {
                written.push_str(if *value { "true" } else { "false" })
            }
            Node::Integer {
                negative: true,
                magnitude,
            } => written.push_str(&format!("-{magnitude}i64")),
            Node::Integer { magnitude, .. } => {
                written.push_str(&format!("{magnitude}u64"));
            }
            Node::String(text) => written.push_str(&canonical_string(text)),
            Node::Array(items) => {
                let mut pending = vec![Task::Text("]".to_owned())];
                for (position, item) in items.iter().enumerate().rev() {
                    pending.push(Task::Node(*item));
                    if position > 0 {
                        pending.push(Task::Text(" ".to_owned()));
                    }
                }
                pending.push(Task::Text("[".to_owned()));
                tasks.extend(pending);
            }
            Node::Object(members) => {
                let mut sorted = members.iter().collect::<Vec<_>>();
                sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
                if let Some(pair) = sorted.windows(2).find(|pair| {
                    pair.first().map(|member| &member.0)
                        == pair.get(1).map(|member| &member.0)
                }) {
                    let key = pair.first().map_or("", |member| member.0.as_str());
                    return Err(ProjectionError::new(format!(
                        "an object names the key `{key}` twice"
                    )));
                }
                let record = !sorted.is_empty()
                    && sorted
                        .iter()
                        .all(|(key, _)| is_identifier(key) && !is_reserved_word(key));
                if sorted.is_empty() {
                    written.push_str("[=]");
                    continue;
                }
                let (open, close) = if record { ("{", "}") } else { ("[", "]") };
                let mut pending = vec![Task::Text(close.to_owned())];
                for (position, (key, value)) in sorted.iter().enumerate().rev() {
                    pending.push(Task::Node(*value));
                    let spelled = if record {
                        (*key).clone()
                    } else {
                        canonical_string(key)
                    };
                    pending.push(Task::Text(format!("{spelled} = ")));
                    if position > 0 {
                        pending.push(Task::Text(" ".to_owned()));
                    }
                }
                pending.push(Task::Text(open.to_owned()));
                tasks.extend(pending);
            }
        }
    }
    Ok(written)
}

/// Whether the projection of `json` and the VIBON expectation `expectation`,
/// the file `path`, are one decoded value.
///
/// # Errors
///
/// [`ProjectionError`] when `json` is outside the domain, or when the
/// expectation is not one VIBON document: either way the case is malformed
/// and nothing is compared.
pub fn same_value(
    path: &str,
    expectation: &[u8],
    json: &str,
) -> Result<bool, ProjectionError> {
    let projected = to_vibon(json)?;
    let expected = parse_data(Some(path), expectation);
    let expected = expected.value().ok_or_else(|| {
        ProjectionError::new(format!(
            "the expectation `{path}` is not a VIBON document"
        ))
    })?;
    let observed = parse_data(None, projected.as_bytes());
    let observed = observed.value().ok_or_else(|| {
        ProjectionError::new("the projection is not a VIBON document")
    })?;
    Ok(expected.decoded_eq(observed))
}
