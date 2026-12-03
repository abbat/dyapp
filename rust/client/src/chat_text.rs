//! Shared plain-text projection for messages, previews, notifications and forwarding.

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::{
    props::{DefaultIgnorableCodePoint, GeneralCategory},
    CodePointMapData, CodePointSetData,
};

const MAX_MARKS_PER_BASE: usize = 4;

fn shaping_character(ch: char) -> bool {
    matches!(
        ch,
        '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}'
    )
}

/// Remove non-rendering controls and excess combining marks. Keep ordinary whitespace and
/// shaping characters in composed text, including emoji variation selectors.
#[must_use]
pub fn visible(text: &str) -> String {
    if text
        .bytes()
        .all(|byte| byte.is_ascii_graphic() || matches!(byte, b' ' | b'\n' | b'\t'))
    {
        return text.to_owned();
    }
    let filtered = strip_invisible(text);
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let bounded = bound_shaping(&nfc.normalize(&filtered));
    nfc.normalize(&bounded).into_owned()
}

fn strip_invisible(text: &str) -> String {
    let categories = CodePointMapData::<GeneralCategory>::new();
    let invisible = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    text
        .chars()
        .filter(|&ch| {
            matches!(ch, '\n' | '\t')
                || shaping_character(ch)
                || (!invisible.contains(ch)
                    && !matches!(
                        categories.get(ch),
                        GeneralCategory::Format
                            | GeneralCategory::Control
                            | GeneralCategory::PrivateUse
                    ))
        })
        .collect()
}

fn bound_shaping(normalized: &str) -> String {
    let categories = CodePointMapData::<GeneralCategory>::new();
    let mut remaining = 0_usize;
    let mut output = String::with_capacity(normalized.len());
    let mut chars = normalized.chars().peekable();
    while let Some(ch) = chars.next() {
        let keep = match categories.get(ch) {
            GeneralCategory::NonspacingMark
            | GeneralCategory::EnclosingMark
            | GeneralCategory::SpacingMark => {
                let allowed = remaining > 0;
                remaining = remaining.saturating_sub(1);
                allowed
            }
            GeneralCategory::Format => {
                // A shaping joiner belongs between visible characters, never at the edge.
                remaining > 0
                    && chars
                        .peek()
                        .is_some_and(|&next| !next.is_whitespace() && !shaping_character(next))
            }
            _ => {
                remaining = if ch.is_whitespace() {
                    0
                } else {
                    MAX_MARKS_PER_BASE
                };
                true
            }
        };
        if keep {
            output.push(ch);
        }
    }
    output
}

/// Apply the same projection to decoded chat bytes, including legacy content.
#[must_use]
pub fn display(bytes: &[u8]) -> String {
    visible(&String::from_utf8_lossy(bytes))
}

/// Prepare an outbound message or edit with the protocol size and existing blank-text policy.
#[must_use]
pub fn for_send(text: &str) -> Option<String> {
    let limit = crate::chat::MAX_TEXT_BYTES;
    if text.len() > limit {
        return None;
    }
    let text = visible(text);
    (text.len() <= limit && !crate::text_input::trim(&text).is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::{display, for_send, visible, MAX_MARKS_PER_BASE};

    #[test]
    fn controls_and_invisible_scalars_do_not_reach_presentation() {
        for hidden in [
            '\u{202e}',
            '\u{202d}',
            '\u{202b}',
            '\u{202a}',
            '\u{202c}',
            '\u{2066}',
            '\u{2067}',
            '\u{2068}',
            '\u{2069}',
            '\u{200b}',
            '\u{2060}',
            '\u{feff}',
            '\u{00ad}',
            '\u{e0061}',
            '\u{e000}',
            '\u{034f}',
            '\u{0000}',
            '\u{007f}',
        ] {
            let input = format!("before{hidden}after");
            assert_eq!(
                display(input.as_bytes()),
                "beforeafter",
                "U+{:04X}",
                u32::from(hidden)
            );
        }
        assert_eq!(visible("a\u{200d}\u{200c}\n\u{200c}b"), "a\nb");
    }

    #[test]
    fn normal_text_and_shaping_keep_their_contents() {
        let line = "x".repeat(crate::chat::MAX_TEXT_BYTES);
        assert_eq!(visible(&line), line);
        let text = "Bonjour\t\u{0633}\u{0644}\u{0627}\u{0645}\n\u{043c}\u{0438}\u{0440}";
        assert_eq!(visible(text), text);
        let shaping = "\u{0645}\u{06cc}\u{200c}\u{0631}\u{0648}\u{0645} \u{1f469}\u{1f3fd}\u{200d}\u{1f680} \u{2764}\u{fe0f}";
        assert_eq!(visible(shaping), shaping);
        assert_eq!(visible("e\u{0301}"), "\u{e9}");
    }

    #[test]
    fn a_submission_requires_visible_text_and_retains_the_byte_limit() {
        assert_eq!(for_send("  \u{200b}\u{202e}  "), None);
        assert_eq!(for_send("\u{202d}text"), Some("text".into()));
        let oversized = "x".repeat(crate::chat::MAX_TEXT_BYTES + 1);
        assert_eq!(for_send(&oversized), None);
    }

    #[test]
    fn combining_marks_have_a_bound_per_visible_base() {
        let input = format!("q{} z", "\u{0301}".repeat(50));
        let expected = format!("q{} z", "\u{0301}".repeat(MAX_MARKS_PER_BASE));
        assert_eq!(visible(&input), expected);
        assert_eq!(visible(&expected), expected);
    }
}
