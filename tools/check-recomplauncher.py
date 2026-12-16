"""Check the portable RecompLauncher package contract."""
import argparse
import json
from pathlib import Path
import zipfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--schema", type=Path, required=True)
parser.add_argument("--windows-zip", type=Path)
args = parser.parse_args()
from jsonschema.validators import validator_for

manifest_path = root / "recomplauncher.json"
manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
schema = json.loads(args.schema.read_text(encoding="utf-8"))
validator_for(schema)(schema).validate(manifest)
assert manifest["repo"] == "pietrondo/trivarda"
assert manifest["prepare"]["args"] == ["prepare", "--game={input:game}"]
assert "keeps_copy" not in manifest["prepare"], "Play reads game files from the original folder"
assert manifest["start"]["args"] == ["play", "--game={input:game}"], "Play must open a visible game window"
assert manifest["start"]["program"] == manifest["prepare"]["program"] == ["s3-launcher.exe", "s3-launcher", "usr/bin/s3-launcher"]
if args.windows_zip:
    with zipfile.ZipFile(args.windows_zip) as archive:
        files = [Path(name) for name in archive.namelist() if not name.endswith("/")]
        expected = {"s3-launcher.exe", "recomplauncher.json", "README.md", "LICENSE",
                    "CREDITS.md", "PRIVACY.md", "LEGAL.md"}
        assert len(files) == len(expected) and {f.name for f in files} == expected
        assert len({f.parent for f in files}) == 1, "Manifest must be next to the executable"
        packaged = next(f for f in files if f.name == "recomplauncher.json")
        assert json.loads(archive.read(packaged.as_posix())) == manifest
print("RecompLauncher contract checks passed")
