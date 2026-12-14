//! docs/usage.md is doctested from the `topology` crate, which does not
//! depend on `step`, so its "Reading STEP" example is a `text` block there
//! and runs as a doctest in this crate's `//!` docs instead. This keeps the
//! two copies the same.

const USAGE: &str = include_str!("../../../docs/usage.md");
const LIB: &str = include_str!("../src/lib.rs");

/// The lines of the first `text` block after `## Reading STEP`.
fn guide_example() -> Vec<&'static str> {
    let section = &USAGE[USAGE.find("## Reading STEP").expect("the section")..];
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
fn the_guides_reading_example_is_the_crates_doctest() {
    let example = guide_example();
    assert!(example.len() > 5);
    let docs = crate_docs();
    assert!(
        docs.windows(example.len()).any(|w| w == example.as_slice()),
        "docs/usage.md's Reading STEP example differs from the doctest in crates/step/src/lib.rs"
    );
}

/// The lines of every `text` block in the `## Reading STEP` section, in order.
fn guide_examples() -> Vec<Vec<&'static str>> {
    let start = USAGE.find("## Reading STEP").expect("the section");
    let rest = &USAGE[start + "## Reading STEP".len()..];
    let section = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
    section
        .split("```text\n")
        .skip(1)
        .map(|block| {
            block[..block.find("```").expect("the end of the example")]
                .lines()
                .collect()
        })
        .collect()
}

#[test]
fn every_reading_example_in_the_guide_is_a_crate_doctest() {
    let examples = guide_examples();
    // The box, then the open sheet with its boundary.
    assert_eq!(examples.len(), 2);
    let docs = crate_docs();
    for example in &examples {
        assert!(example.len() > 5);
        assert!(
            docs.windows(example.len()).any(|w| w == example.as_slice()),
            "a Reading STEP example in docs/usage.md differs from the doctests in crates/step/src/lib.rs:\n{}",
            example.join("\n")
        );
    }
}
