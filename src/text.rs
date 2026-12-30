//! What the interface shows about a text: its headings and its counts.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: usize,
    pub text: String,
    pub offset: usize,
}

/// The anchors GitHub gives to the headings: a repeated one ends in `-1`, `-2`...
pub fn anchors(headings: &[Heading]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for heading in headings {
        let kept = heading.text.trim().chars().filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        });
        let base = kept.collect::<String>().to_lowercase();
        let free = std::iter::once(base.clone())
            .chain((1..).map(|again| format!("{base}-{again}")))
            .find(|anchor| !list.contains(anchor));
        list.extend(free);
    }
    list
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    pub headings: Vec<Heading>,
    pub lines: usize,
    pub characters: usize,
    pub words: usize,
}

/// CJK characters count one by one, everything else by spaces, as in 1.3.0.
fn words(text: &str) -> usize {
    let cjk = |c: char| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
    };
    let (mut count, mut inside) = (0, false);
    for c in text.chars() {
        let separate = c.is_whitespace() || cjk(c);
        count += usize::from(cjk(c)) + usize::from(!separate && !inside);
        inside = !separate;
    }
    count
}

/// The part of `old` that `new` has another text for, and that text.
pub fn difference<'a>(old: &str, new: &'a str) -> (std::ops::Range<usize>, &'a str) {
    let same = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    let start = old.floor_char_boundary(same).min(new.floor_char_boundary(same));
    let (rest, other) = (&old[start..], &new[start..]);
    let same = rest.bytes().rev().zip(other.bytes().rev()).take_while(|(a, b)| a == b).count();
    let kept = rest.len() - rest.ceil_char_boundary(rest.len() - same);
    (start..old.len() - kept, &new[start..new.len() - kept])
}

/// The heading at `index` with everything up to the next one of its level.
pub fn section(text: &str, headings: &[Heading], index: usize) -> Option<std::ops::Range<usize>> {
    let place = |heading: &Heading| text.floor_char_boundary(heading.offset.min(text.len()));
    let own = headings.get(index)?;
    let next = headings[index + 1..].iter().find(|heading| heading.level <= own.level);
    Some(place(own)..next.map_or(text.len(), place))
}

pub fn analyze(text: &str, markdown: bool) -> Analysis {
    let mut headings: Vec<Heading> = Vec::new();
    if markdown {
        let options = Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
        let mut inside = false;
        for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
            match event {
                Event::Start(Tag::Heading { level, .. }) => {
                    inside = true;
                    let level = level as usize;
                    headings.push(Heading {
                        level,
                        text: String::new(),
                        offset: range.start,
                    });
                }
                Event::End(TagEnd::Heading(_)) => inside = false,
                Event::Text(part) | Event::Code(part) if inside => {
                    if let Some(heading) = headings.last_mut() {
                        heading.text.push_str(&part);
                    }
                }
                _ => {}
            }
        }
    }
    Analysis {
        headings,
        lines: text.matches('\n').count() + 1,
        characters: text.chars().count(),
        words: words(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_headings() {
        let text = "---\ntitle: x\n---\n\n# One `two`\n\n```\n# not one\n```\n\nThree\n---\n\n漢字 ok, água\n";
        let found = analyze(text, true);
        let headings: Vec<_> = found
            .headings
            .iter()
            .map(|h| (h.level, h.text.as_str()))
            .collect();
        assert_eq!(headings, [(1, "One two"), (2, "Three")]);
        let again = analyze("# A b!\n\n# A b\n", true).headings;
        assert_eq!(anchors(&again), ["a-b", "a-b-1"]);
        assert_eq!(found.headings[0].offset, text.find("# One").unwrap());
        assert_eq!(found.lines, 15);
        assert_eq!(words("漢字 ok, água"), 4);
        assert_eq!(words(""), 0);
        assert!(analyze(text, false).headings.is_empty());
    }

    #[test]
    fn only_what_differs_is_replaced() {
        for (old, new, range, part) in [
            ("a\n", "a\nb\n", 2..2, "b\n"),
            ("aé", "aè", 1..3, "è"),
            ("xéy", "xèy", 1..3, "è"),
            ("aaa", "aa", 2..3, ""),
            ("", "é", 0..0, "é"),
            ("same", "same", 4..4, ""),
        ] {
            assert_eq!(difference(old, new), (range.clone(), part), "{old} {new}");
            assert_eq!(format!("{}{part}{}", &old[..range.start], &old[range.end..]), new);
        }
    }

    #[test]
    fn a_section_holds_the_smaller_ones() {
        let text = "intro\n\n# A\n\ná\n\n## B\n\nb\n\n# C\n\nc\n";
        let headings = analyze(text, true).headings;
        let part = |index| section(text, &headings, index).map(|range| &text[range]);
        assert_eq!(part(0), Some("# A\n\ná\n\n## B\n\nb\n\n"));
        assert_eq!(part(1), Some("## B\n\nb\n\n"));
        assert_eq!(part(2), Some("# C\n\nc\n"));
        assert_eq!(part(3), None);
        // Headings of a text that was cut since do not reach past its end.
        assert_eq!(section("# A", &headings, 1), Some(3..3));
    }
}
