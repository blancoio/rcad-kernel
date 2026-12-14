//! docs/usage.md is doctested from the `topology` crate, which does not
//! depend on `kernel`, so its "Change reports" example is a `text` block there
//! and runs as a doctest in this crate's `//!` docs instead. This keeps the
//! two copies the same.

const USAGE: &str = include_str!("../../../docs/usage.md");
const LIB: &str = include_str!("../src/lib.rs");

/// The lines of the first `text` block after `## Change reports`.
fn guide_example() -> Vec<&'static str> {
    let section = &USAGE[USAGE.find("## Change reports").expect("the section")..];
    let start = section.find("```text\n").expect("the example") + "```text\n".len();
    let end = start
        + section[start..]
            .find("```")
            .expect("the end of the example");
    section[start..end].lines().collect()
}

/// The crate docs, without their `//!` markers.
fn crate_docs() -> Vec<&'static str> {
    LIB.lines()
        .filter_map(|line| line.strip_prefix("//!"))
        .map(|line| line.strip_prefix(' ').unwrap_or(line))
        .collect()
}

#[test]
fn the_guides_report_example_is_the_crates_doctest() {
    let example = guide_example();
    assert!(example.len() > 10);
    let docs = crate_docs();
    assert!(
        docs.windows(example.len()).any(|w| w == example.as_slice()),
        "docs/usage.md's Change reports example differs from the doctest in crates/kernel/src/lib.rs"
    );
}
