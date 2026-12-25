"""Build the compiled module and put it into ``python/karyo``, for use from this folder."""

import os
import shutil
import subprocess
import sys
from pathlib import Path

DOOR = Path(__file__).resolve().parent.parent
ROOT = DOOR.parent
BUILT = {"win32": "_native.dll", "darwin": "lib_native.dylib"}
MODULE = "_native.pyd" if sys.platform == "win32" else "_native.abi3.so"


def main() -> None:
    target = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target")
    command = ["cargo", "build", "--release", "-p", "karyo-python", *sys.argv[1:]]
    subprocess.run(command, cwd=ROOT, check=True, env={**os.environ, "PYO3_PYTHON": sys.executable})
    built = target / "release" / BUILT.get(sys.platform, "lib_native.so")
    shutil.copy2(built, DOOR / "karyo" / MODULE)


if __name__ == "__main__":
    main()
