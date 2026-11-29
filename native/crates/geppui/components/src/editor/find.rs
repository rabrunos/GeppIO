//! Find and replace over the document text (Monaco's find model): literal or regular
//! expression search with Match Case and Match Whole Word, a capped match list, and replace
//! strings with `$1` captures in regular expression mode.
//!
//! Literal text goes through `regex::escape`; matching ignores case unless Match Case;
//! whole words follow Monaco's word separators. A size limit bounds every compiled
//! expression, and an invalid one reports an error (the widget shows "No results" with an
//! outlined input). Expressions use the `regex` crate's syntax: JavaScript's lookarounds and
//! backreferences are not available.
use std::ops::Range;

use regex::{Regex, RegexBuilder};

use super::search::is_whole_word;

/// Matches listed (and highlighted) at most, as Monaco; find operations still reach the
/// rest of the text.
pub const MATCHES_LIMIT: usize = 19_999;
/// Compiled size limit of a search expression, bytes.
const SIZE_LIMIT: usize = 1 << 20;

/// The find widget's toggles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOptions {
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// A compiled search.
#[derive(Clone, Debug)]
pub struct Matcher {
    regex: Regex,
    whole_word: bool,
    regex_mode: bool,
}

fn next_char(text: &str, at: usize) -> usize {
    at + text[at.min(text.len())..]
        .chars()
        .next()
        .map_or(1, char::len_utf8)
}

impl Matcher {
    /// The search for `query`: `None` when it is empty, an error when the expression is
    /// invalid (or too large).
    pub fn new(query: &str, options: FindOptions) -> Result<Option<Self>, String> {
        if query.is_empty() {
            return Ok(None);
        }
        let pattern = if options.regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!options.match_case)
            .multi_line(true)
            .size_limit(SIZE_LIMIT)
            .dfa_size_limit(SIZE_LIMIT)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Some(Self {
            regex,
            whole_word: options.whole_word,
            regex_mode: options.regex,
        }))
    }

    /// The first match starting at or after `from`.
    pub fn find_from(&self, text: &str, from: usize) -> Option<Range<usize>> {
        let mut at = from;
        while at <= text.len() {
            let found = self.regex.find_at(text, at)?.range();
            if !self.whole_word || is_whole_word(text, found.clone()) {
                return Some(found);
            }
            at = next_char(text, found.start);
        }
        None
    }

    /// The matches in text order, at most `limit`, and whether more exist.
    pub fn find_all(&self, text: &str, limit: usize) -> (Vec<Range<usize>>, bool) {
        let mut out = Vec::new();
        let mut at = 0;
        while at <= text.len()
            && let Some(found) = self.find_from(text, at)
        {
            if out.len() == limit {
                return (out, true);
            }
            at = if found.is_empty() {
                next_char(text, found.end)
            } else {
                found.end
            };
            out.push(found);
        }
        (out, false)
    }

    /// The text that replaces `found`: `replace` as typed, or in regular expression mode
    /// with `$0`–`$99`, `$&` and `$$`, and `\n`, `\t` and `\\` expanded.
    pub fn replacement(&self, text: &str, found: Range<usize>, replace: &str) -> String {
        if !self.regex_mode {
            return replace.to_owned();
        }
        match self.regex.captures_at(text, found.start) {
            Some(captures) => expand_replace(
                replace,
                |i| captures.get(i).map(|g| g.as_str()),
                captures.len(),
            ),
            None => replace.to_owned(),
        }
    }
}

/// Expands a regular expression replace string (Monaco's `parseReplaceString`): `$$` is a
/// dollar, `$&` and `$0` the whole match, `$1`–`$99` a group (two digits when that group
/// exists), `\n` a line break, `\t` a tab and `\\` a backslash.
pub fn expand_replace<'a>(
    pattern: &str,
    group: impl Fn(usize) -> Option<&'a str>,
    groups: usize,
) -> String {
    let b = pattern.as_bytes();
    let mut out = String::with_capacity(pattern.len());
    let mut i = 0;
    while i < b.len() {
        let next = b.get(i + 1).copied();
        match (b[i], next) {
            (b'$', Some(b'$')) => {
                out.push('$');
                i += 2;
                continue;
            }
            (b'$', Some(b'&')) => {
                out.push_str(group(0).unwrap_or(""));
                i += 2;
                continue;
            }
            (b'$', Some(d @ b'0'..=b'9')) => {
                let first = usize::from(d - b'0');
                if let Some(&e @ b'0'..=b'9') = b.get(i + 2) {
                    let two = first * 10 + usize::from(e - b'0');
                    if two > 0 && two < groups {
                        out.push_str(group(two).unwrap_or(""));
                        i += 3;
                        continue;
                    }
                }
                if first < groups {
                    out.push_str(group(first).unwrap_or(""));
                    i += 2;
                    continue;
                }
            }
            (b'\\', Some(b'n')) => {
                out.push('\n');
                i += 2;
                continue;
            }
            (b'\\', Some(b't')) => {
                out.push('\t');
                i += 2;
                continue;
            }
            (b'\\', Some(b'\\')) => {
                out.push('\\');
                i += 2;
                continue;
            }
            _ => {}
        }
        let c = pattern[i..].chars().next().unwrap_or('\u{fffd}');
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// `text` as a literal regular expression (a seed while Use Regular Expression is on).
pub fn escape(text: &str) -> String {
    regex::escape(text)
}

/// Ranges of `matches` lying inside one of `scope`'s ranges (Find in Selection).
pub fn within(matches: Vec<Range<usize>>, scope: &[Range<usize>]) -> Vec<Range<usize>> {
    matches
        .into_iter()
        .filter(|m| scope.iter().any(|s| s.start <= m.start && m.end <= s.end))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(match_case: bool, whole_word: bool, regex: bool) -> FindOptions {
        FindOptions {
            match_case,
            whole_word,
            regex,
        }
    }

    #[test]
    fn literal_and_regex_matching() {
        let text = "Foo foo food\nfoo.bar ($1)";
        let m = Matcher::new("foo", options(false, false, false))
            .unwrap()
            .unwrap();
        assert_eq!(m.find_all(text, 100).0.len(), 4);
        let m = Matcher::new("foo", options(true, true, false))
            .unwrap()
            .unwrap();
        assert_eq!(m.find_all(text, 100).0, vec![4..7, 13..16]);
        // Literal text is escaped; a regex is not.
        let m = Matcher::new("($1)", options(false, false, false))
            .unwrap()
            .unwrap();
        assert_eq!(m.find_all(text, 100).0, vec![21..25]);
        let m = Matcher::new("^foo", options(true, false, true))
            .unwrap()
            .unwrap();
        assert_eq!(m.find_all(text, 100).0, vec![13..16], "line anchors");
        assert!(Matcher::new("(", options(false, false, true)).is_err());
        assert!(
            Matcher::new("", options(false, false, true))
                .unwrap()
                .is_none()
        );
        // The cap reports more; empty matches still advance.
        let m = Matcher::new("o", options(false, false, false))
            .unwrap()
            .unwrap();
        assert_eq!(m.find_all(text, 3), (vec![1..2, 2..3, 5..6], true));
        let m = Matcher::new("x*", options(false, false, true))
            .unwrap()
            .unwrap();
        assert_eq!(m.find_all("ab", 10).0, vec![0..0, 1..1, 2..2]);
        assert_eq!(m.find_from(text, 26), None, "past the end");
    }

    #[test]
    fn replace_strings_expand_groups_in_regex_mode() {
        let text = "key = value";
        let m = Matcher::new(r"(\w+) = (\w+)", options(false, false, true))
            .unwrap()
            .unwrap();
        let found = m.find_from(text, 0).unwrap();
        assert_eq!(m.replacement(text, found.clone(), "$2: $1"), "value: key");
        assert_eq!(
            m.replacement(text, found.clone(), "[$&] $$1 $9"),
            "[key = value] $1 $9"
        );
        assert_eq!(m.replacement(text, found.clone(), r"a\nb\t\\"), "a\nb\t\\");
        let literal = Matcher::new("key", options(false, false, false))
            .unwrap()
            .unwrap();
        assert_eq!(
            literal.replacement(text, 0..3, "$1\\n"),
            "$1\\n",
            "literal mode"
        );
        assert_eq!(within(vec![0..1, 3..5, 8..9], &[2..6, 20..20]), vec![3..5]);
    }
}
