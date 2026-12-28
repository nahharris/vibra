        // Restrict the extra split to interfaces with no positional arguments
        // whose receivers are all declared types. Preserve the two conversions
        // as one ordered candidate sequence and never split that sequence.
        let bucket = std::env::var_os("PROBE_BUCKET").is_some();
        let mut mixed = std::collections::BTreeSet::new();
        let mut rows = std::collections::BTreeMap::new();
        let group = |id| if Some(id) == try_from { from.unwrap_or(id) } else { id };
        if bucket {
            for row in &self.impls {
                if !row.arguments.is_empty() || !matches!(row.receiver, Type::Declared(..))
                    || [from, try_from].contains(&Some(row.interface))
                {
                    mixed.insert(group(row.interface));
                }
            }
        }
        let mut candidates = 0_u64;
        let mut unifications = 0_u64;
        let mut faults = Vec::new();
        for later in 0..self.impls.len() {
            let Some(late) = self.impls.get(later) else {
                continue;
            };
            let key = if bucket {
                let g = group(late.interface);
                let receiver = match &late.receiver {
                    Type::Declared(id, _) if !mixed.contains(&g) => Some(id.clone()),
                    _ => None,
                };
                Some((g, receiver))
            } else { None };
            let prior = rows.entry(key).or_insert_with(Vec::<usize>::new);
            prior.push(later);
            for &earlier in &prior[..prior.len()-1] {
                candidates += 1;
