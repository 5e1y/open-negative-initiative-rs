# Research notes

Measures and studies behind what the app does or may do. Each claim is tagged where the note says so: measured on our
files, said by a cited source, or inferred. A note says what was true on its date; the code and `docs/decisions/` say what
is. Notes whose question is closed are in [`docs/archive/`](../archive/README.md).

- [performance.md](performance.md) (French): how to make the app fast, ranked by impact, with sources; the chain, the
  zoom and the studio measured in November and December 2026 (sections 16 to 18). Its parts on Slint are history.
- [build-speed.md](build-speed.md): what an edit costs to build, crate by crate, and why the engine is its own crate.
- [libraw-knobs.md](libraw-knobs.md): every LibRaw knob, what `pinned.c` sets and what each one moves.
- [ffcc/](ffcc/README.md): the learned Auto White Balance, its fitting and its measures.
- `frontier/`: the Fujifilm Frontier SP-3000.
  - [frontier-paper.md](frontier/frontier-paper.md): how its measured table became the paper ONI ships.
  - [recherche-frontier.md](frontier/recherche-frontier.md),
    [analyse-table-frontier.md](frontier/analyse-table-frontier.md) and
    [neutre-et-frontier.md](frontier/neutre-et-frontier.md) (French): the machine, its table taken apart, and the
    "neutral" and "Frontier" value of each parameter of the Look Lab to come.
- [cmy-window.md](cmy-window.md): Prepare's window read on the dye layers, measured on prototypes; a design not
  adopted (#3570).
- [dye-spill.md](dye-spill.md) and `dye-spill/`: the spill a masked negative leaves on a camera scan and one 3 × 3 against
  it; proposed, not adopted (#3650).
- `colour-diagnosis/`: the scripts that compare ONI's virtual film and papers with spektrafilm's full chain.
