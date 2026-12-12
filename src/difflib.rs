//! A port of the parts of Python's `difflib` Hallow relies on: the
//! `SequenceMatcher` behind "did you mean" suggestions (#113) and the
//! `unified_diff` behind `--scry` (#124), so both match Python's exactly.
//! Ratcliff/Obershelp matching blocks give different results from the
//! LCS-based diff crates, and `get_close_matches` breaks ties by the larger
//! string.
//!
//! Strings are compared by Unicode scalar value, as Python compares `str`
//! characters, and diffs line by line. There is no junk function (Python's
//! default `isjunk=None`), but the "popular element" heuristic
//! (`autojunk=True`) is kept.

use std::collections::HashMap;
use std::hash::Hash;

/// Python's `SequenceMatcher(None, a, b)`, over characters by default.
pub struct SequenceMatcher<T = char> {
    a: Vec<T>,
    b: Vec<T>,
    /// Where each element of `b` occurs, minus popular elements.
    b2j: HashMap<T, Vec<usize>>,
}

/// A matching block: `a[a..a + size] == b[b..b + size]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Match {
    pub a: usize,
    pub b: usize,
    pub size: usize,
}

impl SequenceMatcher<char> {
    /// A matcher over the characters of two strings.
    pub fn new(a: &str, b: &str) -> Self {
        SequenceMatcher::of(a.chars().collect(), b.chars().collect())
    }
}

/// One step turning `a` into `b`: `a[a_start..a_end]` becomes
/// `b[b_start..b_end]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opcode {
    pub tag: Tag,
    pub a_start: usize,
    pub a_end: usize,
    pub b_start: usize,
    pub b_end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    Equal,
    Replace,
    Delete,
    Insert,
}

impl<T: Eq + Hash + Clone> SequenceMatcher<T> {
    /// A matcher over any two sequences.
    pub fn of(a: Vec<T>, b: Vec<T>) -> Self {
        let mut b2j: HashMap<T, Vec<usize>> = HashMap::new();
        for (index, element) in b.iter().enumerate() {
            b2j.entry(element.clone()).or_default().push(index);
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
        let mut counts: HashMap<&T, isize> = HashMap::new();
        for element in &self.b {
            *counts.entry(element).or_default() += 1;
        }
        let mut matches = 0;
        for element in &self.a {
            let available = counts.entry(element).or_default();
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

    /// Python's `get_opcodes()`: the steps from `a` to `b`, in order.
    pub fn opcodes(&self) -> Vec<Opcode> {
        let (mut i, mut j) = (0, 0);
        let mut answer = Vec::new();
        for block in self.matching_blocks() {
            let tag = match (i < block.a, j < block.b) {
                (true, true) => Some(Tag::Replace),
                (true, false) => Some(Tag::Delete),
                (false, true) => Some(Tag::Insert),
                (false, false) => None,
            };
            if let Some(tag) = tag {
                answer.push(Opcode {
                    tag,
                    a_start: i,
                    a_end: block.a,
                    b_start: j,
                    b_end: block.b,
                });
            }
            (i, j) = (block.a + block.size, block.b + block.size);
            if block.size > 0 {
                answer.push(Opcode {
                    tag: Tag::Equal,
                    a_start: block.a,
                    a_end: i,
                    b_start: block.b,
                    b_end: j,
                });
            }
        }
        answer
    }

    /// Python's `get_grouped_opcodes(n)`: hunks of changes with up to `n`
    /// lines of context around them.
    pub fn grouped_opcodes(&self, n: usize) -> Vec<Vec<Opcode>> {
        let mut codes = self.opcodes();
        if codes.is_empty() {
            codes.push(Opcode {
                tag: Tag::Equal,
                a_start: 0,
                a_end: 1,
                b_start: 0,
                b_end: 1,
            });
        }
        if let Some(first) = codes.first_mut().filter(|code| code.tag == Tag::Equal) {
            first.a_start = first.a_start.max(first.a_end.saturating_sub(n));
            first.b_start = first.b_start.max(first.b_end.saturating_sub(n));
        }
        if let Some(last) = codes.last_mut().filter(|code| code.tag == Tag::Equal) {
            last.a_end = last.a_end.min(last.a_start + n);
            last.b_end = last.b_end.min(last.b_start + n);
        }
        let mut groups = Vec::new();
        let mut group = Vec::new();
        for mut code in codes {
            if code.tag == Tag::Equal && code.a_end - code.a_start > 2 * n {
                group.push(Opcode {
                    a_end: code.a_end.min(code.a_start + n),
                    b_end: code.b_end.min(code.b_start + n),
                    ..code
                });
                groups.push(std::mem::take(&mut group));
                code.a_start = code.a_start.max(code.a_end.saturating_sub(n));
                code.b_start = code.b_start.max(code.b_end.saturating_sub(n));
            }
            group.push(code);
        }
        if !group.is_empty() && !(group.len() == 1 && group[0].tag == Tag::Equal) {
            groups.push(group);
        }
        groups
    }
}

/// `_format_range_unified`: `start,length`, or just the line for one line.
fn unified_range(start: usize, stop: usize) -> String {
    let length = stop - start;
    match length {
        1 => format!("{}", start + 1),
        0 => format!("{start},0"),
        _ => format!("{},{length}", start + 1),
    }
}

/// Python's `difflib.unified_diff(a, b, fromfile, tofile)` with three lines
/// of context: the lines it yields, each ending as the input line did, and
/// nothing at all when `a` and `b` are equal.
pub fn unified_diff(a: &[&str], b: &[&str], fromfile: &str, tofile: &str) -> Vec<String> {
    let matcher = SequenceMatcher::of(a.to_vec(), b.to_vec());
    let mut lines = Vec::new();
    for group in matcher.grouped_opcodes(3) {
        if lines.is_empty() {
            lines.push(format!("--- {fromfile}\n"));
            lines.push(format!("+++ {tofile}\n"));
        }
        let (first, last) = (group[0], group[group.len() - 1]);
        lines.push(format!(
            "@@ -{} +{} @@\n",
            unified_range(first.a_start, last.a_end),
            unified_range(first.b_start, last.b_end)
        ));
        for code in group {
            if code.tag == Tag::Equal {
                lines.extend(
                    a[code.a_start..code.a_end]
                        .iter()
                        .map(|line| format!(" {line}")),
                );
                continue;
            }
            if matches!(code.tag, Tag::Replace | Tag::Delete) {
                lines.extend(
                    a[code.a_start..code.a_end]
                        .iter()
                        .map(|line| format!("-{line}")),
                );
            }
            if matches!(code.tag, Tag::Replace | Tag::Insert) {
                lines.extend(
                    b[code.b_start..code.b_end]
                        .iter()
                        .map(|line| format!("+{line}")),
                );
            }
        }
    }
    lines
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
