use std::collections::BTreeSet;
fn parse(s: &str) -> BTreeSet<&str> {
    s.split(|c: char| c.is_whitespace() || c == ',' || c == '，')
        .filter(|s| !s.is_empty())
        .collect()
}
pub fn merge(base: &str, local: &str, remote: &str) -> String {
    let (b, l, r) = (parse(base), parse(local), parse(remote));
    let mut merged = BTreeSet::new();
    for tag in &b {
        if l.contains(tag) && r.contains(tag) {
            merged.insert(*tag);
        }
    }
    for tag in l.union(&r) {
        if !b.contains(tag) {
            merged.insert(*tag);
        }
    }
    merged.into_iter().collect::<Vec<_>>().join(" ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn additions() {
        assert_eq!(
            merge("alpha beta", "alpha beta gamma", "alpha beta delta"),
            "alpha beta delta gamma"
        );
    }
    #[test]
    fn either_removed() {
        assert_eq!(
            merge("alpha beta", "alpha beta gamma", "alpha"),
            "alpha gamma"
        );
        assert_eq!(
            merge("alpha beta", "alpha", "alpha beta delta"),
            "alpha delta"
        );
    }
    #[test]
    fn separate_removals() {
        assert_eq!(
            merge(
                "alpha beta gamma",
                "alpha gamma delta",
                "alpha beta epsilon"
            ),
            "alpha delta epsilon"
        );
    }
    #[test]
    fn separators() {
        assert_eq!(merge("a, b，c", "a b d,a", "b，c，e e"), "b d e");
        assert_eq!(merge("", "solo", "alone"), "alone solo");
    }
}
