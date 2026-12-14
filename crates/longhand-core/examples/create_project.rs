//! Create an empty project: `cargo run -p longhand-core --example create_project -- DIR [TITLE]`.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().ok_or("usage: create_project DIR [TITLE]")?;
    let title = args.next().unwrap_or_else(|| "Untitled".into());
    let project = longhand_core::Project::create(&dir, title)?;
    println!("created {}", project.root().display());
    Ok(())
}
