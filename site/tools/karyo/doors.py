"""Runs the pieces in Rust, TypeScript and C against the packages on crates.io, npm and GitHub, or with
`--here` against those that were built in the checkout of `LIBRARY`.

Each door gives what `run.py` keeps of it. Its five moments have to end like those of Python.
"""

import io
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

SITE = Path(__file__).resolve().parents[2]
CODE = SITE / "src/snippets/karyo"
# Where the smallest agents are: another checkout of Karyo, or the one around the site.
LIBRARY = Path(os.environ.get("KARYO_LIBRARY", SITE.parent))
HERE = "--here" in sys.argv
RELEASES = "https://github.com/Kohaku-Lab/Karyo/releases/download"
SECRET = re.compile(r"(KEY|TOKEN|SECRET|PASSWORD)$", re.I)
BUILD = {key: value for key, value in os.environ.items() if not SECRET.search(key)}
CASES = ("say", "order", "stop", "back", "power")


def ran(command, folder, env=None):
    command = [str(shutil.which(str(command[0])) or command[0]), *map(str, command[1:])]
    done = subprocess.run(command, cwd=folder, env=env or BUILD, capture_output=True, text=True, encoding="utf-8", timeout=900)
    if done.returncode:
        sys.exit(f"{command}\n{done.stdout}{done.stderr}")
    return done.stdout


def smallest(path):
    """The smallest agent, as the library has it."""
    return (LIBRARY / path).read_text("utf-8")


def pieces(home, command, first, parts, service, cases):
    """What each piece prints. `command(name)`: how it is started; `first`: the smallest agent."""

    def folder(name):
        (home / f"in-{name}").mkdir()
        return home / f"in-{name}"

    out = {"hero": json.loads(ran(command("hero"), folder("hero")))}
    out["first"] = {"code": first, "printed": ran(command("smallest"), folder("smallest"))}
    with service() as env:
        out["size"] = ran(command("clerk"), folder("clerk"), BUILD | env)
    out["docs"] = {"rules": ran(command("rules"), folder("rules"))}
    out["parts"] = {name: ran(command(f"part_{name}"), folder(name)) for name in parts}
    for name in CASES:
        for which in ("home", "karyo"):
            there = folder(f"{name}-{which}")
            if name == "power":
                ran([*command("cases"), name, which, "begin"], there)
            last = ran([*command("cases"), name, which, *(["again"] if name == "power" else [])], there)
            if json.loads(last) != cases[name][which]:
                sys.exit(f"{command('cases')} {name} {which} ends differently:\n{last}")
    return out


def rust(home, service, cases):
    work = home / "rust"
    shutil.copytree(CODE / "rust", work, ignore=shutil.ignore_patterns("target", "Cargo.lock"))
    first = smallest("rust/examples/smallest.rs")
    (work / "src/bin/smallest.rs").write_text(first, "utf-8")
    own = ["--config", f"patch.crates-io.karyo.path='{(LIBRARY / 'rust').as_posix()}'"] if HERE else []
    ran(["cargo", "build", "--quiet", "--target-dir", home / "target", *own], work)
    version = re.search(r'name = "karyo"\nversion = "(.+?)"', (work / "Cargo.lock").read_text("utf-8"))[1]
    parts = sorted(file.stem.removeprefix("part_") for file in (work / "src/bin").glob("part_*.rs"))
    return {"version": version} | pieces(work, lambda name: [home / "target/debug" / name], first, parts, service, cases)


def typescript(home, service, cases):
    """In a project as `npm init -y` makes it: "type" is "commonjs"."""
    work = home / "typescript"
    shutil.copytree(CODE / "typescript", work, ignore=shutil.ignore_patterns("node_modules", "package-lock.json"))
    first = smallest("wasm/examples/smallest.ts")
    (work / "smallest.mts").write_text(first, "utf-8")
    if HERE:
        needs = json.loads((work / "package.json").read_text("utf-8"))
        needs["dependencies"]["@kohaku-lab/karyo"] = f"file:{(LIBRARY / 'wasm').as_posix()}"
        (work / "package.json").write_text(json.dumps(needs), "utf-8")
    ran(["npm", "install", "--install-links", "--no-audit", "--no-fund"], work)
    ran(["node", "node_modules/typescript/bin/tsc"], work)
    version = json.loads((work / "node_modules/@kohaku-lab/karyo/package.json").read_text("utf-8"))["version"]
    parts = sorted(file.stem for file in (work / "parts").glob("*.mts"))

    def command(name):
        return ["node", work / (name.replace("part_", "parts/") + ".mts")]

    return {"version": version} | pieces(work, command, first, parts, service, cases)


def c(home, version):
    """The example that comes with the library, built with it."""
    machine = {"AMD64": "x86_64", "arm64": "aarch64", "ARM64": "aarch64"}.get(platform.machine(), platform.machine())
    system = {"Windows": "pc-windows-msvc", "Darwin": "apple-darwin", "Linux": "unknown-linux-gnu"}[platform.system()]
    name = f"karyo-c-{version}-{machine}-{system}"
    end = "zip" if system.endswith("msvc") else "tar.gz"
    released = (LIBRARY / "dist").as_uri() if HERE else f"{RELEASES}/v{version}"
    with urllib.request.urlopen(f"{released}/{name}.{end}") as answer:
        packed = io.BytesIO(answer.read())
    work = home / "c"
    if end == "zip":
        zipfile.ZipFile(packed).extractall(work)
    else:
        tarfile.open(fileobj=packed).extractall(work, filter="data")
    work = work / name
    library = next(file for file in (work / "lib").iterdir() if file.suffix in (".dll", ".so", ".dylib"))
    shutil.copy(library, work)
    ran([shutil.which("cc") or "gcc", "-std=c11", "-Iinclude", "smallest.c", library.name, "-Wl,-rpath,.", "-o", "smallest.exe"], work)
    return {"version": version, "code": (work / "smallest.c").read_text("utf-8"), "smallest": ran([work / "smallest.exe"], work)}
