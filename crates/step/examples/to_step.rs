//! Writes the corpus bodies as AP242 STEP files into a directory:
//!
//! ```text
//! cargo run -p step --example to_step -- <directory>
//! ```
//!
//! It writes `square_sheet.stp`, `box.stp` and `cylinder.stp`. The bodies are
//! built in topology's `examples/shared/bodies.rs`, and the options are in
//! `shared/corpus.rs`; `tests/export.rs` builds both the same way and checks
//! the output against the golden files in `tests/golden/`.

#[path = "../../topology/examples/shared/bodies.rs"]
mod bodies;
#[path = "shared/corpus.rs"]
mod corpus;

use numeric::Tolerance;
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let Some(directory) = std::env::args_os().nth(1).map(PathBuf::from) else {
        return Err("usage: to_step <directory>".into());
    };
    std::fs::create_dir_all(&directory)?;

    for (name, build) in bodies::ALL {
        let body = build()?;
        // The exporter does not check the body, so this does.
        body.validate(Tolerance::default())?;
        let text = step::export_body(&body, &corpus::options(name))?;
        let path = directory.join(format!("{name}.stp"));
        std::fs::write(&path, text)?;
        println!(
            "{}: {} vertices, {} edges, {} faces",
            path.display(),
            body.vertices().len(),
            body.edges().len(),
            body.faces().len(),
        );
    }
    Ok(())
}
