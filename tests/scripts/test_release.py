"""What may be published, and a README whose pictures and links work outside the repository."""

import io
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
CARGO = """[workspace]
members = ["core"]

[workspace.dependencies]
a = { path = "core", version = "9.9.9" }

[workspace.package]
version = "1.2.3"
repository = "https://github.com/a/b"
"""
README = """# A

<picture><source srcset="docs/dark.svg 2x"><img src='./docs/light.svg'></picture>
[![badge](https://img.shields.io/x.svg)](docs/host.md#one) ![again](docs/light.svg "words")
[the folder](docs), [a part](#a), [far](http://x.y/z.md), [by name][host], `[no](docs/none.md)`

```md
![no](docs/none.svg)
```

[host]: docs/host.md
"""
WHOLE = """# A

<picture><source srcset="https://raw.githubusercontent.com/a/b/abc/docs/dark.svg 2x">\
<img src='https://raw.githubusercontent.com/a/b/abc/docs/light.svg'></picture>
[![badge](https://img.shields.io/x.svg)](https://github.com/a/b/blob/abc/docs/host.md#one) \
![again](https://raw.githubusercontent.com/a/b/abc/docs/light.svg "words")
[the folder](https://github.com/a/b/tree/abc/docs), [a part](#a), [far](http://x.y/z.md), \
[by name][host], `[no](docs/none.md)`

```md
![no](docs/none.svg)
```

[host]: https://github.com/a/b/blob/abc/docs/host.md
"""


class Release(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for name in ("scripts", "docs", "dist"):
            (self.root / name).mkdir()
        shutil.copy(ROOT / "scripts" / "release.py", self.root / "scripts")
        self.write("Cargo.toml", CARGO)
        self.write("README.md", README)
        for name in ("host.md", "dark.svg", "light.svg"):
            self.write(f"docs/{name}", "x")

    def write(self, name: str, text: str) -> None:
        (self.root / name).write_text(text, "utf-8", newline="\n")

    def git(self, *args: str) -> None:
        who = ("-c", "user.name=a", "-c", "user.email=a@b.c", "-c", "commit.gpgsign=false")
        subprocess.run(["git", *who, *args], cwd=self.root, check=True, capture_output=True)

    def ask(self, *args: str) -> tuple[int, str]:
        ran = subprocess.run(
            [sys.executable, str(self.root / "scripts" / "release.py"), *args],
            check=False,
            capture_output=True,
            text=True,
        )
        return ran.returncode, ran.stdout + ran.stderr

    def test_only_the_tag_of_this_version_on_main_publishes(self):
        self.git("init", "-q")
        self.git("add", ".")
        self.git("commit", "-qm", "one")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        tag = "refs/tags/v1.2.3"
        self.assertEqual(
            self.ask("may-publish", tag, "--asked"), (0, "version=1.2.3\npublish=true\n")
        )
        self.assertEqual(self.ask("may-publish", tag), (0, "version=1.2.3\npublish=false\n"))
        self.assertIn("publish=false", self.ask("may-publish", "refs/heads/main")[1])
        for ref in (
            "refs/heads/main",
            "refs/tags/v1.2.4",
            "refs/tags/v1.2.3rc1",
            "refs/tags/1.2.3",
        ):
            with self.subTest(ref):
                code, said = self.ask("may-publish", ref, "--asked")
                self.assertEqual((code, "publish=true" in said), (1, False))
        self.git("commit", "-qm", "not on main", "--allow-empty")
        code, said = self.ask("may-publish", tag, "--asked")
        self.assertEqual((code, "not on main" in said), (1, True))

    def test_the_readme_works_outside_the_repository(self):
        self.assertEqual(self.ask("readme", str(self.root / "README.md"), "abc")[0], 0)
        self.assertEqual((self.root / "README.md").read_text("utf-8"), WHOLE)
        self.write("docs/door.md", "[the core](../README.md) ![](light.svg)")
        self.assertEqual(self.ask("readme", str(self.root / "docs" / "door.md"), "abc")[0], 0)
        self.assertEqual(
            (self.root / "docs" / "door.md").read_text("utf-8"),
            "[the core](https://github.com/a/b/blob/abc/README.md)"
            " ![](https://raw.githubusercontent.com/a/b/abc/docs/light.svg)",
        )
        self.write("README.md", "![gone](docs/gone.png)")
        self.assertEqual(self.ask("readme", str(self.root / "README.md"), "abc")[0], 1)

    def test_each_published_folder_has_the_license(self):
        whole = (ROOT / "LICENSE").read_bytes()
        for door in ("rust", "python", "wasm"):
            self.assertEqual((ROOT / door / "LICENSE").read_bytes(), whole, door)

    def test_the_package_for_javascript_has_the_version_of_all(self):
        whole = (ROOT / "Cargo.toml").read_text("utf-8")
        version = re.search(r'^version = "(.+)"$', whole, re.MULTILINE)[1]
        package = json.loads((ROOT / "wasm/package.json").read_text("utf-8"))
        lock = json.loads((ROOT / "wasm/package-lock.json").read_text("utf-8"))
        found = {package["version"], lock["version"], lock["packages"][""]["version"]}
        self.assertEqual(found, {version})

    def test_files_that_do_not_fit_are_named(self):
        def pack(wheel: str, body: str, version: str = "1.2.3") -> tuple[int, str]:
            head = f"Name: a\nVersion: {version}\nProject-URL: Repository, https://github.com/a/b"
            text = f"{head}\n\n{body}".encode()
            for old in (self.root / "dist").iterdir():
                old.unlink()
            with zipfile.ZipFile(self.root / "dist" / wheel, "w") as file:
                file.writestr("a.dist-info/METADATA", text)
            with tarfile.open(self.root / "dist" / "a-1.2.3.tar.gz", "w:gz") as file:
                member = tarfile.TarInfo("a-1.2.3/PKG-INFO")
                member.size = len(text)
                file.addfile(member, io.BytesIO(text))
            return self.ask("check", str(self.root / "dist"))

        good = "a-1.2.3-cp310-abi3-win_amd64.whl"
        self.assertEqual(pack(good, WHOLE)[0], 0)
        self.assertIn("docs/dark.svg leads nowhere", pack(good, README)[1])
        self.assertIn("version is not", pack(good, WHOLE, "1.2.2")[1])
        self.assertIn("every Python", pack("a-1.2.3-cp312-cp312-win_amd64.whl", WHOLE)[1])


if __name__ == "__main__":
    unittest.main()
