use egressloom::{detectors::Pattern, inspect, Action::*, Denial, Detector, FindingSet};

#[test]
fn combines_overlaps_without_rescanning_replacements() {
    let a = Pattern::new("abc|xyz").unwrap();
    let b = Pattern::new("bcde|xyz").unwrap();
    assert_eq!(
        inspect("Hello 🌍 abcdexyz!", &[&b, &a], Mask)
            .unwrap()
            .into_text(),
        "Hello 🌍 [MASKED][MASKED]!"
    );
    assert_eq!(inspect("safe", &[&a], Deny).unwrap().into_text(), "safe");
    assert_eq!(inspect("abc", &[&a], Deny).err(), Some(Denial::Policy));
}

struct Fault(usize, usize, usize);
impl Detector for Fault {
    fn scan(&self, _: &str) -> Result<FindingSet, Denial> {
        Ok(FindingSet {
            inspected: 0..self.0,
            spans: std::iter::once(self.1..self.2).collect(),
        })
    }
}

#[test]
fn rejects_missing_coverage_and_invalid_utf8_offsets() {
    let valid = Pattern::new("é").unwrap();
    assert_eq!(inspect("é", &[], Mask).err(), Some(Denial::NoDetector));
    assert_eq!(
        inspect("é", &[&valid, &Fault(1, 0, 1)], Mask).err(),
        Some(Denial::Incomplete)
    );
    for (start, end) in [(0, 1), (1, 2), (0, 3), (2, 2), (2, 0)] {
        assert_eq!(
            inspect("é", &[&valid, &Fault(2, start, end)], Mask).err(),
            Some(Denial::InvalidSpan)
        );
    }
}
