// Research-only cache for successful standard-library parses in one process.
// Local sources always take the normal path. Keep the entire key and compare bytes.
if options.standard_library && crate::REUSE.load(std::sync::atomic::Ordering::Relaxed) {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex, OnceLock};
    type Cache = BTreeMap<String, (String, Arc<CstNode>)>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    if let Some(id) = source_id {
        let cache = CACHE.get_or_init(Default::default);
        if let Some((text, tree)) = cache.lock().unwrap().get(id)
            && text.as_bytes() == bytes
        {
            return Document {
                mode: DocumentMode::Source,
                source_id: Some(id.to_owned()),
                text: Some(text.clone()),
                root: Some(Arc::clone(tree)),
                diagnostics: Vec::new(),
                value: None,
            };
        }
        let parsed = uncached(source_id, bytes, options);
        if let (Some(text), Some(root)) = (&parsed.text, &parsed.root)
            && parsed.diagnostics.is_empty()
        {
            cache.lock().unwrap().insert(id.to_owned(), (text.clone(), Arc::clone(root)));
        }
        return parsed;
    }
}
uncached(source_id, bytes, options)
}

fn uncached(source_id: Option<&str>, bytes: &[u8], options: SourceOptions) -> Document {
