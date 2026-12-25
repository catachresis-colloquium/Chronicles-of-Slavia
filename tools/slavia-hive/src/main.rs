// SPDX-License-Identifier: AGPL-3.0-or-later
//! Command line front end to the Slavia bee-tree encounter.

mod encounter;

use std::{env, fs, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const USAGE: &str = "slavia-hive --package FILE --observations FILE [--trace FILE]";

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let (mut package, mut observations, mut trace) = (None, None, None);
    while let Some(flag) = args.next() {
        let slot = match flag.to_str() {
            Some("--package") => &mut package,
            Some("--observations") => &mut observations,
            Some("--trace") => &mut trace,
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        };
        if slot
            .replace(PathBuf::from(args.next().ok_or(USAGE)?))
            .is_some()
        {
            return Err(USAGE.into());
        }
    }
    let package = package.ok_or(USAGE)?;
    let observations = observations.ok_or(USAGE)?;
    if package == observations
        || trace.as_ref() == Some(&package)
        || trace.as_ref() == Some(&observations)
    {
        return Err("package and outputs must be distinct files".into());
    }
    let (rows, save) = encounter::run(&fs::read(package)?)?;
    if let Some(path) = trace {
        fs::write(path, save)?;
    }
    fs::write(observations, rows)?;
    Ok(())
}
