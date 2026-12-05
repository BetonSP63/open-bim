#!/usr/bin/env python3
"""Transcribe the standard tables from saved HTML copies into CSV.

Usage: transcribe.py RAW_DIR OUT_DIR

RAW_DIR holds the pages listed in PAGES below, saved as <key>.html (for
example with `curl -L -o RAW_DIR/g8239.html URL`). The pages are not kept in
the repository; their transcription is: OUT_DIR/<reference csv name>.csv with
the printed values (decimal comma replaced by a point, no unit conversion,
no rounding). `compare.py` diffs those transcriptions against the reference
tables. Python 3 standard library only.

Cells the copy prints merged for several sizes ("12Б1 12Б2 | 117,6 120 | 7")
are split by whitespace; a single value is shared by all sizes of the cell.
Anything that cannot be split that way is reported and left out, never
guessed.
"""
import csv
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import html_tables  # noqa: E402

PAGES = {
    "g8239": "https://meganorm.ru/Data1/3/3961/index.htm",
    "g8240": "https://meganorm.ru/Data1/8/8770/index.htm",
    "g8509": "https://meganorm.ru/Data1/3/3969/index.htm",
    "g8510": "https://meganorm.ru/Data1/3/3970/index.htm",
    "g26020": "https://meganorm.ru/Data1/4/4056/index.htm",
    "g57837": "https://meganorm.ru/mega_doc/norm/gost-r_gosudarstvennyj-standart/2/"
    "gost_r_57837-2017_natsionalnyy_standart_rossiyskoy.html",
    "g35087": "https://meganorm.ru/mega_doc/norm_update_04112024/gost_gosudarstvennyj-standart/0/"
    "gost_35087-2024_mezhgosudarstvennyy_standart_dvutavry.html",
    "g30245": "https://meganorm.ru/mega_doc/norm/gost_gosudarstvennyj-standart/4/"
    "gost_30245-2003_mezhgosudarstvennyy_standart_profili_stalnye.html",
    "g10704": "https://meganorm.ru/Data1/4/4010/index.htm",
    "g3262": "https://meganorm.ru/Data1/3/3914/index.htm",
    "g8278": "https://meganorm.ru/Data1/3/3963/index.htm",
    "g19771": "https://meganorm.ru/Data1/4/4042/index.htm",
    "g103": "https://meganorm.ru/Data1/55/55184/index.htm",
    "g19903": "https://meganorm.ru/Data2/1/4293755/4293755668.htm",
    "g8568": "https://meganorm.ru/Data1/3/3971/index.htm",
    "sp16ed": "https://meganorm.ru/mega_doc/norm_update_29032025/pravila/0/"
    "sp_16_13330_2017_svod_pravil_stalnye_konstruktsii.html",
    "g27772": "https://meganorm.ru/mega_doc/norm/gost_gosudarstvennyj-standart/0/"
    "gost_27772-2021_mezhgosudarstvennyy_standart_prokat_dlya.html",
    "sp16i3": "https://meganorm.ru/mega_doc/norm/prikaz/14/"
    "izmenenie_N_3_k_sp_16_13330_2017_snip_II-23-81_stalnye.html",
    # СТО АСЧМ 20-93: two scans of the printed standard with their own OCR
    # layer, saved as PDF and converted with `pdftotext -layout X.pdf X.txt`.
    "sto_rosmet": "https://ros-met.com/wp-content/uploads/2024/01/sto-aschm-20-93.pdf",
    "sto_clo": "https://gost.storage.clo.ru/2/4294849529.pdf",
}

# СТО АСЧМ 20-93: where the two OCR layers disagree, the value that agrees
# with A = m / 0,785 (area, mass) is taken; recorded in sources.md.
STO_RESOLVED = {
    ("18Б2", "area_cm2"): ("23.95", "rosmet 223,95; clo 23,95 = 18,8/0,785"),
    ("35Б2", "mass_kg_m"): ("49.6", "clo 496; rosmet 49,6 = 0,785·63,14"),
    ("50Б2", "area_cm2"): ("101.27", "rosmet 1011,27; clo 101,27 = 79,5/0,785"),
    ("30К1", "area_cm2"): ("110.80", "clo 110.8011; rosmet 110,80 = 87/0,785"),
    ("30К2", "area_cm2"): ("119.78", "clo 9.78; rosmet 119,78 = 94/0,785"),
}

DASHES = {"-", "--", "—", "–", "ѕ", "¾", "...", ""}
problems = []
cleanups = []


def num(s):
    """Printed number with a decimal point, or '' for a dash.

    Stray punctuation around a number in the web copy (".226,66", "13,188'")
    is dropped and reported in `cleanups`; anything else that is not a plain
    number raises ValueError and the caller records it as unreadable."""
    raw = s
    s = s.strip().replace(",", ".").replace("–", "-").replace("−", "-")
    s = s.rstrip("*").strip()
    if s.replace(" ", "") in DASHES or s.replace(" ", "").strip(".") in DASHES:
        return ""
    if not re.fullmatch(r"-?\d+(\.\d+)?", s):
        t = s.strip(" .'`\"")
        if re.fullmatch(r"\d+(\.\d+)?", t):
            cleanups.append(f"{raw!r} -> {t}")
            return t
        raise ValueError(raw)
    return s


def tables(key):
    return html_tables.load(os.path.join(RAW, key + ".html"), False)


def numeric_cells(cells):
    """Drop header text that rowspans pulled into a data row."""
    return [c for c in cells if not re.search(r"[A-Za-zА-Яа-я]", c)]


def split_row(names, cells, where):
    """One merged row -> list of per-size value lists."""
    n = len(names)
    out = [[] for _ in range(n)]
    for c in cells:
        tok = c.split()
        if len(tok) == n:
            vals = tok
        elif len(tok) == 1:
            vals = tok * n
        elif len(tok) == 0:
            vals = [""] * n
        else:
            problems.append(f"{where}: {names} cell {c!r} has {len(tok)} values")
            return None
        for i, v in enumerate(vals):
            out[i].append(v)
    return out


def emit(rows, name_re, columns, where, rename=lambda s: s, extra=None):
    """Rows whose first cell matches name_re -> dicts with columns."""
    out = []
    for r in rows:
        if not r or not re.fullmatch(name_re, r[0].strip()):
            continue
        names = r[0].split()
        cells = numeric_cells(r[1:])
        per = split_row(names, cells, where)
        if per is None:
            continue
        for name, vals in zip(names, per):
            if len(vals) != len(columns):
                problems.append(f"{where}: {name}: {len(vals)} values, {len(columns)} columns")
                continue
            try:
                d = {"designation": rename(name)}
                d.update({c: num(v) for c, v in zip(columns, vals) if c})
            except ValueError as e:
                problems.append(f"{where}: {name}: bad number {e}")
                continue
            if extra:
                d.update(extra)
            out.append(d)
    return out


# Sizes printed wrongly in the web copy, fixed only where the printed area
# and mass prove the right size (evidence in sources.md, «Сверка 1.0»).
DESIGNATION_FIXES = {
    ("channels_bent_gost_8278_83", "160x20x6"): "160x120x6",
    ("angles_unequal_gost_8510_86", "L75x60x5"): "L75x50x5",
    ("angles_unequal_gost_8510_86", "L75x60x6"): "L75x50x6",
    ("angles_unequal_gost_8510_86", "L75x60x7"): "L75x50x7",
    ("angles_unequal_gost_8510_86", "L75x60x8"): "L75x50x8",
    ("angles_unequal_gost_8510_86", "L125x60x7"): "L125x80x7",
    ("angles_unequal_gost_8510_86", "L125x60x8"): "L125x80x8",
    ("angles_unequal_gost_8510_86", "L125x60x10"): "L125x80x10",
    ("angles_unequal_gost_8510_86", "L125x60x12"): "L125x80x12",
}
# Same, for table 2 of ГОСТ 8278: "10x75x4" is 120x75x4 (Ix/Wx = 6.0 cm).
DESIGNATION_FIXES_T2 = {
    ("channels_bent_gost_8278_83", "10x75x4"): "120x75x4",
}


def write(name, rows, columns):
    for r in rows:
        fixes = DESIGNATION_FIXES if r.get("table", "1") == "1" else DESIGNATION_FIXES_T2
        fixed = fixes.get((name, r["designation"]))
        if fixed:
            cleanups.append(f"{name}: {r['designation']} -> {fixed}")
            r["designation"] = fixed
            m = re.fullmatch(r"L?([\d.]+)x([\d.]+)x([\d.]+)", fixed)
            if "B" in r:
                r["B"], r["b"] = m.group(1), m.group(2)
            else:
                r["h"], r["b"] = m.group(1), m.group(2)
    path = os.path.join(OUT, name + ".csv")
    with open(path, "w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, ["designation"] + columns, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: r.get(k, "") for k in ["designation"] + columns})
    print(f"{name}: {len(rows)} rows")


# ---- I-beams and channels --------------------------------------------------

def i_8239():
    cols = ["h", "b", "tw", "tf", "r", "r2", "area_cm2", "mass_kg_m", "Ix_cm4", "Wx_cm3",
            "ix_cm", "Sx_cm3", "Iy_cm4", "Wy_cm3", "iy_cm"]
    rows = emit(tables("g8239")[1], r"\d+", cols, "8239")
    write("i_beams_gost_8239_89", rows, cols)


def channels_8240():
    cols = ["h", "b", "tw", "tf", "r", "r2", "area_cm2", "mass_kg_m", "Ix_cm4", "Wx_cm3",
            "ix_cm", "Sx_cm3", "Iy_cm4", "Wy_cm3", "iy_cm", "z0_cm"]
    ts = tables("g8240")
    rows = []
    for i, series in ((1, "У"), (2, "П"), (3, "Э"), (4, "Л"), (5, "С")):
        t = ts[i]
        letter = "C" if series == "С" else series
        rows += emit(t, r"[\d,]+[аб]?(%s|%s)[аб]?" % (series, letter), cols, f"8240 {series}",
                     rename=lambda s: s.replace(",", ".").replace("C", "С"),
                     extra={"series": series})
    write("channels_gost_8240_97", rows, ["series"] + cols)


def i_26020():
    cols = ["h", "b", "tw", "tf", "r", "area_cm2", "mass_kg_m", "Ix_cm4", "Wx_cm3", "Sx_cm3",
            "ix_cm", "Iy_cm4", "Wy_cm3", "iy_cm"]
    t = tables("g26020")[1]
    fixed = []
    for r in t:
        # The copy repeats one cell (h or the number) in some rows.
        if len(r) == 16 and r[1] == r[0] or len(r) == 16 and r[1] == r[2]:
            r = [r[0]] + r[2:]
        fixed.append(r)
    rows = emit(fixed, r"(\d+Д?[БШК]\d+\s*)+", cols, "26020")
    write("i_beams_gost_26020_83", rows, cols)


def i_parallel(key, out, idx):
    cols = ["h", "b", "tw", "tf", "hw", "bw", "r", "area_cm2", "mass_kg_m", "Ix_cm4", "Wx_cm3",
            "Sx_cm3", "ix_mm", "Iy_cm4", "Wy_cm3", "Sy_cm3", "iy_mm"]
    rows = emit(tables(key)[idx], r"\d+(Д?[БШКС])\d+(,\d+)?", cols, key,
                rename=lambda s: s.replace(",", "."))
    write(out, rows, cols)


def sto_rows(key):
    out = {}
    for line in open(os.path.join(RAW, key + ".txt"), encoding="utf-8"):
        m = re.match(r"\s*(\d{2,3})\s*([БШКб6])\s*([0-9ЗОз])(\S*)\s+(.*)$", line)
        if not m:
            continue
        series = {"6": "Б", "б": "Б"}.get(m.group(2), m.group(2))
        number = m.group(3).replace("З", "3").replace("з", "3").replace("О", "0")
        values = [v.replace(",", ".") for v in re.findall(r"\d+(?:[.,]\d+)?", m.group(5))]
        if len(values) == 14:  # h b s t R A m Ix Wx Sx ix Iy Wy iy
            out[f"{m.group(1)}{series}{number}"] = values[:7]
    return out


def i_sto():
    cols = ["h", "b", "tw", "tf", "r", "area_cm2", "mass_kg_m"]
    main, check = sto_rows("sto_rosmet"), sto_rows("sto_clo")
    rows = []
    for name, vals in main.items():
        d = {"designation": name, "series": re.sub(r"\d", "", name)}
        other = check.get(name)
        for k, c in enumerate(cols):
            v = vals[k]
            if (name, c) in STO_RESOLVED:
                v = STO_RESOLVED[(name, c)][0]
            elif other and float(other[k]) != float(v):
                problems.append(f"СТО АСЧМ {name} {c}: {v} vs {other[k]}")
            d[c] = v
        d["second_ocr"] = "yes" if other else ""
        rows.append(d)
    write("i_beams_sto_ascm_20_93", rows, ["series"] + cols + ["second_ocr"])


# ---- angles --------------------------------------------------------------

def angles_8509():
    cols = ["profile_number", "b", "t", "r", "r2", "area_cm2", "Ix_cm4", "Wx_cm3", "ix_cm",
            "Ix0_cm4", "ix0_cm", "Iy0_cm4", "Wy0_cm3", "iy0_cm", "Ixy_cm4", "z0_cm", "mass_kg_m"]
    rows = []
    for r in tables("g8509")[2]:
        if len(r) != 17 or not re.fullmatch(r"[\d,]+", r[0]):
            continue
        try:
            d = dict(zip(cols, map(num, r)))
        except ValueError as e:
            problems.append(f"8509: {r[:3]}: bad number {e}")
            continue
        d["designation"] = f"L{d['b']}x{d['b']}x{d['t']}"
        rows.append(d)
    write("angles_equal_gost_8509_93", rows, cols)


def angles_8510():
    cols = ["B", "b", "t", "r", "r2", "area_cm2", "Ix_cm4", "Wx_cm3", "ix_cm", "Iy_cm4",
            "Wy_cm3", "iy_cm", "Iu_cm4", "Wu_cm3", "iu_cm", "x0_cm", "y0_cm", "Ixy_cm4",
            "tan_alpha", "mass_kg_m"]
    rows = []
    for r in tables("g8510")[1]:
        if len(r) != 21 or not re.fullmatch(r"[\d,]+/[\d,]+\*?", r[0].strip()):
            continue
        tok = [c.split() for c in r[1:]]
        n = max(len(t) for t in tok)
        for k in range(n):
            vals = []
            for c, t in zip(cols, tok):
                vals.append(t[k] if len(t) == n else (t[0] if len(t) == 1 else ('' if not t else None)))
            if None in vals:
                problems.append(f"8510: {r[0]} cannot split {[len(t) for t in tok]}")
                break
            d = {}
            for c, v in zip(cols, vals):
                try:
                    d[c] = num(v)
                except ValueError:
                    problems.append(f"8510: {r[0]} {c}: unreadable {v!r}")
                    d[c] = "?" + v
            d["profile_number"] = r[0].strip().rstrip("*").replace(",", ".")
            # The asterisk sits on the profile number or on one thickness.
            star = r[0].strip().endswith("*") or vals[cols.index("t")].endswith("*")
            d["on_request"] = "yes" if star else ""
            d["designation"] = f"L{d['B']}x{d['b']}x{d['t']}"
            rows.append(d)
    write("angles_unequal_gost_8510_86", rows, ["profile_number", "on_request"] + cols)


def angles_19771():
    cols = ["b", "t", "r", "n", "area_cm2", "Ix_cm4", "ix_cm", "Ix0_cm4", "ix0_cm", "Iy0_cm4",
            "iy0_cm", "Ix1_cm4", "z0_cm", "mass_kg_m"]
    rows = []
    for table, t in (("1", tables("g19771")[2]), ("2", tables("g19771")[3])):
        b = ""
        for r in t:
            if len(r) != 14 or not re.fullmatch(r"[\d,]*", r[1]) or not r[1]:
                continue
            if r[0].strip():
                b = r[0]
            vals = [b] + r[1:]
            try:
                d = {c: num(v) for c, v in zip(cols, vals)}
            except ValueError as e:
                problems.append(f"19771: {r[:3]}: bad number {e}")
                continue
            d["designation"] = f"L{d['b']}x{d['b']}x{d['t']}"
            d["table"] = table
            rows.append(d)
    write("angles_bent_gost_19771_93", rows, ["table"] + cols)


# ---- bent channels, hollow sections ----------------------------------------

def channels_8278():
    cols = ["h", "b", "t", "r", "n", "n1", "area_cm2", "Ix_cm4", "Wx_cm3", "ix_cm", "Sx_cm3",
            "Iy_cm4", "Wy_cm3", "iy_cm", "x0_cm", "mass_kg_m"]
    # Table 2 (killed steel) repeats most sizes with larger bend radii; the
    # catalogue follows table 1, table 2 is transcribed for the coverage list.
    rows = []
    for idx, table in ((1, "1"), (2, "2")):
        for r in tables("g8278")[idx]:
            r = numeric_cells(r)
            if len(r) != 16 or not re.fullmatch(r"\d+", r[0]):
                continue
            d = {}
            for c, v in zip(cols, r):
                try:
                    d[c] = num(v)
                except ValueError:
                    problems.append(f"8278 t{idx}: {r[:3]} {c}: unreadable {v!r}")
                    d[c] = "?" + v
            d["designation"] = f"{d['h']}x{d['b']}x{d['t']}"
            d["table"] = table
            rows.append(d)
    write("channels_bent_gost_8278_83", rows, ["table"] + cols)


def tubes_30245():
    ts = tables("g30245")
    rows = []
    sq = ["h", "b", "t", "area_cm2", "Ix_cm4", "Wx_cm3", "ix_cm", "mass_kg_m"]
    rc = ["h", "b", "t", "area_cm2", "Ix_cm4", "Wx_cm3", "ix_cm", "Iy_cm4", "Wy_cm3", "iy_cm",
          "mass_kg_m"]
    for idx, cols, shape in ((1, sq, "square"), (2, rc, "rectangular")):
        for r in ts[idx]:
            r = numeric_cells(r)
            if len(r) != len(cols) or not r or not re.fullmatch(r"\d+", r[0]):
                continue
            try:
                d = {c: num(v) for c, v in zip(cols, r)}
            except ValueError as e:
                problems.append(f"30245: {r[:3]}: bad number {e}")
                continue
            if shape == "square":
                d.update(Iy_cm4=d["Ix_cm4"], Wy_cm3=d["Wx_cm3"], iy_cm=d["ix_cm"])
            d["shape"] = shape
            d["designation"] = f"{d['h']}x{d['b']}x{d['t']}"
            rows.append(d)
    write("hollow_sections_gost_30245_2003", rows, ["shape"] + rc)


# ---- pipes, flats, plates --------------------------------------------------

def matrix(key, idxs, row_re, where):
    """Tables 'row size x column size -> mass' (ГОСТ 10704, ГОСТ 103)."""
    cells = []
    ts = tables(key)
    for idx in idxs:
        head = None
        for r in ts[idx]:
            if head is None and len(r) > 2 and all(re.fullmatch(r"\(?[\d,]+\)?", c) for c in r[1:]):
                head = r[1:]
                continue
            if head is None or not re.fullmatch(row_re, r[0].strip()):
                continue
            if len(r) - 1 != len(head):
                problems.append(f"{where} t{idx}: {r[0]}: {len(r) - 1} cells, {len(head)} columns")
                continue
            for h, v in zip(head, r[1:]):
                try:
                    v = num(v)
                except ValueError as e:
                    problems.append(f"{where} t{idx}: {r[0]}×{h}: bad number {e}")
                    continue
                if v:
                    cells.append((num(r[0]), h, v))
    return cells


# Printed sizes that both copies of the 1996 reprint get wrong, with the
# evidence; applied to the transcription and listed in sources.md.
PIPE_FIXES = {
    # The first part of table 1 prints "88" where the continuation prints 83;
    # all six masses equal 0,0246615·t·(83 − t), none fits 88. 88 is not a
    # size of the standard.
    "88": "83",
}


def pipes_10704():
    rows = []
    for d, t, m in matrix("g10704", range(1, 9), r"[\d,]+", "10704"):
        if d in PIPE_FIXES:
            cleanups.append(f"10704: D {d} -> {PIPE_FIXES[d]}")
            d = PIPE_FIXES[d]
        bracket = t.startswith("(")
        t = num(t.strip("()"))
        rows.append({"designation": f"{d}x{t}", "D": d, "t": t, "mass_kg_m": m,
                     "bracketed": "yes" if bracket else ""})
    write("pipes_round_gost_10704_91", rows, ["D", "t", "mass_kg_m", "bracketed"])


def flats_103():
    rows = []
    for b, a, m in matrix("g103", (5, 6), r"\d+", "103"):
        rows.append({"designation": f"{num(a)}x{b}", "t": num(a), "b": b, "mass_kg_m": m})
    write("flats_gost_103_2006", rows, ["t", "b", "mass_kg_m"])


def pipes_3262():
    rows = []
    for r in tables("g3262")[2]:
        if len(r) != 8 or not re.fullmatch(r"\d+", r[0]):
            continue
        dy, d = num(r[0]), num(r[1])
        for k, series in enumerate(("light", "ordinary", "reinforced")):
            t, m = num(r[2 + k]), num(r[5 + k])
            if not t:
                continue
            rows.append({"designation": f"{dy}x{t}", "Dy": dy, "D": d, "t": t,
                         "series": series, "mass_kg_m": m})
    write("pipes_water_gas_gost_3262_75", rows, ["Dy", "D", "t", "series", "mass_kg_m"])


def plates_19903():
    t = tables("g19903")[4]
    row = [r for r in t if r[0].startswith("Толщина")][0]
    vals = [num(v) for v in re.split(r"[;,]\s+", row[1].replace(".", ""))]
    rows = [{"designation": v, "t": v} for v in vals if v]
    write("plates_gost_19903_2015", rows, ["t"])


def checker_8568():
    rows = []
    pattern = None
    for r in tables("g8568")[1]:
        if "Ромбическое" in r[0]:
            pattern = "rhombic"
            continue
        if "Чечевичное" in r[0]:
            pattern = "lentil"
            continue
        if pattern and re.fullmatch(r"[\d,]+", r[0]):
            # Mass of 1 m² is the cell before its tolerance (±10 / ±8 ...).
            masses = [c for c, nxt in zip(r, r[1:]) if re.fullmatch(r"\d+,\d", c)
                      and nxt.startswith("±") and re.fullmatch(r"±\d+", nxt)]
            if len(masses) != 1:
                problems.append(f"8568: {pattern} {r[0]}: masses {masses}")
                continue
            t = num(r[0])
            if any(x["designation"] == f"{pattern} {t}" for x in rows):
                continue
            rows.append({"designation": f"{pattern} {t}", "pattern": pattern, "t": t,
                         "mass_kg_m2": num(masses[0])})
    write("checker_plates_gost_8568_77", rows, ["pattern", "t", "mass_kg_m2"])


# ---- steel grades ----------------------------------------------------------

def thickness_range(text, prev_to):
    """'От 2,0 до 4,0 включ.', 'Св. 10 до 20 включ.', '" 20 " 40 "' (ditto),
    '<= 10', '> 100' -> (from, from inclusive, to). A ditto row continues the
    previous range: its lower bound is inclusive only when it is above the
    previous upper bound (3,9 -> 4,0), not when equal to it (16 -> 16)."""
    t = text.replace(",", ".").strip()
    m = re.fullmatch(r"От ([\d.]+) до ([\d.]+) включ\.", t)
    if m:
        return num(m.group(1)), "yes", num(m.group(2))
    m = re.fullmatch(r'Св\. ([\d.]+) до ([\d.]+) (включ\.|")', t)
    if m:
        return num(m.group(1)), "no", num(m.group(2))
    m = re.fullmatch(r'" ([\d.]+) " ([\d.]+) "', t)
    if m:
        lo = num(m.group(1))
        inclusive = "yes" if prev_to and float(lo) > float(prev_to) else "no"
        return lo, inclusive, num(m.group(2))
    m = re.fullmatch(r"<= ([\d.]+)", t)
    if m:
        return "", "", num(m.group(1))
    m = re.fullmatch(r"> ([\d.]+)", t)
    if m:
        return num(m.group(1)), "no", ""
    raise ValueError(text)


def steels(key="sp16i3", idxs=(4, 5, 6), out="steel_grades"):
    rows = []
    ts = tables(key)
    for idx, table in zip(idxs, ("В.3", "В.4", "В.5")):
        prev = {}
        for r in ts[idx]:
            if len(r) != 6 or not re.fullmatch(r"\d+", r[2].strip()):
                continue
            for g in re.split(r";\s*", r[0].strip()):
                lo, inc, hi = thickness_range(r[1], prev.get(g))
                prev[g] = hi
                rows.append({"designation": f"{g} {table} {lo}{'' if inc != 'no' else '<'}..{hi}",
                             "grade": g, "sp16_table": table, "thickness_text": r[1].strip(),
                             "thickness_from_mm": lo, "thickness_from_inclusive": inc,
                             "thickness_to_mm": hi, "Ryn_MPa": num(r[2]), "Run_MPa": num(r[3]),
                             "Ry_MPa": num(r[4]), "Ru_MPa": num(r[5])})
    write(out, rows, ["grade", "sp16_table", "thickness_text", "thickness_from_mm",
                                 "thickness_from_inclusive", "thickness_to_mm", "Ryn_MPa",
                                 "Run_MPa", "Ry_MPa", "Ru_MPa"])


def gost27772():
    """ГОСТ 27772-2021: tables 4 (flat products), 5 (bars and shapes), Б.2
    (С460) and Б.4 (С690): minimum yield and tensile strengths."""
    rows = []
    ts = tables("g27772")
    for idx, product in ((10, "flat"), (11, "shaped"), (14, "flat"), (16, "flat")):
        prev = {}
        for r in ts[idx]:
            if len(r) < 5 or not re.fullmatch(r"\d+", r[2].strip()):
                continue
            text = re.sub(r'^Св\. ([\d,]+) " ([\d,]+) "$', r'Св. \1 до \2 "', r[1].strip())
            for g in re.split(r",\s*", r[0].strip()):
                lo, inc, hi = thickness_range(text, prev.get(g))
                prev[g] = hi
                run = re.search(r"\d+", r[3]).group(0)
                rows.append({"designation": f"{g} {product} {lo}{'' if inc != 'no' else '<'}..{hi}",
                             "grade": g, "product": product, "thickness_from_mm": lo,
                             "thickness_from_inclusive": inc, "thickness_to_mm": hi,
                             "Ryn_MPa": num(r[2]), "Run_MPa": num(run)})
    write("steel_grades@gost27772", rows, ["grade", "product", "thickness_from_mm",
                                           "thickness_from_inclusive", "thickness_to_mm",
                                           "Ryn_MPa", "Run_MPa"])


if __name__ == "__main__":
    RAW, OUT = sys.argv[1], sys.argv[2]
    os.makedirs(OUT, exist_ok=True)
    for f in (i_8239, channels_8240, i_26020, angles_8509, angles_8510, angles_19771,
              channels_8278, tubes_30245, pipes_10704, flats_103, pipes_3262, plates_19903,
              checker_8568, steels, i_sto):
        f()
    i_parallel("g57837", "i_beams_gost_r_57837_2017", 1)
    i_parallel("g35087", "i_beams_gost_r_57837_2017@gost35087", 2)
    steels("sp16ed", (57, 58, 59), "steel_grades@sp16-2024")
    gost27772()
    for c in cleanups:
        print("CLEANUP", c)
    for p in problems:
        print("PROBLEM", p)
