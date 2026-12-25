//! Atom labels and chemical text as runs of normal, lowered and raised characters.

use crisol_chem_core::{AtomId, Element};

use crate::document::Molecule2D;
use crate::interact::implicit_hydrogens;

/// Where a run sits on its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Script {
    Normal,
    Sub,
    Super,
}

/// Characters written alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub text: String,
    pub script: Script,
}

impl Run {
    fn new(text: impl Into<String>, script: Script) -> Self {
        Self {
            text: text.into(),
            script,
        }
    }
}

/// Where the implied hydrogens of an atom are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HydrogenSide {
    Right,
    Left,
    Below,
    Above,
}

/// The label of one atom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Label {
    /// What stands on the atom, centred on it: its symbol, or the letter of a group that
    /// bonds.
    pub symbol: String,
    /// What is written before the symbol, ending at it.
    pub before: Vec<Run>,
    /// What is written after it.
    pub after: Vec<Run>,
    /// Hydrogens on a line of their own, when there are bonds on both sides.
    pub stacked: Option<(HydrogenSide, Vec<Run>)>,
}

/// The label of `id`, or `None` for a carbon that skeletal drawings leave out.
pub(crate) fn label(molecule: &Molecule2D, id: AtomId) -> Option<Label> {
    let atom = molecule.atom(id)?;
    let charge = charge_run(atom.charge);
    if let Some(text) = atom.label.as_deref().map(str::trim).filter(|label| !label.is_empty()) {
        // A custom label is the whole group (`COOH`, `Ph`, a residue name): the element and
        // its hydrogens would say it twice.
        let mut runs = group_runs(text);
        runs.extend(charge);
        return Some(around_letter(
            runs,
            hydrogen_side(molecule, id, false) == HydrogenSide::Left,
        ));
    }
    let isotope = molecule.isotope(id);
    let neighbours = molecule.neighbors(id);
    let plain_carbon = atom.element.atomic_number() == 6 && atom.charge == 0 && isotope.is_none();
    if plain_carbon && !neighbours.is_empty() {
        return None;
    }
    let symbol = if atom.element == Element::UNKNOWN {
        "?".to_owned()
    } else {
        atom.element.symbol().to_owned()
    };
    let hydrogens = match implicit_hydrogens(molecule, id) {
        0 => Vec::new(),
        1 => vec![Run::new("H", Script::Normal)],
        count => vec![Run::new("H", Script::Normal), Run::new(count.to_string(), Script::Sub)],
    };
    // Alone, water and hydrogen chloride are H2O and HCl, but ammonia is NH3.
    let acid = matches!(atom.element.atomic_number(), 8 | 9 | 16 | 17 | 34 | 35 | 53);
    let side = hydrogen_side(molecule, id, neighbours.is_empty() && acid && atom.charge == 0);
    let mut label = Label {
        symbol,
        before: isotope
            .map(|mass| Run::new(mass.to_string(), Script::Super))
            .into_iter()
            .collect(),
        after: Vec::new(),
        stacked: None,
    };
    match side {
        _ if hydrogens.is_empty() => {}
        HydrogenSide::Right => label.after = hydrogens,
        HydrogenSide::Left => {
            label.before = hydrogens.into_iter().chain(std::mem::take(&mut label.before)).collect();
        }
        side => label.stacked = Some((side, hydrogens)),
    }
    label.after.extend(charge);
    Some(label)
}

/// The label as plain text, as the atom panel and a screen reader show it.
pub(crate) fn plain_text(label: &Label) -> String {
    let join = |runs: &[Run]| runs.iter().map(|run| run.text.as_str()).collect::<String>();
    let mut text = join(&label.before) + &label.symbol;
    if let Some((_, hydrogens)) = &label.stacked {
        text.push_str(&join(hydrogens));
    }
    text.push_str(&join(&label.after));
    text.replace('−', "-")
}

fn charge_run(charge: i8) -> Option<Run> {
    let sign = if charge > 0 { '+' } else { '−' };
    let text = match charge.unsigned_abs() {
        0 => return None,
        1 => sign.to_string(),
        count => format!("{count}{sign}"),
    };
    Some(Run::new(text, Script::Super))
}

/// The side with room for the hydrogens: the first that no bond comes near to, going from
/// the way text reads to the ways that need another line.
fn hydrogen_side(molecule: &Molecule2D, id: AtomId, alone_left: bool) -> HydrogenSide {
    let Some(origin) = molecule.position_2d(id) else {
        return HydrogenSide::Right;
    };
    let bonds = molecule
        .neighbors(id)
        .into_iter()
        .filter_map(|other| molecule.position_2d(other))
        .map(|point| (point[1] - origin[1]).atan2(point[0] - origin[0]))
        .collect::<Vec<_>>();
    if bonds.is_empty() {
        return if alone_left {
            HydrogenSide::Left
        } else {
            HydrogenSide::Right
        };
    }
    let room = |direction: f64| {
        bonds
            .iter()
            .map(|bond| {
                let apart = (bond - direction).rem_euclid(std::f64::consts::TAU);
                apart.min(std::f64::consts::TAU - apart)
            })
            .fold(f64::INFINITY, f64::min)
    };
    let sides = [
        (HydrogenSide::Right, room(0.0)),
        (HydrogenSide::Left, room(std::f64::consts::PI)),
        (HydrogenSide::Below, room(-std::f64::consts::FRAC_PI_2)),
        (HydrogenSide::Above, room(std::f64::consts::FRAC_PI_2)),
    ];
    let enough = 55.0_f64.to_radians();
    sides
        .iter()
        .find(|(_, room)| *room >= enough)
        .or_else(|| sides.iter().max_by(|a, b| a.1.total_cmp(&b.1)))
        .map_or(HydrogenSide::Right, |(side, _)| *side)
}

/// A group such as `CO2Et`: digits after a letter or a bracket are lowered.
fn group_runs(text: &str) -> Vec<Run> {
    let mut runs = Vec::<Run>::new();
    let mut after_letter = false;
    let mut raised = false;
    for character in text.chars() {
        if matches!(character, '_' | '^') {
            raised = character == '^';
            after_letter = true;
            continue;
        }
        let script = match character {
            _ if raised && (character.is_ascii_digit() || matches!(character, '+' | '-')) => Script::Super,
            '0'..='9' if after_letter => Script::Sub,
            _ => Script::Normal,
        };
        if script != Script::Super {
            raised = false;
        }
        after_letter = script != Script::Normal || character.is_alphabetic() || matches!(character, ')' | ']');
        match runs.last_mut().filter(|run| run.script == script) {
            Some(run) => run.text.push(character),
            None => runs.push(Run::new(character, script)),
        }
    }
    runs
}

/// Split a group at the letter that sits on the atom: the first, or the last capital when
/// the bonds are on the right.
fn around_letter(runs: Vec<Run>, from_right: bool) -> Label {
    let capital = |run: &Run| run.text.rfind(|character: char| character.is_uppercase());
    let (index, start) = if from_right {
        runs.iter()
            .enumerate()
            .rev()
            .filter(|(_, run)| run.script == Script::Normal)
            .find_map(|(index, run)| Some((index, capital(run)?)))
            .unwrap_or((0, 0))
    } else {
        (0, 0)
    };
    let Some(run) = runs.get(index) else {
        return Label {
            symbol: String::new(),
            before: Vec::new(),
            after: Vec::new(),
            stacked: None,
        };
    };
    let (before, rest) = run.text.split_at(start);
    let length = rest.chars().next().map_or(0, char::len_utf8);
    let (symbol, after) = rest.split_at(length);
    let part = |text: &str| (!text.is_empty()).then(|| Run::new(text, run.script));
    Label {
        symbol: symbol.to_owned(),
        before: runs[..index].iter().cloned().chain(part(before)).collect(),
        after: part(after)
            .into_iter()
            .chain(runs[index + 1..].iter().cloned())
            .collect(),
        stacked: None,
    }
}

/// `H_2O`, `SO_4^2-` and `C^+` as runs.
///
/// A subscript takes digits only: the bond in `CH_3-CH_3` is not part of it. Signs belong
/// to charges.
pub(crate) fn marked_runs(text: &str) -> Vec<Run> {
    let mut runs = Vec::<Run>::new();
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        let raised = character == '^';
        let accepts = |next: char| next.is_ascii_digit() || (raised && matches!(next, '+' | '-'));
        if (character == '_' || raised) && chars.peek().is_some_and(|next| accepts(*next)) {
            let mut number = String::new();
            while let Some(next) = chars.next_if(|next| accepts(*next)) {
                number.push(if next == '-' { '−' } else { next });
            }
            let script = if raised { Script::Super } else { Script::Sub };
            runs.push(Run::new(number, script));
        } else {
            match runs.last_mut().filter(|run| run.script == Script::Normal) {
                Some(run) => run.text.push(character),
                None => runs.push(Run::new(character, Script::Normal)),
            }
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(runs: &[Run]) -> String {
        runs.iter()
            .map(|run| match run.script {
                Script::Normal => run.text.clone(),
                Script::Sub => format!("_{}", run.text),
                Script::Super => format!("^{}", run.text),
            })
            .collect()
    }

    fn drawn(smiles: &str, symbol: &str) -> String {
        let molecule = crate::parse_smiles(smiles).expect("smiles").to_molecule();
        let atom = molecule
            .atoms
            .iter()
            .find(|atom| atom.element.symbol() == symbol)
            .expect("atom");
        let label = label(&molecule, atom.id).expect("label");
        text(&label.before) + "|" + &label.symbol + "|" + &text(&label.after)
    }

    #[test]
    fn hydrogens_and_charges_are_scripts() {
        assert_eq!(drawn("O", "O"), "H_2|O|");
        assert_eq!(drawn("N", "N"), "|N|H_3");
        assert_eq!(drawn("C", "C"), "|C|H_4");
        assert_eq!(drawn("Cl", "Cl"), "H|Cl|");
        assert_eq!(drawn("[Ca++]", "Ca"), "|Ca|^2+");
        assert_eq!(drawn("[Cl-]", "Cl"), "|Cl|^−");
    }

    #[test]
    fn a_group_sits_on_the_letter_that_bonds() {
        let left = around_letter(group_runs("CO2Et"), false);
        assert_eq!((left.symbol.as_str(), text(&left.after).as_str()), ("C", "O_2Et"));
        let right = around_letter(group_runs("HO2C"), true);
        assert_eq!((right.symbol.as_str(), text(&right.before).as_str()), ("C", "HO_2"));
        assert_eq!(text(&group_runs("(CH2)4")), "(CH_2)_4");
        assert_eq!(text(&group_runs("15N")), "15N");
    }

    #[test]
    fn marked_text_becomes_runs() {
        assert_eq!(text(&marked_runs("SO_4^2-, CH_3-CH_3")), "SO_4^2−, CH_3-CH_3");
        assert_eq!(text(&marked_runs("25 ^oC")), "25 ^oC");
    }
}
