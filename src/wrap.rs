//! Word wrapping for text the launcher shows in a fixed width (the "?" tooltip): Windows' own tooltip wrapping
//! width is scaled differently by different Windows versions, so the launcher breaks the lines itself.

/// `text` with line breaks added so no line is wider than `max` (as measured by `width_of`). Existing line breaks
/// stay; a single word wider than `max` gets a line of its own.
pub fn wrap(text: &str, max: i32, width_of: impl Fn(&str) -> i32) -> String {
    text.split('\n')
        .map(|para| {
            let mut lines: Vec<String> = Vec::new();
            let mut line = String::new();
            for word in para.split(' ') {
                let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && width_of(&candidate) > max {
                    lines.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = candidate;
                }
            }
            lines.push(line);
            lines.join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::wrap;

    /// Every character 1 unit wide.
    fn chars(s: &str) -> i32 {
        s.chars().count() as i32
    }

    #[test]
    fn wraps_at_word_boundaries() {
        assert_eq!(wrap("one two three four", 9, chars), "one two\nthree\nfour");
        assert_eq!(wrap("one two three four", 100, chars), "one two three four");
        for line in wrap("the quick brown fox jumps over the lazy dog", 12, chars).lines() {
            assert!(chars(line) <= 12, "{line:?}");
        }
    }

    #[test]
    fn keeps_paragraphs_and_long_words() {
        assert_eq!(wrap("aa bb\n\ncc dd", 2, chars), "aa\nbb\n\ncc\ndd");
        assert_eq!(wrap("a verylongword b", 4, chars), "a\nverylongword\nb");
        assert_eq!(wrap("", 10, chars), "");
    }
}
