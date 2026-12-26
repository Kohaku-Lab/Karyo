"""Build the wheels for Android, on Linux: ``build_for_android.py [SOURCE] [OUT]``.

Needs maturin, Rust with the targets below, and the NDK in ANDROID_NDK_HOME.
"""

import os
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
API = "24"  # Android 7, the oldest that Chaquopy knows, whose Python most apps have
PAGE = 16 * 1024  # of newer phones; a library laid out for 4 KB does not load there
TARGETS = {"aarch64-linux-android": "arm64_v8a", "x86_64-linux-android": "x86_64"}
# Without it pyo3 asks for the library of one Python, and the wheel would fit that one alone.
ANY_PYTHON = """implementation=CPython
version=3.10
shared=true
abi3=true
suppress_build_script_link_lines=true
"""


def build(target: str, source: Path, out: Path, tools: Path, work: Path) -> None:
    clang = tools / f"{target}{API}-clang"
    settings = work / "pyo3.txt"
    settings.write_text(ANY_PYTHON, "utf-8")
    # Android looks up Python in libpython3.so. Only its name is needed to link.
    stub = work / target
    stub.mkdir()
    name = ["-shared", "-nostdlib", "-Wl,-soname,libpython3.so", "-o", stub / "libpython3.so"]
    subprocess.run([clang, *name, "-x", "c", os.devnull], check=True)
    linked = f"-Wl,-z,max-page-size={PAGE},--no-as-needed,-L{stub},-lpython3"
    under = target.replace("-", "_")
    environment = {
        "ANDROID_API_LEVEL": API,
        "PYO3_CONFIG_FILE": str(settings),
        "RUSTFLAGS": f"-C link-args={linked}",
        f"CARGO_TARGET_{under.upper()}_LINKER": str(clang),
        f"CC_{under}": str(clang),
        f"AR_{under}": str(tools / "llvm-ar"),
    }
    command = ["maturin", "build", "--release", "--locked", "--target", target, "--out", str(out)]
    manifest = ["--manifest-path", str(source / "python/Cargo.toml")]
    subprocess.run([*command, *manifest], check=True, env={**os.environ, **environment})


def check(wheel: Path, tools: Path, work: Path) -> None:
    """What only a phone would find out."""
    with zipfile.ZipFile(wheel) as packed:
        library = packed.extract("karyo/_native.abi3.so", work / wheel.stem)
    said = subprocess.run(
        [tools / "llvm-readelf", "-dlW", library], check=True, capture_output=True, text=True
    ).stdout
    lines = [line.split() for line in said.splitlines()]
    needed = {line[-1].strip("[]") for line in lines if "(NEEDED)" in line}
    pages = {int(line[-1], 16) for line in lines if line[:1] == ["LOAD"]}
    if "libpython3.so" not in needed or any(one.startswith("libpython3.1") for one in needed):
        sys.exit(f"{wheel.name}: is not for every Python, it needs {sorted(needed)}")
    if not pages or min(pages) < PAGE:
        sys.exit(f"{wheel.name}: is laid out for pages of {sorted(pages)} bytes")


def main() -> None:
    source, out = [*map(Path, sys.argv[1:]), *(ROOT, ROOT / "dist")[len(sys.argv) - 1 :]]
    out = out.resolve()
    tools = Path(os.environ["ANDROID_NDK_HOME"], "toolchains/llvm/prebuilt/linux-x86_64/bin")
    with tempfile.TemporaryDirectory() as folder:
        for target, abi in TARGETS.items():
            build(target, source.resolve(), out, tools, Path(folder))
            [wheel] = out.glob(f"karyo-*-cp310-abi3-android_{API}_{abi}.whl")
            check(wheel, tools, Path(folder))
            print(f"{wheel.name}: for every Python, pages of {PAGE} bytes")


if __name__ == "__main__":
    main()
