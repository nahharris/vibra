// Research only. Called after byte, nesting, structure and row preflight.
// Reject anything outside the common ASCII subset to the complete reader.
fn common_origins(bytes: &[u8]) -> Option<Vec<SourceOrigin>> {
    let mut body = std::str::from_utf8(bytes)
        .ok()?
        .strip_prefix("{format: @originTable.v1 origins: [")?
        .strip_suffix("]}")?;
    let mut rows = Vec::new();
    while !body.is_empty() {
        if !rows.is_empty() {
            body = body.strip_prefix(' ')?;
        }
        let (source, tail) = body
            .strip_prefix("{sourceId: \"")?
            .split_once("\" start: ")?;
        if source.is_empty()
            || !source
                .bytes()
                .all(|c| c.is_ascii_graphic() && c != b'"' && c != b'\\')
        {
            return None;
        }
        let (start, tail) = tail.split_once("u64 end: ")?;
        let (end, rest) = tail.split_once("u64}")?;
        let start = start.parse::<usize>().ok()?;
        let end = end.parse::<usize>().ok()?;
        if start > end {
            return None;
        }
        rows.push(SourceOrigin::new(source, ByteSpan::new(start, end)));
        body = rest;
    }
    (encode_origins(&rows).as_bytes() == bytes).then_some(rows)
}
