#!/usr/bin/env python3
"""Compare the СП 16 табл. В.3 rows of steel_grades.csv with the minimum
yield and tensile strengths of ГОСТ 27772-2021 (primary/steel_grades@gost27772.csv).

Usage: steel_27772.py [--verbose]

СП 16 табл. В.3 is the design table and stays the source of steel_grades.csv;
it was written against ГОСТ 27772-2015, so thickness steps and some values
differ from the 2021 edition. For every В.3 row the script looks for a
ГОСТ 27772-2021 row of the same grade whose thickness range overlaps it and
reports whether Ryn and Run equal σт and σв there. Informational: exit 0.
Python 3 standard library only.
"""
import csv
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.dirname(HERE)


def load(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def span(r):
    lo = float(r["thickness_from_mm"] or 0)
    hi = float(r["thickness_to_mm"] or 1e9)
    return lo, hi


def overlaps(a, b):
    (a0, a1), (b0, b1) = span(a), span(b)
    return min(a1, b1) - max(a0, b0) > 1e-9


def main():
    verbose = "--verbose" in sys.argv
    ours = [r for r in load(os.path.join(REF, "steel_grades.csv")) if r["sp16_table"] == "В.3"]
    gost = load(os.path.join(HERE, "primary", "steel_grades@gost27772.csv"))
    same, differ, absent = 0, [], []
    for r in ours:
        cand = [g for g in gost if g["grade"] == r["grade"] and overlaps(r, g)]
        if not cand:
            absent.append(r)
            continue
        if any(g["Ryn_MPa"] == r["Ryn_MPa"] and g["Run_MPa"] == r["Run_MPa"] for g in cand):
            same += 1
        else:
            differ.append((r, cand))
    print(f"В.3 rows {len(ours)}: equal to ГОСТ 27772-2021 {same}, differ {len(differ)}, "
          f"grade or thickness not in ГОСТ 27772-2021 {len(absent)}")
    if verbose:
        for r, cand in differ:
            got = "; ".join(f"{g['product']} {g['thickness_from_mm']}..{g['thickness_to_mm']}: "
                            f"{g['Ryn_MPa']}/{g['Run_MPa']}" for g in cand)
            print(f"   DIFFER {r['grade']} {r['thickness_from_mm']}..{r['thickness_to_mm']} "
                  f"СП 16 {r['Ryn_MPa']}/{r['Run_MPa']} — ГОСТ 27772-2021 {got}")
        for r in absent:
            print(f"   ABSENT {r['grade']} {r['thickness_from_mm']}..{r['thickness_to_mm']}")


if __name__ == "__main__":
    main()
