"""Second independent reader for the NC corpus: Python `dstvparser`.

Usage: python3 tests/nc_flow/verify.py   (Python >= 3.9, network for pip once)

The script makes a local venv (tests/nc_flow/.venv, or $OPEN_BIM_NC_VENV),
installs dstvparser==0.1.2 from PyPI into it (never vendored in the repo),
reads every tests/fixtures/nc/corpus/*.nc1 with dstvparser.NC1FileParser and
compares what that reader understands with the sibling *.expected.json
(derived from the model by crates/nc/tests/independent_reader.rs):

* header: profile code, length, the section dimensions it maps;
* BO: through round holes (the reader takes 4-field lines only);
* AK: outer contour points, only in files without IK/KA (the reader has
  no IK or KA and appends their lines to the last AK contour).

Blind holes, slots, pockets, IK, SI and KA are outside this reader; they are
covered by the `dstv` crate (Rust test) and the manual checklist in
VERIFICATION.md. Exit code 1 on any mismatch.
"""
import json
import os
import subprocess
import sys
import tempfile
import venv
from pathlib import Path

PACKAGE = "dstvparser==0.1.2"
TOL = 0.01
here = Path(__file__).resolve().parent
root = here.parent.parent
corpus = root / "tests" / "fixtures" / "nc" / "corpus"
env_dir = Path(os.environ.get("OPEN_BIM_NC_VENV", here / ".venv"))


def in_venv():
    try:
        import dstvparser  # noqa: F401
        return True
    except ImportError:
        return False


if not in_venv():
    if sys.version_info < (3, 9):
        sys.exit("Python >= 3.9 is required")
    python = env_dir / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    if not python.exists():
        venv.create(env_dir, with_pip=True)
    subprocess.check_call([str(python), "-m", "pip", "install", "-q", PACKAGE])
    sys.exit(subprocess.call([str(python), str(Path(__file__).resolve())] + sys.argv[1:]))

from importlib.metadata import version  # noqa: E402
from dstvparser.parsers.nc1_file_parser import NC1FileParser  # noqa: E402

# Header dimensions dstvparser maps for NC1 (profile_schemas.py), by name,
# to the DSTV 7 header order of the expected file.
DIMENSIONS = {
    "I": ["height", "width", "flange", "web"],
    "U": ["height", "width", "flange"],
    "L": ["height", "width", "flange"],
}


def near(a, b):
    return abs(a - b) <= TOL + 1e-9


def same_loops(got, loops):
    """The points of one face read in a row, each contour closed by its
    first point, against the expected contours (any start vertex)."""
    for loop in loops:
        n = len(loop)
        part, got = got[: n + 1], got[n + 1:]
        if len(part) != n + 1 or not (near(part[0][0], part[n][0]) and near(part[0][1], part[n][1])):
            return False
        if not any(
            all(near(part[(i + k) % n][0], loop[i][0]) and near(part[(i + k) % n][1], loop[i][1])
                for i in range(n))
            for k in range(n)
        ):
            return False
    return not got


def normalized(text):
    """dstvparser takes the header by position and expects exactly one line
    before the order line (commonly a `**` comment). Comments carry no data
    (DSTV 7, p. 5): keep the first one, drop the others."""
    out, seen = [], False
    for line in text.splitlines():
        if line.startswith("**"):
            if seen:
                continue
            seen = True
        out.append(line)
    return "\n".join(out) + "\n"


def check(path):
    expected = json.loads(path.with_suffix("").with_suffix(".expected.json").read_text("utf-8"))
    text = path.read_text("utf-8")
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / path.name
        copy.write_text(normalized(text), "utf-8")
        part = NC1FileParser(str(copy)).parse()
    if part is None:
        return ["reader returned nothing"], []
    errors, checked = [], []
    header = expected["header"]
    # dstvparser names the DSTV profile code `profile_type` (header line 8).
    if part.profile_type.strip() != header["code"]:
        errors.append(f"profile code {part.profile_type!r} != {header['code']}")
    if not near(part.length, header["length"]):
        errors.append(f"length {part.length} != {header['length']}")
    for name, value in zip(DIMENSIONS.get(header["code"], []), part.dimensions.values()):
        if not near(value, header[name]):
            errors.append(f"header {name} {value} != {header[name]}")
    checked.append("header")

    want = [h for h in expected["holes"] if h["depth"] == 0]
    got = [(h.face, h.x, h.y, h.diameter) for h in part.holes]
    left = list(got)
    for h in want:
        match = next((g for g in left if g[0] == h["face"] and near(g[1], h["x"])
                      and near(g[2], h["y"]) and near(g[3], h["d"])), None)
        if match is None:
            errors.append(f"hole {h} not read; read {got}")
        else:
            left.remove(match)
    if left:
        errors.append(f"unexpected holes {left}")
    checked.append(f"BO {len(want)}")

    blocks = {line[:2] for line in text.splitlines() if line[:1] != " "}
    if blocks & {"IK", "KA"}:
        checked.append("AK skipped (IK/KA in file)")
    else:
        for face in "vouh":
            loops = [c["points"] for c in expected["contours"] if c["face"] == face]
            got = [(p[0], p[1]) for p in getattr(part, f"{face}_contour")]
            if not same_loops(got, loops):
                errors.append(f"AK {face}: read {got}, expected {loops}")
        checked.append(f"AK {len(expected['contours'])}")
    return errors, checked


def main():
    files = sorted(corpus.glob("*.nc1"))
    if not files:
        sys.exit(f"no corpus in {corpus}")
    print(f"dstvparser {version('dstvparser')}, Python {sys.version.split()[0]}")
    failed = 0
    for path in files:
        errors, checked = check(path)
        status = "FAIL" if errors else "ok"
        failed += bool(errors)
        print(f"{status:4} {path.name}: {', '.join(checked)}")
        for e in errors:
            print(f"     {e}")
    print(f"{len(files) - failed}/{len(files)} files read as the model says")
    sys.exit(1 if failed else 0)


main()
