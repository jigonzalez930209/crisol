"""SMILES written by this crate, judged by an independent toolkit (RDKit)."""

from __future__ import annotations

import subprocess

import pytest

from x11 import TARGET

Chem = pytest.importorskip("rdkit.Chem")

MOLECULES = [
    "C", "CC(C)C", "CC(=O)O", "CC(C)(C)O", "C=CC#N", "C1CCCCC1", "C1=CCCCC1", "C12CC1CC2",
    "c1ccccc1", "Cc1ccccc1", "c1ccc(-c2ccccc2)cc1", "c1ccc2ccccc2c1", "c1cc[nH]c1", "c1ccncc1",
    "c1ccoc1", "c1ccsc1", "Oc1ccccc1C(=O)O", "CC(=O)Oc1ccccc1C(=O)O", "CN1C=NC2=C1C(=O)N(C)C(=O)N2C",
    "Cn1cnc2c1c(=O)n(C)c(=O)n2C", "CC(C)Cc1ccc(cc1)C(C)C(=O)O", "CC(=O)Nc1ccc(O)cc1",
    "NCC(=O)O", "[NH4+].[O-]C(=O)C", "C[N+](C)(C)CCO", "[O-][N+](=O)c1ccccc1", "[Na+].[Cl-]",
    "ClC(Cl)(Cl)Cl", "FS(F)(F)(F)(F)F", "O=P(O)(O)O", "CS(=O)(=O)N", "BrCCBr", "[Fe+2]",
    "[13CH4]", "[2H]O[2H]", "[13cH]1ccccc1O", "CC([2H])([2H])O", "[15NH4+]", "[18O]=C=[18O]",
    "[14CH3]C(=O)[O-]", "[131I]c1ccc(O)cc1", "c1cc[15nH]c1", "[99Tc+4]", "[H+]", "[Li+].[BH4-]", "[Mg+2].[Cl-].[Cl-]",
    "C12C3C4C1C5C4C3C25", "C1CC12CCC3(CC2)CC3", "c1ccc2c(c1)[nH]c1ccccc12",
    "OC[C@H]1OC(O)[C@H](O)[C@@H](O)[C@@H]1O".replace("@", ""),
    "CC(C)CCCC(C)C1CCC2C3CC=C4CC(O)CCC4(C)C3CCC12C",
    "CN(C)CCCN1c2ccccc2Sc2ccc(Cl)cc21",
]


# Stereochemistry is not kept, so it is left out of the sources.
def variants() -> list[str]:
    """Each molecule as written here and in several other atom orders."""
    found = []
    for source in MOLECULES:
        molecule = Chem.MolFromSmiles(source)
        found.append(source)
        found.extend(Chem.MolToRandomSmilesVect(molecule, 12, randomSeed=20261212))
    return found


def test_what_is_written_is_the_molecule_that_was_read():
    sources = variants()
    run = subprocess.run(
        [str(TARGET / "examples" / "smiles_echo")],
        input="".join(f"{source}\n" for source in sources),
        capture_output=True,
        text=True,
        check=True,
    )
    answers = [line.split("\t", 1) for line in run.stdout.splitlines()]
    assert len(answers) == len(sources)
    wrong = []
    for source, (status, written) in zip(sources, answers):
        expected = Chem.MolToSmiles(Chem.MolFromSmiles(source), isomericSmiles=True)
        parsed = Chem.MolFromSmiles(written) if status == "ok" else None
        if parsed is None or Chem.MolToSmiles(parsed, isomericSmiles=True) != expected:
            wrong.append(f"{source} -> {status} {written}")
    assert not wrong, f"{len(wrong)} of {len(sources)}:\n" + "\n".join(wrong[:25])
