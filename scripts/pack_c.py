"""The C door as it is published: header, library, the smallest example, the format.

python scripts/pack_c.py BUILT TARGET FOLDER    what cargo built in BUILT, as an archive in FOLDER
"""

import shutil
import sys
import tempfile
from pathlib import Path

from release import ROOT, manifest

SHARED = ("karyo_c.dll", "libkaryo_c.so", "libkaryo_c.dylib")
OTHERS = ("karyo_c.dll.lib", "karyo_c.lib", "libkaryo_c.a")


def main(built: Path, target: str, folder: Path) -> None:
    name = f"karyo-c-{manifest('version')}-{target}"
    libraries = [built / one for one in SHARED + OTHERS if (built / one).is_file()]
    wanted = 3 if "windows" in target else 2
    if len(libraries) != wanted:
        sys.exit(f"{built} has {[one.name for one in libraries]}, {wanted} files are expected")
    with tempfile.TemporaryDirectory() as beside:
        whole = Path(beside, name)
        shutil.copytree(ROOT / "c/include", whole / "include")
        (whole / "lib").mkdir()
        for one in libraries:
            shutil.copy(one, whole / "lib")
        for one in ("LICENSE", "docs/format.md", "c/examples/smallest.c"):
            shutil.copy(ROOT / one, whole)
        folder.mkdir(parents=True, exist_ok=True)
        kind = "zip" if "windows" in target else "gztar"
        archive = shutil.make_archive(str(folder.resolve() / name), kind, beside, name)
    print(f"{Path(archive).stat().st_size / 1e6:6.2f} MB  {Path(archive).name}")
    for one in libraries:
        print(f"{one.stat().st_size / 1e6:6.2f} MB  lib/{one.name}")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]))
