//! A port of the parts of Python's `difflib.SequenceMatcher` Hallow relies on
//! (#113), so "did you mean" suggestions match Python's exactly. Its ratio comes
//! from Ratcliff/Obershelp matching blocks, which LCS-based diff crates don't
//! reproduce, and `get_close_matches` breaks ties by the larger string.
//!
//! Sequences are compared by Unicode scalar value, as Python compares `str`
//! characters. There is no junk function (Python's default `isjunk=None`), but
//! the "popular element" heuristic (`autojunk=True`) is kept.

use std::collections::HashMap;

/// Python's `SequenceMatcher(None, a, b)`.
pub struct SequenceMatcher {
    a: Vec<char>,
    b: Vec<char>,
    /// Where each element of `b` occurs, minus popular elements.
    b2j: HashMap<char, Vec<usize>>,
}

/// A matching block: `a[a..a + size] == b[b..b + size]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Match {
    pub a: usize,
    pub b: usize,
    pub size: usize,
}

impl SequenceMatcher {
    pub fn new(a: &str, b: &str) -> Self {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let mut b2j: HashMap<char, Vec<usize>> = HashMap::new();
        for (index, &element) in b.iter().enumerate() {
            b2j.entry(element).or_default().push(index);
        }
        // autojunk: in sequences of 200 or more, elements making up more than 1%
        // (plus one) of b are "popular" and left out of b2j.
        let length = b.len();
        if length >= 200 {
            let threshold = length / 100 + 1;
            b2j.retain(|_, indices| indices.len() <= threshold);
        }
        SequenceMatcher { a, b, b2j }
    }

    /// The longest matching block in `a[alo..ahi]` and `b[blo..bhi]`; among
    /// equally long blocks, the one starting earliest in `a`, then in `b`.
    pub fn find_longest_match(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> Match {
        let (mut best_i, mut best_j, mut best_size) = (alo, blo, 0);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for i in alo..ahi {
            let mut next: HashMap<usize, usize> = HashMap::new();
            if let Some(indices) = self.b2j.get(&self.a[i]) {
                for &j in indices {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = j
                        .checked_sub(1)
                        .and_then(|previous| j2len.get(&previous))
                        .copied()
                        .unwrap_or(0)
                        + 1;
                    next.insert(j, k);
                    if k > best_size {
                        best_i = i + 1 - k;
                        best_j = j + 1 - k;
                        best_size = k;
                    }
                }
            }
            j2len = next;
        }
        // Popular elements are not junk, so a match may still grow through them.
        while best_i > alo && best_j > blo && self.a[best_i - 1] == self.b[best_j - 1] {
            best_i -= 1;
            best_j -= 1;
            best_size += 1;
        }
        while best_i + best_size < ahi
            && best_j + best_size < bhi
            && self.a[best_i + best_size] == self.b[best_j + best_size]
        {
            best_size += 1;
        }
        Match {
            a: best_i,
            b: best_j,
            size: best_size,
        }
    }

    /// Python's `get_matching_blocks()`: sorted, adjacent blocks merged, ending
    /// with the sentinel `(len(a), len(b), 0)`.
    pub fn matching_blocks(&self) -> Vec<Match> {
        let (la, lb) = (self.a.len(), self.b.len());
        let mut queue = vec![(0, la, 0, lb)];
        let mut blocks = Vec::new();
        while let Some((alo, ahi, blo, bhi)) = queue.pop() {
            let found = self.find_longest_match(alo, ahi, blo, bhi);
            if found.size > 0 {
                blocks.push(found);
                if alo < found.a && blo < found.b {
                    queue.push((alo, found.a, blo, found.b));
                }
                if found.a + found.size < ahi && found.b + found.size < bhi {
                    queue.push((found.a + found.size, ahi, found.b + found.size, bhi));
                }
            }
        }
        blocks.sort();
        let mut merged = Vec::new();
        let mut current = Match {
            a: 0,
            b: 0,
            size: 0,
        };
        for block in blocks {
            if current.a + current.size == block.a && current.b + current.size == block.b {
                current.size += block.size;
            } else {
                if current.size > 0 {
                    merged.push(current);
                }
                current = block;
            }
        }
        if current.size > 0 {
            merged.push(current);
        }
        merged.push(Match {
            a: la,
            b: lb,
            size: 0,
        });
        merged
    }

    /// Python's `ratio()`: twice the matched characters over the total length.
    pub fn ratio(&self) -> f64 {
        let matches = self.matching_blocks().iter().map(|block| block.size).sum();
        calculate_ratio(matches, self.a.len() + self.b.len())
    }

    /// Python's `quick_ratio()`: an upper bound from shared character counts.
    pub fn quick_ratio(&self) -> f64 {
        let mut counts: HashMap<char, isize> = HashMap::new();
        for &element in &self.b {
            *counts.entry(element).or_default() += 1;
        }
        let mut matches = 0;
        for element in &self.a {
            let available = counts.entry(*element).or_default();
            if *available > 0 {
                matches += 1;
            }
            *available -= 1;
        }
        calculate_ratio(matches, self.a.len() + self.b.len())
    }

    /// Python's `real_quick_ratio()`: an upper bound from the lengths alone.
    pub fn real_quick_ratio(&self) -> f64 {
        let (la, lb) = (self.a.len(), self.b.len());
        calculate_ratio(la.min(lb), la + lb)
    }
}

fn calculate_ratio(matches: usize, length: usize) -> f64 {
    if length == 0 {
        1.0
    } else {
        2.0 * matches as f64 / length as f64
    }
}

/// Python's `difflib.get_close_matches`: up to `n` possibilities whose ratio to
/// `word` is at least `cutoff`, best first. Ties go to the larger string, as
/// Python's `heapq.nlargest` on `(score, string)` pairs does.
pub fn get_close_matches<'a, I>(word: &str, possibilities: I, n: usize, cutoff: f64) -> Vec<&'a str>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut scored: Vec<(f64, &str)> = Vec::new();
    for possibility in possibilities {
        // Python's matcher compares each possibility (seq1) against the word (seq2).
        let matcher = SequenceMatcher::new(possibility, word);
        if matcher.real_quick_ratio() >= cutoff
            && matcher.quick_ratio() >= cutoff
            && matcher.ratio() >= cutoff
        {
            scored.push((matcher.ratio(), possibility));
        }
    }
    scored.sort_by(|left, right| right.0.total_cmp(&left.0).then_with(|| right.1.cmp(left.1)));
    scored.truncate(n);
    scored
        .into_iter()
        .map(|(_, possibility)| possibility)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratios_match_python_examples() {
        // From the difflib documentation.
        let matcher = SequenceMatcher::new("abcd", "bcde");
        assert_eq!(matcher.ratio(), 0.75);
        let matcher = SequenceMatcher::new(" abcd", "abcd abcd");
        assert_eq!(
            matcher.find_longest_match(0, 5, 0, 9),
            Match {
                a: 0,
                b: 4,
                size: 5
            }
        );
        let matcher = SequenceMatcher::new("abxcd", "abcd");
        assert_eq!(
            matcher.matching_blocks(),
            [
                Match {
                    a: 0,
                    b: 0,
                    size: 2
                },
                Match {
                    a: 3,
                    b: 2,
                    size: 2
                },
                Match {
                    a: 5,
                    b: 4,
                    size: 0
                }
            ]
        );
    }

    #[test]
    fn empty_sequences_are_identical() {
        assert_eq!(SequenceMatcher::new("", "").ratio(), 1.0);
        assert_eq!(SequenceMatcher::new("", "a").ratio(), 0.0);
    }
}
