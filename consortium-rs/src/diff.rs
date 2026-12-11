//! Line diffs for showing what a step changed.

/// One row of a diff, ready to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Same(String),
    Added(String),
    Removed(String),
    /// Unchanged lines folded away.
    Gap(usize),
}

/// Most lines per side that get a real diff.
const MAX_LINES: usize = 4000;
/// Unchanged lines kept around each change.
const CONTEXT: usize = 3;

/// The line diff of `old` → `new`, with long unchanged runs folded.
/// None when a side is too large to diff.
pub fn diff(old: &str, new: &str) -> Option<Vec<Row>> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a.len() > MAX_LINES || b.len() > MAX_LINES {
        return None;
    }
    // Trim the common start and end first: most edits are small.
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ma, mb) = (&a[start..a.len() - end], &b[start..b.len() - end]);

    // Longest common subsequence over the middle.
    let (n, m) = (ma.len(), mb.len());
    let mut lcs = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if ma[i] == mb[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let mut rows: Vec<Row> = a[..start].iter().map(|l| Row::Same(l.to_string())).collect();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && ma[i] == mb[j] {
            rows.push(Row::Same(ma[i].to_string()));
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            rows.push(Row::Added(mb[j].to_string()));
            j += 1;
        } else {
            rows.push(Row::Removed(ma[i].to_string()));
            i += 1;
        }
    }
    rows.extend(a[a.len() - end..].iter().map(|l| Row::Same(l.to_string())));
    Some(fold(rows))
}

/// Folds unchanged runs longer than the context around them.
fn fold(rows: Vec<Row>) -> Vec<Row> {
    let changed: Vec<bool> = rows.iter().map(|r| !matches!(r, Row::Same(_))).collect();
    let len = rows.len();
    let near = |i: usize| {
        let lo = i.saturating_sub(CONTEXT);
        let hi = (i + CONTEXT).min(len - 1);
        (lo..=hi).any(|k| changed[k])
    };
    let mut out = Vec::new();
    let mut hidden = 0;
    for (i, row) in rows.into_iter().enumerate() {
        if matches!(row, Row::Same(_)) && !near(i) {
            hidden += 1;
            continue;
        }
        if hidden > 0 {
            out.push(Row::Gap(hidden));
            hidden = 0;
        }
        out.push(row);
    }
    if hidden > 0 {
        out.push(Row::Gap(hidden));
    }
    out
}

/// Lines added and removed.
pub fn counts(rows: &[Row]) -> (u32, u32) {
    rows.iter().fold((0, 0), |(a, r), row| match row {
        Row::Added(_) => (a + 1, r),
        Row::Removed(_) => (a, r + 1),
        _ => (a, r),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffs() {
        let old = (1..=20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let new = old.replace("line 10", "line ten").replace("line 2\n", "line 2\nnew line\n");
        let rows = diff(&old, &new).unwrap();
        assert_eq!(counts(&rows), (2, 1));
        assert!(rows.contains(&Row::Removed("line 10".into())));
        assert!(rows.contains(&Row::Added("line ten".into())));
        assert!(rows.contains(&Row::Added("new line".into())));
        // Lines far from any change are folded.
        assert!(matches!(rows.last(), Some(Row::Gap(7))));
        assert!(!rows.contains(&Row::Same("line 18".into())));
        // A new file is all added; identical files have no changes.
        assert_eq!(counts(&diff("", "a\nb").unwrap()), (2, 0));
        assert_eq!(counts(&diff("a\nb", "a\nb").unwrap()), (0, 0));
        assert_eq!(counts(&diff("a\nb\nc", "a\nc").unwrap()), (0, 1));
    }
}
