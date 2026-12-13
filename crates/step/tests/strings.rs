//! Behaviour of `encode_string`: the Part 21 string encoding rules.

use step::{StepError, encode_string};

fn enc(s: &str) -> String {
    encode_string(s).unwrap()
}

/// A small seeded xorshift64* generator, so the random cases are repeatable.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.below(u64::from(hi - lo + 1)) as u32
    }

    fn any_char(&mut self) -> char {
        let code = match self.below(7) {
            0 => self.range(0x20, 0x7E),
            1 => self.range(0x00, 0x1F),
            2 => self.range(0x80, 0xFF),
            3 => self.range(0x100, 0xFFFF),
            4 => self.range(0x10000, 0x10FFFF),
            5 => u32::from(b'\''),
            _ => u32::from(b'\\'),
        };
        // Surrogates are not chars; substitute a neighbour just below them.
        char::from_u32(code).unwrap_or('\u{D7FF}')
    }
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

/// An independent decoder written from the rules, used as a read-back oracle.
fn decode(encoded: &str) -> String {
    assert!(encoded.len() >= 2);
    assert!(encoded.starts_with('\'') && encoded.ends_with('\''));
    let inner = &encoded[1..encoded.len() - 1];
    let bytes = inner.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &inner[i..];
        if bytes[i] == b'\'' {
            assert_eq!(bytes[i + 1], b'\'', "lone apostrophe at {i} in {encoded}");
            out.push('\'');
            i += 2;
        } else if rest.starts_with(r"\\") {
            out.push('\\');
            i += 2;
        } else if rest.starts_with(r"\X\") {
            out.push(char::from_u32(hex(&rest[3..5])).unwrap());
            i += 5;
        } else if rest.starts_with(r"\X2\") || rest.starts_with(r"\X4\") {
            let width = if rest.starts_with(r"\X2\") { 4 } else { 8 };
            i += 4;
            while !inner[i..].starts_with(r"\X0\") {
                out.push(char::from_u32(hex(&inner[i..i + width])).unwrap());
                i += width;
            }
            i += 4;
        } else if bytes[i] == b'\\' {
            panic!("unknown escape at {i} in {encoded}");
        } else {
            assert!((0x20..=0x7E).contains(&bytes[i]));
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

#[test]
fn empty_string_is_two_apostrophes() {
    assert_eq!(enc(""), "''");
}

#[test]
fn plain_text_is_quoted_unchanged() {
    assert_eq!(enc("Hello, World 42"), "'Hello, World 42'");
}

#[test]
fn apostrophe_is_doubled() {
    assert_eq!(enc("'"), "''''");
    assert_eq!(enc("it's"), "'it''s'");
    assert_eq!(enc("''"), "''''''");
}

#[test]
fn backslash_is_doubled() {
    assert_eq!(enc("\\"), r"'\\'");
    assert_eq!(enc("a\\b"), r"'a\\b'");
    assert_eq!(enc("\\\\"), r"'\\\\'");
}

#[test]
fn backslash_before_directive_lookalike_is_not_a_directive() {
    // The input text is the six characters \X\41; it must stay literal text.
    assert_eq!(enc(r"\X\41"), r"'\\X\\41'");
    assert_eq!(enc(r"\X2\00E9\X0\"), r"'\\X2\\00E9\\X0\\'");
    assert_eq!(enc(r"\S\a"), r"'\\S\\a'");
}

#[test]
fn ascii_boundaries_pass_through() {
    assert_eq!(enc(" "), "' '");
    assert_eq!(enc("~"), "'~'");
    assert_eq!(enc("\u{7F}"), r"'\X\7F'");
    assert_eq!(enc("\u{1F}"), r"'\X\1F'");
    assert_eq!(enc("\u{00}"), r"'\X\00'");
    assert_eq!(enc("\n"), r"'\X\0A'");
}

#[test]
fn every_printable_ascii_char_but_two_passes_through() {
    let s: String = (0x20u8..=0x7E)
        .map(char::from)
        .filter(|&c| c != '\'' && c != '\\')
        .collect();
    assert_eq!(s.len(), 93);
    assert_eq!(enc(&s), format!("'{s}'"));
}

#[test]
fn control_characters_each_get_their_own_escape() {
    assert_eq!(enc("a\tb"), r"'a\X\09b'");
    assert_eq!(enc("\n\r"), r"'\X\0A\X\0D'");
    assert_eq!(enc("\u{1B}"), r"'\X\1B'");
}

#[test]
fn latin1_range_uses_x2() {
    assert_eq!(enc("é"), r"'\X2\00E9\X0\'");
    assert_eq!(enc("\u{80}"), r"'\X2\0080\X0\'");
    assert_eq!(enc("\u{FF}"), r"'\X2\00FF\X0\'");
}

#[test]
fn delete_then_latin1_are_separate_directives() {
    assert_eq!(enc("\u{7F}é"), r"'\X\7F\X2\00E9\X0\'");
}

#[test]
fn non_ascii_text_groups_runs() {
    assert_eq!(enc("aöß"), r"'a\X2\00F600DF\X0\'");
    assert_eq!(enc("aößb"), r"'a\X2\00F600DF\X0\b'");
}

#[test]
fn separate_runs_get_separate_escapes() {
    assert_eq!(enc("éaé"), r"'\X2\00E9\X0\a\X2\00E9\X0\'");
    assert_eq!(enc("é'é"), r"'\X2\00E9\X0\''\X2\00E9\X0\'");
}

#[test]
fn bmp_boundary_uses_x2() {
    assert_eq!(enc("\u{FFFF}"), r"'\X2\FFFF\X0\'");
    assert_eq!(enc("\u{0100}"), r"'\X2\0100\X0\'");
    assert_eq!(enc("π"), r"'\X2\03C0\X0\'");
}

#[test]
fn code_points_next_to_the_surrogate_gap_use_x2() {
    assert_eq!(enc("\u{D7FF}"), r"'\X2\D7FF\X0\'");
    assert_eq!(enc("\u{E000}"), r"'\X2\E000\X0\'");
}

#[test]
fn hex_digits_are_uppercase() {
    assert_eq!(enc("\u{ABCD}"), r"'\X2\ABCD\X0\'");
    assert_eq!(enc("\u{1F}"), r"'\X\1F'");
    assert_eq!(enc("\u{10FFFF}"), r"'\X4\0010FFFF\X0\'");
}

#[test]
fn supplementary_plane_uses_x4() {
    assert_eq!(enc("\u{10000}"), r"'\X4\00010000\X0\'");
    assert_eq!(enc("\u{10FFFF}"), r"'\X4\0010FFFF\X0\'");
    assert_eq!(enc("😀"), r"'\X4\0001F600\X0\'");
}

#[test]
fn supplementary_run_is_one_escape() {
    assert_eq!(enc("😀😁"), r"'\X4\0001F6000001F601\X0\'");
}

#[test]
fn mixed_widths_open_separate_runs() {
    assert_eq!(enc("π😀"), r"'\X2\03C0\X0\\X4\0001F600\X0\'");
    assert_eq!(enc("😀π"), r"'\X4\0001F600\X0\\X2\03C0\X0\'");
    assert_eq!(enc("aπbπ"), r"'a\X2\03C0\X0\b\X2\03C0\X0\'");
}

#[test]
fn output_is_ascii_only() {
    let samples = [
        "é",
        "😀",
        "\u{7F}",
        "\0",
        "'",
        "\\",
        "π😀 mixed 'text' \\ with \n lines",
        "\u{80}\u{FFFF}\u{10000}\u{10FFFF}",
    ];
    for s in samples {
        let e = enc(s);
        assert!(e.is_ascii(), "{e:?}");
        assert!(!e.contains(r"\S\"), "{e:?}");
        assert!(e.bytes().all(|b| (0x20..=0x7E).contains(&b)), "{e:?}");
    }
}

#[test]
fn random_strings_are_ascii_and_read_back_exactly() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        let len = rng.below(40) as usize;
        let s: String = (0..len).map(|_| rng.any_char()).collect();
        let e = enc(&s);
        assert!(e.is_ascii(), "{e:?}");
        assert!(e.bytes().all(|b| (0x20..=0x7E).contains(&b)), "{e:?}");
        assert_eq!(decode(&e), s, "encoded as {e:?}");
        if !s.contains('\\') {
            // Maximal runs of the same width share exactly one directive.
            let (mut x2, mut x4) = (0, 0);
            let mut prev = 0;
            for c in s.chars() {
                let kind = match u32::from(c) {
                    0x80..=0xFFFF => 2,
                    0x10000.. => 4,
                    _ => 0,
                };
                if kind != prev {
                    match kind {
                        2 => x2 += 1,
                        4 => x4 += 1,
                        _ => {}
                    }
                }
                prev = kind;
            }
            assert_eq!(e.matches(r"\X2\").count(), x2, "{e:?}");
            assert_eq!(e.matches(r"\X4\").count(), x4, "{e:?}");
        }
    }
}

#[test]
fn string_length_boundary() {
    // Encoded length counts both quotes; 32769 is the most allowed.
    let at = "a".repeat(32767);
    let e = enc(&at);
    assert_eq!(e.len(), 32769);

    let over = "a".repeat(32768);
    assert_eq!(
        encode_string(&over),
        Err(StepError::StringTooLong { encoded_len: 32770 })
    );

    assert!(encode_string(&"a".repeat(32766)).is_ok());
}

#[test]
fn doubling_counts_toward_the_length() {
    // 16383 apostrophes encode to 32766 characters plus the quotes: 32768.
    assert_eq!(enc(&"'".repeat(16383)).len(), 32768);
    // Adding one more character makes exactly 32769.
    assert_eq!(enc(&format!("{}a", "'".repeat(16383))).len(), 32769);
    // 16384 apostrophes encode to 32770.
    assert_eq!(
        encode_string(&"'".repeat(16384)),
        Err(StepError::StringTooLong { encoded_len: 32770 })
    );
}

#[test]
fn backslash_doubling_counts_toward_the_length() {
    assert_eq!(enc(&"\\".repeat(16383)).len(), 32768);
    assert_eq!(
        encode_string(&"\\".repeat(16384)),
        Err(StepError::StringTooLong { encoded_len: 32770 })
    );
}

#[test]
fn x2_escapes_count_toward_the_length() {
    // A run of n BMP characters takes 8 + 4n characters; plus 2 quotes.
    // n = 8189 gives 32766; three more ASCII characters make exactly 32769.
    let at = format!("{}aaa", "é".repeat(8189));
    assert_eq!(enc(&at).len(), 32769);

    let over = format!("{}aaaa", "é".repeat(8189));
    assert_eq!(
        encode_string(&over),
        Err(StepError::StringTooLong { encoded_len: 32770 })
    );
}

#[test]
fn control_escapes_count_toward_the_length() {
    // Each control character takes 5 characters: 6553 * 5 + 2 = 32767.
    let at = format!("{}aa", "\n".repeat(6553));
    assert_eq!(enc(&at).len(), 32769);

    let over = format!("{}aaa", "\n".repeat(6553));
    assert_eq!(
        encode_string(&over),
        Err(StepError::StringTooLong { encoded_len: 32770 })
    );
}
