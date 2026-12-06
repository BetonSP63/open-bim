"""Validate the generated ZIP with upstream XSDs, without vendoring them."""
from io import BytesIO
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZipFile

from lxml import etree

root, tag = sys.argv[1:]
commit = {
    "v2.1": "a0fbab777706b5ac282105f724979e1f8e271e51",
    "v3.0": "5834466b2477ac700d7a61990b4e67ec1005cc68",
}[tag]
schemas = {"bcf.version": "version", "markup.bcf": "markup", ".bcfv": "visinfo"}
if tag == "v3.0":
    schemas["extensions.xml"] = "extensions"

with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp)
    for name in set(schemas.values()) | ({"shared-types"} if tag == "v3.0" else set()):
        member = f"Schemas/{name}.xsd"
        (path / f"{name}.xsd").write_bytes(
            subprocess.check_output(["git", "-C", root, "show", f"{commit}:{member}"])
        )
    with ZipFile(BytesIO(sys.stdin.buffer.read())) as archive:
        counts = dict.fromkeys(schemas.values(), 0)
        for file in archive.namelist():
            kind = schemas.get(file.rsplit("/", 1)[-1]) or schemas.get(Path(file).suffix)
            if kind:
                schema = etree.XMLSchema(etree.parse(path / f"{kind}.xsd"))
                schema.assertValid(etree.fromstring(archive.read(file)))
                counts[kind] += 1
        exact = {"version": 1, "markup": 3, "visinfo": 6}
        if tag == "v3.0":
            exact["extensions"] = 1
        assert counts == exact, counts
