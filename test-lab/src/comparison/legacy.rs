//! Baseline copied from user-provided Selio source (match_rank and natural_cmp).
pub fn match_rank(query: &str, candidate: &str, case_sensitive: bool) -> Option<u8> {
    let rank = query.split_whitespace().try_fold(0, |rank, term| {
        single_rank(term, candidate, case_sensitive).map(|next| rank.max(next))
    })?;
    if query.split_whitespace().count() < 2 { return Some(rank); }
    let terms: Vec<String> = query.split_whitespace().map(|t| if case_sensitive { t.to_owned() } else { t.to_lowercase() }).collect();
    let folded = if case_sensitive { candidate.to_owned() } else { candidate.to_lowercase() };
    let leaf = folded.rsplit(['/', '\\']).next().unwrap_or(&folded);
    // Longest terms first: prefer separate occurrences rather than reusing a prefix.
    let mut terms = terms;
    terms.sort_by_key(|t| (std::cmp::Reverse(t.len()), t.clone()));
    let mut used = Vec::<std::ops::Range<usize>>::new();
    for term in &terms {
        if let Some(start) = folded.char_indices().map(|(i, _)| i).find(|&i| folded[i..].starts_with(term) && used.iter().all(|r| i + term.len() <= r.start || i >= r.end)) {
            used.push(start..start + term.len());
        } else { return Some(rank + 8); }
    }
    Some(rank + if terms.iter().any(|t| leaf.contains(t)) { 0 } else { 4 })
}

fn single_rank(query: &str, candidate: &str, case_sensitive: bool) -> Option<u8> {
    let (query, candidate) = if case_sensitive {
        (query.to_owned(), candidate.to_owned())
    } else {
        (query.to_lowercase(), candidate.to_lowercase())
    };
    if query.is_empty() || candidate == query {
        return Some(0);
    }
    if candidate.starts_with(&query) {
        return Some(1);
    }
    let mut found = false;
    for (index, _) in candidate.char_indices().filter(|(index, _)| candidate[*index..].starts_with(&query)) {
        found = true;
        if candidate[..index].chars().next_back().is_some_and(|c| !c.is_alphanumeric()) {
            return Some(2);
        }
    }
    found.then_some(3)
}

pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut x, mut y) = (a.as_bytes(), b.as_bytes());
    while !x.is_empty() && !y.is_empty() {
        let order = if x[0].is_ascii_digit() && y[0].is_ascii_digit() {
            let nx = x.iter().take_while(|c| c.is_ascii_digit()).count();
            let ny = y.iter().take_while(|c| c.is_ascii_digit()).count();
            let dx = &x[..nx];
            let dy = &y[..ny];
            let dx = &dx[dx.iter().take_while(|&&c| c == b'0').count()..];
            let dy = &dy[dy.iter().take_while(|&&c| c == b'0').count()..];
            x = &x[nx..];
            y = &y[ny..];
            dx.len().cmp(&dy.len()).then_with(|| dx.cmp(dy))
        } else {
            let order = x[0].cmp(&y[0]);
            x = &x[1..];
            y = &y[1..];
            order
        };
        if order != Ordering::Equal { return order; }
    }
    x.len().cmp(&y.len()).then_with(|| a.cmp(b))
}
