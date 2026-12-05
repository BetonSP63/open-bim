#!/usr/bin/env python3
"""Row-by-row comparison of data/reference/*.csv with the transcriptions of
the primary sources in data/reference/tools/primary/ (see transcribe.py).

Usage: compare.py [--verbose]

For every table it prints: rows in the source, rows in the CSV, common rows,
values compared, value mismatches, designations only in the source and only in
the CSV. A value matches when both numbers are equal after the unit
conversion listed in COLUMNS (the CSV writes 12 for the printed 12,0).
Every mismatch must be explained in the CSV row's notes (see documented());
the script exits with status 1 otherwise.
Python 3 standard library only.
"""
import csv
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.dirname(HERE)
PRIMARY = os.path.join(HERE, "primary")

PROFILE = ["h", "b", "B", "tw", "tf", "t", "r", "r2", "area_cm2", "mass_kg_m", "Ix_cm4",
           "Wx_cm3", "Sx_cm3", "ix_cm", "Iy_cm4", "Wy_cm3", "Sy_cm3", "iy_cm", "Iu_cm4",
           "Wu_cm3", "iu_cm", "Ix0_cm4", "ix0_cm", "Iy0_cm4", "Wy0_cm3", "iy0_cm", "Ix1_cm4",
           "z0_cm", "x0_cm", "y0_cm", "tan_alpha", "D", "Dy", "mass_kg_m2", "Ryn_MPa",
           "Run_MPa", "Ry_MPa", "Ru_MPa", "thickness_from_mm", "thickness_to_mm"]
TEXT = ["series", "shape", "on_request", "thickness_from_inclusive", "pattern"]

# csv name -> {csv column: (transcription column, factor)} beyond same names.
COLUMNS = {
    "i_beams_gost_r_57837_2017": {"ix_cm": ("ix_mm", 0.1), "iy_cm": ("iy_mm", 0.1)},
}


def norm_number(m):
    return repr(float(m.group(0))).removesuffix(".0")


def key(name, row):
    if name == "steel_grades":
        inc = "<" if row["thickness_from_inclusive"] == "no" else ""
        return (f"{row['grade']} {row['sp16_table']} "
                f"{norm(row['thickness_from_mm'])}{inc}..{norm(row['thickness_to_mm'])}")
    if name == "plates_gost_19903_2015":
        return norm(row["t"])
    if name == "checker_plates_gost_8568_77":
        return f"{row['pattern']} {norm(row['t'])}"
    return re.sub(r"\d+(\.\d+)?", norm_number, row["designation"])


def norm(v):
    return re.sub(r"\d+(\.\d+)?", norm_number, v) if v else ""


def load(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def compare(name, verbose=False):
    """name: transcription file stem, '<csv>' or '<csv>@<other source>'."""
    base = name.split("@")[0]
    ours = load(os.path.join(REF, base + ".csv"))
    src = load(os.path.join(PRIMARY, name + ".csv"))
    a = {key(base, r): r for r in ours}
    b = {}
    for r in src:
        # Only table 1 of ГОСТ 8278 / ГОСТ 19771 is a source of the CSV;
        # table 2 serves the coverage list.
        if r.get("table", "1") != "1":
            continue
        b.setdefault(key(base, r), r)
    conv = COLUMNS.get(base, {})
    compared, mismatches, unreadable = 0, [], []
    for k in a:
        if k not in b:
            continue
        for col in PROFILE + TEXT:
            if col not in a[k]:
                continue
            scol, factor = conv.get(col, (col, 1.0))
            if scol not in b[k]:
                continue
            x, y = a[k][col].strip(), b[k][scol].strip()
            if y.startswith("?"):
                unreadable.append((k, col, x, y))
                continue
            if x == "" and y == "":
                continue
            compared += 1
            if col in TEXT:
                ok = x == y
            else:
                try:
                    ok = x != "" and y != "" and abs(float(x) - float(y) * factor) <= 1e-9 * max(
                        1.0, abs(float(x)))
                except ValueError:
                    ok = False
            if not ok:
                mismatches.append((k, col, x, y))
    only_src = [k for k in b if k not in a]
    only_csv = [k for k in a if k not in b]
    return {"name": name, "src": len(b), "csv": len(a), "common": len(set(a) & set(b)),
            "compared": compared, "mismatches": mismatches, "unreadable": unreadable,
            "only_src": only_src, "only_csv": only_csv}


HINTS = {"mass_kg_m": ("масс", "mass"), "mass_kg_m2": ("масс", "mass"),
         "area_cm2": ("площад", "area", "a ")}


def documented(row, col, printed):
    """A mismatch is resolved when the CSV row's notes speak about the column
    (its name, e.g. "Iy", or the printed value)."""
    notes = row.get("notes", "").lower()
    if not notes:
        return False
    # r2 is the standard's second radius, written "r" next to "R".
    base = {"r2": "r"}.get(col, col.split("_")[0].lower())
    words = re.findall(r"[a-zа-я0-9]+", notes)
    if base in words or any(h in notes for h in HINTS.get(col, ())):
        return True
    p = printed.lstrip("?")
    return bool(p) and (p in notes or p.replace(".", ",") in notes)


def main():
    verbose = "--verbose" in sys.argv
    unresolved = 0
    # steel_grades@gost27772 has other thickness steps: see steel_27772.py.
    names = sorted(f[:-4] for f in os.listdir(PRIMARY) if f.endswith(".csv")
                   and "@gost27772" not in f and os.path.exists(os.path.join(REF, f[:-4].split("@")[0] + ".csv")))
    for n in names:
        r = compare(n, verbose)
        print(f"## {n}: source {r['src']}, csv {r['csv']}, common {r['common']}, "
              f"values {r['compared']}, mismatches {len(r['mismatches'])}, "
              f"unreadable {len(r['unreadable'])}, only source {len(r['only_src'])}, "
              f"only csv {len(r['only_csv'])}")
        if verbose:
            for k, c, x, y in r["mismatches"]:
                print(f"   MISMATCH {k} {c}: csv {x} / source {y}")
        base = n.split("@")[0]
        rows = {key(base, row): row for row in load(os.path.join(REF, base + ".csv"))}
        for k, c, x, y in r["mismatches"]:
            if not documented(rows[k], c, y):
                unresolved += 1
                print(f"   UNRESOLVED {k} {c}: csv {x} / source {y} (no word in notes)")
            for k, c, x, y in r["unreadable"]:
                print(f"   UNREADABLE {k} {c}: csv {x} / source {y}")
            if r["only_src"]:
                print("   ONLY SOURCE", " ".join(r["only_src"]))
            if r["only_csv"]:
                print("   ONLY CSV", " ".join(r["only_csv"]))
    if unresolved:
        print(f"{unresolved} mismatches are not explained in the CSV notes")
        sys.exit(1)


if __name__ == "__main__":
    main()
