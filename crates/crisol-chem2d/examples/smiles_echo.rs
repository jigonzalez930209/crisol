//! Read one SMILES per line and write it back as this crate spells it, for comparison
//! with other toolkits: `ok<TAB>smiles` or `error<TAB>reason`.
//!
//! ```bash
//! echo 'Cc1ccccc1' | cargo run -p crisol-chem2d --example smiles_echo
//! ```

use std::io::{BufRead, Write};

use crisol_chem2d::smiles::{parse_smiles, to_smiles};

fn main() -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        match parse_smiles(line?.trim()) {
            Ok(graph) => writeln!(out, "ok\t{}", to_smiles(&graph.to_molecule().into_core()))?,
            Err(error) => writeln!(out, "error\t{error}")?,
        }
    }
    Ok(())
}
