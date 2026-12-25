"""Zips a folder that `scripts/package.sh` assembled, into the folder it lies in:

    python3 scripts/pack.py FOLDER TARGET     the game for TARGET, with its manifest.json, as a .gzl
    python3 scripts/pack.py FOLDER NAME       what gizlet.toml lists as [[assets]] NAME, with its asset.json, as a .gzla

A .gzl names the packs it needs by their hash and size, so they have to lie there before it is made.
Adapted from gizlet/overeaten & gizlet/lights-on (MIT)."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib
import zipfile


def digest(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def write_json(path: Path, data: dict) -> None:
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")


def zipped(folder: Path, output: Path) -> None:
    """Writes CHECKSUMS for everything in `folder` and packs both into `output`."""
    checksums = folder / "CHECKSUMS"
    paths = sorted(path for path in folder.rglob("*") if path.is_file() and path != checksums)
    lines = (f"{digest(path)}  {path.relative_to(folder).as_posix()}\n" for path in paths)
    checksums.write_text("".join(lines), encoding="utf-8", newline="\n")
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED, allowZip64=False) as archive:
        for path in [*paths, checksums]:
            about = zipfile.ZipInfo.from_file(path, path.relative_to(folder).as_posix())
            # Without a date the same files always make the same pack, which nobody has to download twice.
            about.date_time = (1980, 1, 1, 0, 0, 0)
            about.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(about, path.read_bytes())
    print(f"{output}, {output.stat().st_size / 1e6:.1f} MB")


def pack_of(spec: dict, folder: Path, name: str) -> Path:
    return folder / f"{spec['id']}-assets-{name}.gzla"


def pack_assets(spec: dict, folder: Path, asset: dict) -> None:
    write_json(folder / "asset.json", {"schema": 1, "id": spec["id"], "name": asset["name"], "mount": asset["mount"]})
    zipped(folder, pack_of(spec, folder.parent, asset["name"]))


def pack_app(spec: dict, app: Path, package: dict, assets: dict[str, dict]) -> None:
    for control in spec.get("controls", []):
        for action in (control["action"], *control.get("actions", {}).values()):
            if not 0 < len(action) <= 60:
                sys.exit(f"gizlet.toml: the Store refuses an action of {len(action)} characters, 60 at most: {action}")

    target, needed = package["target"], package.get("assets", [])
    manifest = {"schema": 4, "kind": spec["kind"]} if needed else {"schema": 1}
    for key in ("id", "name", "names", "version", "description", "descriptions", "runtime", "color"):
        if key in spec:
            manifest[key] = spec[key]
    for key in ("target", "tier", "entry"):
        manifest[key] = package[key]
    manifest["icon"] = "icon.png"
    for name in needed:
        pack = pack_of(spec, app.parent, name)
        about = {"name": name, "mount": assets[name]["mount"], "sha256": digest(pack), "size": pack.stat().st_size}
        manifest.setdefault("assets", []).append(about)

    command = ["cargo", "metadata", "--locked", "--format-version=1", "--filter-platform", target]
    crates = json.loads(subprocess.check_output(command))["packages"]
    device_input = next(Path(crate["manifest_path"]).parent for crate in crates if crate["name"] == "gizlet-device-input")
    (app / "licenses").mkdir(exist_ok=True)
    shutil.copyfile(device_input / "LICENSE", app / "licenses/gizlet-device-input-MIT.txt")
    shutil.copyfile(spec["icon"], app / manifest["icon"])
    write_json(app / "manifest.json", manifest)
    zipped(app, app.parent / "{id}-{version}-{target}-{tier}.gzl".format(**manifest))


def main() -> None:
    folder, name = Path(sys.argv[1]), sys.argv[2]
    spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))
    assets = {asset["name"]: asset for asset in spec.get("assets", [])}
    if name in assets:
        return pack_assets(spec, folder, assets[name])
    (package,) = (item for item in spec["packages"] if item["target"] == name)
    pack_app(spec, folder, package, assets)


if __name__ == "__main__":
    main()
