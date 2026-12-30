//! Leaves out the comments and the spaces at the start of lines in the shaders, which the browser
//! would download without a use for them.

use std::{env, fs, io, path::Path};

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=src/shaders");
    let out = env::var_os("OUT_DIR").ok_or(io::ErrorKind::NotFound)?;
    for file in fs::read_dir("src/shaders")? {
        let file = file?;
        let text = fs::read_to_string(file.path())?;
        let lines = text
            .lines()
            .map(|line| line.split("//").next().unwrap_or_default().trim())
            .filter(|line| !line.is_empty());
        let short: String = lines.flat_map(|line| [line, "\n"]).collect();
        fs::write(Path::new(&out).join(file.file_name()), short)?;
    }
    Ok(())
}
