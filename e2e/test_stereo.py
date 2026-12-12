"""Stereochemistry kept through a drawing, judged by RDKit."""

from __future__ import annotations

import subprocess

import pytest

from x11 import TARGET

Chem = pytest.importorskip("rdkit.Chem")

MOLECULES = [
    "C[C@H](N)C(=O)O", "C[C@@H](N)C(=O)O", "F[C@](Cl)(Br)I", "F[C@@](Cl)(Br)I",
    "N[C@@H](CO)C(=O)O", "C[C@@H](O)[C@H](O)C", "C[C@@H](O)[C@@H](O)C", "[C@@H](F)(Cl)Br",
    "F/C=C/F", "F/C=C\\F", "C/C=C/C", "C/C=C\\C", "CC/C(C)=C(/Cl)F", "C/C=C/C=C\\C",
    "OC(=O)/C=C\\C(=O)O", "OC(=O)/C=C/C(=O)O", "C[C@H](Cl)/C=C/C", "O[C@H]1CCC[C@@H]1C",
    "C[C@@H]1CC(=O)CCC1", "CC(C)Cc1ccc(cc1)[C@H](C)C(=O)O", "C[C@]12CC[C@@H](O)C[C@H]1CCCC2",
    "OC[C@H]1OC(O)[C@H](O)[C@@H](O)[C@@H]1O",
]


def echo(sources):
    run = subprocess.run(
        [str(TARGET / "examples" / "smiles_echo")],
        input="".join(f"{source}\n" for source in sources),
        capture_output=True,
        text=True,
        check=True,
    )
    return [line.split("\t", 1) for line in run.stdout.splitlines()]


def variants():
    """Each molecule as written here and in several other atom orders."""
    found = []
    for source in MOLECULES:
        molecule = Chem.MolFromSmiles(source)
        found.append(source)
        found.extend(Chem.MolToRandomSmilesVect(molecule, 8, randomSeed=20261212))
    return found


def test_stereochemistry_survives_the_drawing():
    sources = variants()
    answers = echo(sources)
    assert len(answers) == len(sources)
    wrong = []
    for source, (status, written) in zip(sources, answers):
        expected = Chem.CanonSmiles(source)
        got = Chem.CanonSmiles(written) if status == "ok" else written
        if got != expected:
            wrong.append(f"{source} -> {written}")
    assert not wrong, f"{len(wrong)} of {len(sources)} changed:\n" + "\n".join(wrong[:25])
