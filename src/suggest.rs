//! "Did you mean" suggestions for mistyped names.

/// The candidate closest to `input`, if it is close enough to be a plausible
/// typo: at most one edit per three letters. Ties go to the earliest candidate.
pub fn closest<'a, T>(
    input: &str,
    candidates: impl IntoIterator<Item = (&'a str, T)>,
) -> Option<T> {
    let limit = input.chars().count() / 3;
    candidates
        .into_iter()
        .map(|(spelling, value)| (edit_distance(input, spelling), value))
        .filter(|(distance, _)| *distance <= limit)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, value)| value)
}

/// Edits needed to turn `a` into `b`, counting a swap of neighbouring letters
/// ("jhon") as one edit.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let substitution = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = substitution.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_edits() {
        assert_eq!(edit_distance("john", "john"), 0);
        assert_eq!(edit_distance("jhon", "john"), 1);
        assert_eq!(edit_distance("phillipians", "philippians"), 2);
        assert_eq!(edit_distance("", "abc"), 3);
    }

    #[test]
    fn suggests_only_plausible_typos() {
        let names = ["hope", "wisdom"].map(|n| (n, n));
        assert_eq!(closest("wisdon", names), Some("wisdom"));
        assert_eq!(closest("sad", names), None);
        assert_eq!(closest("", names), None);
    }
}
