"""What the workflows ask of a release: may it be published, the README for PyPI, the files.

python scripts/release.py may-publish REF [--asked]   the version, and whether REF publishes it
python scripts/release.py readme FILE COMMIT          whole addresses in this README
python scripts/release.py check FOLDER                the wheels and the source distribution in it
python scripts/release.py version X.Y.Z                writes the version wherever it stands
python scripts/release.py notes VERSION               what CHANGELOG.md says of it
python scripts/release.py plan [--every] [--private] [--mac]  what CI builds and tries, and where
"""

import json
import re
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PICTURES = (".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp")
CODE = re.compile(r"^(```|~~~).*?^\1[^\n]*$|`[^`\n]+`", re.MULTILINE | re.DOTALL)
ADDRESSES = [
    re.compile(r"\]\(\s*<?(?P<at>[^)\s>]+)"),
    re.compile(r"^\s{0,3}\[[^\]\n]+\]:\s*<?(?P<at>[^\s>]+)", re.MULTILINE),
    re.compile(r"""\b(?:src|href)\s*=\s*["'](?P<at>[^"']+)["']"""),
    re.compile(r"""\bsrcset\s*=\s*["'](?P<at>[^"',\s]+)[^"',]*["']"""),
]
ELSEWHERE = re.compile(r"[a-zA-Z][a-zA-Z0-9+.-]*:|//|#")


NUMBER = r"\d+\.\d+\.\d+"
# Where the version stands, and what is before it there.
VERSIONS = [
    ("Cargo.toml", r'^version = "'),
    ("Cargo.toml", r'^karyo = \{ path = "rust", version = "'),
    ("Cargo.lock", r'^name = "karyo(?:-\w+)?"\nversion = "'),
    ("wasm/package.json", r'^  "version": "'),
    ("wasm/package-lock.json", r'"name": "@kohaku-lab/karyo",\n +"version": "'),
]


def manifest(key: str) -> str:
    """What the Cargo.toml of the whole says of every crate, or of the only one."""
    parts = re.split(r"^\[(.+)\]$", (ROOT / "Cargo.toml").read_text("utf-8"), flags=re.MULTILINE)
    named = dict(zip(parts[1::2], parts[2::2], strict=True))
    package = named.get("workspace.package") or named["package"]
    found = re.search(rf'^{key}\s*=\s*"([^"]+)"', package, re.MULTILINE)
    if found is None:
        sys.exit(f"Cargo.toml has no {key}")
    return found[1]


def git(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *args], cwd=ROOT, check=False, capture_output=True, text=True)


def write_version(new: str) -> None:
    if not re.fullmatch(NUMBER, new):
        sys.exit(f"{new} is not of the form X.Y.Z")
    for name, where in VERSIONS:
        old = (ROOT / name).read_text("utf-8")
        text, count = re.subn(f"({where}){NUMBER}", rf"\g<1>{new}", old, flags=re.MULTILINE)
        if not count:
            sys.exit(f"{name} has no version where it is expected")
        (ROOT / name).write_text(text, "utf-8", newline="\n")


def check_versions() -> None:
    """Ends with an error when a file says another version than Cargo.toml."""
    version = manifest("version")
    for name, where in VERSIONS:
        text = (ROOT / name).read_text("utf-8")
        said = set(re.findall(f"{where}({NUMBER})", text, re.MULTILINE))
        if said != {version}:
            sys.exit(f"Cargo.toml says {version}, but {name} says {', '.join(said) or 'nothing'}")


def notes(version: str) -> str:
    text = (ROOT / "CHANGELOG.md").read_text("utf-8")
    parts = re.split(r"^## (.+)\n", text, flags=re.MULTILINE)
    said = dict(zip(parts[1::2], parts[2::2], strict=True)).get(version, "").strip()
    return said or sys.exit(f"CHANGELOG.md says nothing of {version}")


def may_publish(ref: str, asked: bool) -> None:
    """Prints version= and publish=. Ends with an error for a tag that does not fit, or for none."""
    check_versions()
    version = manifest("version")
    notes(version)
    if ref.startswith("refs/tags/"):
        tag = ref.removeprefix("refs/tags/")
        if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
            sys.exit(f"{tag} is not of the form vX.Y.Z")
        if tag != f"v{version}":
            sys.exit(f"The tag is {tag}, but Cargo.toml says {version}")
        if git("merge-base", "--is-ancestor", "HEAD", "origin/main").returncode != 0:
            sys.exit(f"{tag} is not on main")
    elif asked:
        sys.exit(f"Only a tag vX.Y.Z publishes, and this ran on {ref}")
    print(f"version={version}")
    print(f"publish={'true' if asked else 'false'}")


def relative_addresses(text: str) -> list[tuple[int, int]]:
    """Where in a Markdown text an address stands that means a file beside it."""
    code = [found.span() for found in CODE.finditer(text)]
    spans = {found.span("at") for form in ADDRESSES for found in form.finditer(text)}
    return sorted(
        (start, end)
        for start, end in spans
        if not ELSEWHERE.match(text[start:end]) and not any(a <= start < b for a, b in code)
    )


def whole_address(address: str, beside: Path, commit: str) -> str:
    path, mark, part = address.partition("#")
    file = (beside / path).resolve()
    if not file.is_relative_to(ROOT) or not file.exists():
        sys.exit(f"The README names {address}, which is not there")
    path = file.relative_to(ROOT).as_posix()
    repository = manifest("repository").removesuffix("/")
    if path.lower().endswith(PICTURES):
        name = repository.removeprefix("https://github.com/")
        return f"https://raw.githubusercontent.com/{name}/{commit}/{path}"
    kind = "tree" if file.is_dir() else "blob"
    return f"{repository}/{kind}/{commit}/{path}{mark}{part}"


def readme(file: Path, commit: str) -> None:
    text = file.read_text("utf-8")
    found = relative_addresses(text)
    for start, end in reversed(found):
        text = (
            text[:start]
            + whole_address(text[start:end], file.resolve().parent, commit)
            + text[end:]
        )
    file.write_text(text, "utf-8", newline="\n")
    print(f"{len(found)} addresses in {file} are whole now")


def description(file: Path) -> tuple[str, str]:
    """The metadata of a wheel or a source distribution, and the README in it."""
    if file.suffix == ".whl":
        with zipfile.ZipFile(file) as wheel:
            name = next(one for one in wheel.namelist() if one.endswith(".dist-info/METADATA"))
            text = wheel.read(name).decode("utf-8")
    else:
        with tarfile.open(file) as source:
            name = f"{file.name.removesuffix('.tar.gz')}/PKG-INFO"
            text = source.extractfile(name).read().decode("utf-8")
    head, _, body = text.replace("\r\n", "\n").partition("\n\n")
    return head, body


def check(folder: Path) -> None:
    version, faults = manifest("version"), []
    files = sorted(one for one in folder.iterdir() if one.is_file())
    sources = [one for one in files if one.name.endswith(".tar.gz")]
    wheels = [one for one in files if one.suffix == ".whl"]
    if len(sources) != 1 or not wheels or len(sources) + len(wheels) != len(files):
        faults.append("one source distribution and wheels are expected, and nothing else")
    for file in sources + wheels:
        head, body = description(file)
        if f"\nVersion: {version}\n" not in f"\n{head}\n":
            faults.append(f"{file.name}: its version is not {version}")
        if f"Project-URL: Repository, {manifest('repository')}" not in head.splitlines():
            faults.append(f"{file.name}: does not name the repository of Cargo.toml")
        if not body.strip():
            faults.append(f"{file.name}: has no README")
        for start, end in relative_addresses(body):
            faults.append(f"{file.name}: {body[start:end]} leads nowhere on PyPI")
        if file in wheels and "-cp310-abi3-" not in file.name:
            faults.append(f"{file.name}: is not for every Python from 3.10 on")
        print(f"{file.stat().st_size / 1e6:6.2f} MB  {file.name}")
    if faults:
        sys.exit("\n".join(faults))


MACHINES = {
    "ubuntu-latest": "3.10 3.11 3.12 3.13 3.14",
    "windows-latest": "3.10 3.11 3.12 3.13 3.14",
    "macos-latest": "3.10 3.11 3.12 3.13 3.14",
    "ubuntu-24.04-arm": "3.10 3.11 3.12 3.13 3.14",
    "windows-11-arm": "3.11 3.12 3.13 3.14",  # there is no 3.10 for it
    "macos-15-intel": "3.10 3.11 3.12 3.13 3.14",
}


def plan(every: bool, private: bool, mac: bool = False) -> None:
    """Prints machines=, tries= and whole= for the workflows.

    ``every``: one machine of each kind that is published. ``private``: the minutes are counted,
    those of Windows twice and those of macOS tenfold. Then a push tries Linux alone, and beside
    Linux only the oldest and the newest Python are tried. ``mac``: a Mac of our own alone, whose
    minutes nobody counts.
    """
    whole = every or not private
    count = len(MACHINES) if every else 3 if whole else 1
    machines = ["macos-latest"] if mac else list(MACHINES)[:count]
    tries = []
    for machine in machines:
        pythons = MACHINES[machine].split()
        if private and not (mac or every and machine == "ubuntu-latest"):
            pythons = [pythons[0], pythons[-1]]
        tries += [{"os": machine, "python": python} for python in pythons]
    print(f"machines={json.dumps(machines)}")
    print(f"tries={json.dumps(tries)}")
    print(f"whole={json.dumps(whole and not mac)}")


def main() -> None:
    match sys.argv[1:]:
        case ["may-publish", ref]:
            may_publish(ref, asked=False)
        case ["may-publish", ref, "--asked"]:
            may_publish(ref, asked=True)
        case ["readme", file, commit]:
            readme(Path(file), commit)
        case ["check", folder]:
            check(Path(folder))
        case ["version", new]:
            write_version(new)
        case ["notes", version]:
            print(notes(version))
        case ["plan", *asked] if set(asked) <= {"--every", "--private", "--mac"}:
            plan("--every" in asked, "--private" in asked, "--mac" in asked)
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
