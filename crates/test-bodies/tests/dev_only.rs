//! This crate is for tests. No crate may depend on it except as a
//! dev-dependency, or it would become a second modelling API.

use std::path::{Path, PathBuf};

/// The lines of a manifest that mention `test-bodies` outside a
/// dev-dependencies table.
///
/// It refuses any mention it does not know to be harmless, such as one in
/// `[workspace.dependencies]`, so a dependency under another name, a feature or a
/// build-dependency is caught too. It reads lines, not TOML, so it guards against
/// mistakes and not against a manifest written to get past it.
fn misuses(manifest: &str) -> Vec<&str> {
    let mut in_dev = false;
    let mut found = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            let name = header.split(']').next().unwrap_or(header);
            in_dev = name
                .split('.')
                .any(|part| part.trim() == "dev-dependencies");
        }
        let member = line == r#""crates/test-bodies","#;
        if line.contains("test-bodies") && !in_dev && !member {
            found.push(line);
        }
    }
    found
}

/// Every `Cargo.toml` under `directory`, except in build output and hidden
/// directories.
fn manifests(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        let (path, name) = (entry.path(), entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            if name != "target" && !name.to_string_lossy().starts_with('.') {
                manifests(&path, found);
            }
        } else if name == "Cargo.toml" {
            found.push(path);
        }
    }
}

#[test]
fn no_crate_depends_on_this_one_except_for_its_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    manifests(&root, &mut paths);

    // Every member's manifest was found, so none can have been skipped.
    let workspace = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let members: Vec<_> = workspace
        .lines()
        .filter_map(|line| line.trim().strip_prefix("\"crates/")?.strip_suffix("\","))
        .collect();
    assert!(members.contains(&"test-bodies"));
    for member in members {
        let path = root.join("crates").join(member).join("Cargo.toml");
        assert!(paths.contains(&path), "{}", path.display());
    }

    for path in paths {
        let text = std::fs::read_to_string(&path).unwrap();
        let mut found = misuses(&text);
        if path.ends_with("crates/test-bodies/Cargo.toml") {
            assert_eq!(found, [r#"name = "test-bodies""#]);
            found.clear();
        }
        assert!(found.is_empty(), "{}: {found:?}", path.display());
    }
}

#[test]
fn only_dev_dependencies_are_allowed() {
    let line = r#"test-bodies = { path = "../test-bodies" }"#;
    for table in [
        "dev-dependencies",
        "dev-dependencies.test-bodies",
        "target.'cfg(unix)'.dev-dependencies",
    ] {
        assert!(
            misuses(&format!("[{table}]\n{line}\n")).is_empty(),
            "{table}"
        );
    }
    for table in [
        "dependencies",
        "build-dependencies",
        "workspace.dependencies",
        "target.'cfg(unix)'.dependencies",
        "features",
    ] {
        // Also straight after a table where it is allowed.
        let text = format!("[dev-dependencies]\n{line}\n[{table}] # here\n{line}\n");
        assert_eq!(misuses(&text), [line], "{table}");
    }
    // As a table of its own, and under another name.
    let own = "[dependencies.test-bodies]\nworkspace = true";
    assert_eq!(misuses(own), ["[dependencies.test-bodies]"]);
    let renamed = "[dependencies]\nbodies = { path = \"../test-bodies\" }";
    assert_eq!(misuses(renamed).len(), 1);
}
