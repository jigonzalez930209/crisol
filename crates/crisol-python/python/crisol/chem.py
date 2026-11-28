"""Chemistry data for the Python layer: molecules, reactions, and spectra.

The native model is `crisol-chem-core`; these dataclasses are the JSON-friendly Python
shape used by notebooks and host specs.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any


@dataclass
class Atom:
    element: str
    position: tuple[float, float, float] = (0.0, 0.0, 0.0)
    charge: int = 0


@dataclass
class Bond:
    a: int
    b: int
    order: str = "single"


@dataclass
class Molecule:
    atoms: list[Atom] = field(default_factory=list)
    bonds: list[Bond] = field(default_factory=list)

    def to_spec(self) -> dict[str, Any]:
        return {
            "atoms": [atom.__dict__ for atom in self.atoms],
            "bonds": [bond.__dict__ for bond in self.bonds],
        }


@dataclass
class Reaction:
    id: str
    reactants: list[str] = field(default_factory=list)
    products: list[str] = field(default_factory=list)
    agents: list[str] = field(default_factory=list)
    conditions: dict[str, str] = field(default_factory=dict)


@dataclass
class Spectrum:
    kind: str
    units: str
    peaks: list[tuple[float, float, str | None]] = field(default_factory=list)


def molecule(*atoms: Atom, bonds: list[Bond] | None = None) -> Molecule:
    """Build a molecule from atoms and optional bonds."""
    return Molecule(list(atoms), list(bonds or []))


def reaction(
    id: str,
    reactants: list[str],
    products: list[str],
    *,
    agents: list[str] | None = None,
    conditions: dict[str, str] | None = None,
) -> Reaction:
    """Build a reaction step."""
    return Reaction(id, list(reactants), list(products), list(agents or []), dict(conditions or {}))


def spectrum(kind: str, units: str, peaks: list[tuple[float, float, str | None]] | None = None) -> Spectrum:
    """Build an NMR/IR/MS/UV spectrum."""
    return Spectrum(kind, units, list(peaks or []))
