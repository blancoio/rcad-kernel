//! Keeps the progress map in README.md and the score in docs/PROGRESS.md in
//! step with the feature table in docs/PROGRESS.md.
//!
//! The table is the only place a state is written. The map and the score are
//! worked out from it here, and a mismatch fails with the text to paste.

use std::path::PathBuf;

const MAP_START: &str = "<!-- progress-map:start -->";
const MAP_END: &str = "<!-- progress-map:end -->";
const SCORE_PREFIX: &str = "Overall score: ";

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Verified,
    Unchecked,
    Partial,
    Broken,
    Missing,
}

impl State {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "verified" => Some(Self::Verified),
            "unchecked" => Some(Self::Unchecked),
            "partial" => Some(Self::Partial),
            "broken" => Some(Self::Broken),
            "missing" => Some(Self::Missing),
            _ => None,
        }
    }

    fn square(self) -> &'static str {
        match self {
            Self::Verified => "🟩",
            Self::Unchecked => "🟨",
            Self::Partial => "🟧",
            Self::Broken => "🟥",
            Self::Missing => "⬜",
        }
    }

    fn weight_in_quarters(self) -> u32 {
        match self {
            Self::Verified => 4,
            Self::Unchecked => 2,
            Self::Partial => 1,
            Self::Broken | Self::Missing => 0,
        }
    }
}

struct Feature {
    area: String,
    state: State,
}

fn repo_file(path: &str) -> String {
    let full = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    std::fs::read_to_string(&full)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", full.display()))
        .replace("\r\n", "\n")
}

/// Rows of the table under `## Features`: `| Area | Feature | Plan | State | Evidence |`.
fn features(progress: &str) -> Result<Vec<Feature>, String> {
    let progress = format!("\n{progress}");
    let section = progress
        .split("\n## Features\n")
        .nth(1)
        .ok_or("no `## Features` section")?;
    let section = section.split("\n## ").next().unwrap_or(section);
    let mut rows = Vec::new();
    for line in section.lines().filter(|l| l.starts_with('|')).skip(2) {
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() != 5 {
            return Err(format!("row does not have 5 cells: {line}"));
        }
        let state = State::parse(cells[3])
            .ok_or_else(|| format!("unknown state `{}` in: {line}", cells[3]))?;
        rows.push(Feature {
            area: cells[0].to_string(),
            state,
        });
    }
    if rows.is_empty() {
        return Err("the feature table has no rows".into());
    }
    Ok(rows)
}

fn map(features: &[Feature]) -> String {
    let mut areas: Vec<(&str, String)> = Vec::new();
    for f in features {
        match areas.iter_mut().find(|(a, _)| *a == f.area) {
            Some((_, squares)) => squares.push_str(f.state.square()),
            None => areas.push((&f.area, f.state.square().to_string())),
        }
    }
    let width = areas
        .iter()
        .map(|(a, _)| a.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::from("```text\n");
    for (area, squares) in areas {
        out.push_str(&format!("{area:<width$}  {squares}\n"));
    }
    out.push_str("```");
    out
}

/// Each area's total weight in quarters and its number of features, in table
/// order.
fn areas(features: &[Feature]) -> Vec<(&str, u32, u32)> {
    let mut areas: Vec<(&str, u32, u32)> = Vec::new();
    for f in features {
        let weight = f.state.weight_in_quarters();
        match areas.iter_mut().find(|(a, _, _)| *a == f.area) {
            Some((_, got, count)) => {
                *got += weight;
                *count += 1;
            }
            None => areas.push((&f.area, weight, 1)),
        }
    }
    areas
}

/// Each area counts the same, however many features it is split into: an
/// area's score is the mean weight of its features, and the overall score is
/// the mean of the areas, as a percent rounded half up.
fn score(features: &[Feature]) -> u32 {
    let areas = areas(features);
    let mean: f64 = areas
        .iter()
        .map(|&(_, got, count)| f64::from(got) / f64::from(4 * count))
        .sum::<f64>()
        / areas.len() as f64;
    (100.0 * mean + 0.5).floor() as u32
}

/// The README's word for an area with `got` quarters over `count` features:
/// Works from 85% up, Mostly works from 60%, Missing at 0, else Partial.
fn label(got: u32, count: u32) -> &'static str {
    let most = 4 * count;
    if 100 * got >= 85 * most {
        "Works"
    } else if 100 * got >= 60 * most {
        "Mostly works"
    } else if got == 0 {
        "Missing"
    } else {
        "Partial"
    }
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let after = text.split_once(start)?.1;
    Some(after.split_once(end)?.0.trim())
}

#[test]
fn readme_map_matches_the_progress_table() {
    let rows = features(&repo_file("docs/PROGRESS.md")).unwrap();
    let readme = repo_file("README.md");
    let found =
        between(&readme, MAP_START, MAP_END).expect("README.md has no progress map markers");
    let want = map(&rows);
    assert_eq!(
        found, want,
        "README.md's progress map is out of date; paste this between the markers:\n{want}"
    );
}

#[test]
fn readme_status_table_matches_each_areas_score() {
    let rows = features(&repo_file("docs/PROGRESS.md")).unwrap();
    let readme = repo_file("README.md");
    for (area, got, count) in areas(&rows) {
        let start = format!("| {area} | ");
        let line = readme
            .lines()
            .find(|l| l.starts_with(&start))
            .unwrap_or_else(|| panic!("README.md's status table has no row for {area}"));
        let found = line[start.len()..].split('|').next().unwrap_or("").trim();
        assert_eq!(found, label(got, count), "README.md's status for {area}");
    }
}

#[test]
fn labels_change_exactly_at_85_and_60_percent() {
    assert_eq!(label(17, 5), "Works");
    assert_eq!(label(67, 20), "Mostly works");
    assert_eq!(label(12, 5), "Mostly works");
    assert_eq!(label(47, 20), "Partial");
    assert_eq!(label(1, 100), "Partial");
    assert_eq!(label(0, 3), "Missing");
    assert_eq!(label(4, 1), "Works");
}

#[test]
fn stated_score_matches_the_progress_table() {
    let progress = repo_file("docs/PROGRESS.md");
    let rows = features(&progress).unwrap();
    let want = format!("{SCORE_PREFIX}{}%", score(&rows));
    let found = progress
        .lines()
        .find(|l| l.starts_with(SCORE_PREFIX))
        .expect("docs/PROGRESS.md has no score line");
    assert_eq!(found.trim_end_matches('.'), want);
}

#[test]
fn score_weights_each_state() {
    let one = |state| Feature {
        area: "a".into(),
        state,
    };
    assert_eq!(score(&[one(State::Verified)]), 100);
    assert_eq!(score(&[one(State::Unchecked)]), 50);
    assert_eq!(score(&[one(State::Partial)]), 25);
    assert_eq!(score(&[one(State::Broken)]), 0);
    assert_eq!(score(&[one(State::Missing)]), 0);
    assert_eq!(score(&[one(State::Partial), one(State::Missing)]), 13);
    assert_eq!(
        score(&[
            one(State::Partial),
            one(State::Missing),
            one(State::Missing)
        ]),
        8
    );
}

#[test]
fn score_counts_each_area_the_same() {
    let rows = vec![
        Feature {
            area: "small".into(),
            state: State::Missing,
        },
        Feature {
            area: "split".into(),
            state: State::Verified,
        },
        Feature {
            area: "split".into(),
            state: State::Verified,
        },
        Feature {
            area: "split".into(),
            state: State::Verified,
        },
    ];
    assert_eq!(score(&rows), 50);
}

#[test]
fn table_with_an_unknown_state_is_refused() {
    let text =
        "## Features\n\n| A | F | P | S | E |\n|---|---|---|---|---|\n| a | f | p | works | e |\n";
    let err = features(text)
        .err()
        .expect("an unknown state must be refused");
    assert!(err.contains("works"), "{err}");
}

#[test]
fn map_groups_features_by_area_in_table_order() {
    let rows = vec![
        Feature {
            area: "STEP".into(),
            state: State::Verified,
        },
        Feature {
            area: "B-rep".into(),
            state: State::Missing,
        },
        Feature {
            area: "STEP".into(),
            state: State::Partial,
        },
    ];
    assert_eq!(map(&rows), "```text\nSTEP   🟩🟧\nB-rep  ⬜\n```");
}
