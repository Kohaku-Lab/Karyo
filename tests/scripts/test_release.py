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
karyo = { path = "rust", version = "1.2.3" }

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
        for name in ("scripts", "docs", "dist", "wasm"):
            (self.root / name).mkdir()
        shutil.copy(ROOT / "scripts" / "release.py", self.root / "scripts")
        self.write("Cargo.toml", CARGO)
        self.write("README.md", README)
        named = '"name": "@kohaku-lab/karyo",\n  "version": "1.2.3"'
        self.write("Cargo.lock", 'name = "karyo"\nversion = "1.2.3"\n')
        self.write("wasm/package.json", f"{{\n  {named}\n}}\n")
        self.write("wasm/package-lock.json", f"{{\n  {named}\n}}\n")
        self.write("CHANGELOG.md", "## 1.2.3\n\nNew.\n")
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

    def test_the_version_is_written_wherever_it_stands(self):
        places = ("Cargo.toml", "Cargo.lock", "wasm/package.json", "wasm/package-lock.json")
        before = {}
        for name in places:
            shutil.copy(ROOT / name, self.root / name)
            before[name] = (ROOT / name).read_text("utf-8")
        old = re.search(r'^version = "(.+)"$', before["Cargo.toml"], re.MULTILINE)[1]
        self.write("CHANGELOG.md", f"## 9.8.7\n\nNew.\n\n## {old}\n\nOld.\n")
        # The files as they are agree.
        self.assertEqual(self.ask("may-publish", "refs/heads/main")[0], 0)
        self.assertEqual(self.ask("version", "9.8.7"), (0, ""))
        self.assertIn("version=9.8.7", self.ask("may-publish", "refs/heads/main")[1])
        for name in places:
            now = (self.root / name).read_text("utf-8")
            changed = [
                (a, b)
                for a, b in zip(before[name].split("\n"), now.split("\n"), strict=True)
                if a != b
            ]
            self.assertTrue(changed, name)
            self.assertEqual([a.replace(old, "9.8.7") for a, _ in changed], [b for _, b in changed])
        for name in places[1:]:
            with self.subTest(name):
                shutil.copy(ROOT / name, self.root / name)
                code, said = self.ask("may-publish", "refs/heads/main")
                self.assertEqual((code, name in said), (1, True))
                self.ask("version", "9.8.7")

    def test_the_changelog_says_what_is_new(self):
        self.write(
            "CHANGELOG.md", "# All\n\n## 1.3.0\n\nNext.\n\n## 1.2.3\n\nOne.\n\n### More\n\nTwo.\n"
        )
        self.assertEqual(self.ask("notes", "1.2.3"), (0, "One.\n\n### More\n\nTwo.\n"))
        self.write("CHANGELOG.md", "## 1.3.0\n\nNext.\n")
        self.assertEqual(self.ask("may-publish", "refs/tags/v1.2.3", "--asked")[0], 1)

    def test_a_push_to_a_private_repository_needs_linux_alone(self):
        def planned(*asked: str) -> tuple[list, dict, bool]:
            code, text = self.ask("plan", *asked)
            self.assertEqual(code, 0)
            said = {k: json.loads(v) for k, v in (x.split("=", 1) for x in text.split("\n") if x)}
            tries = {}
            for one in said["tries"]:
                tries.setdefault(one["os"], []).append(one["python"])
            return said["machines"], tries, said["whole"]

        linux, ends = "ubuntu-latest", ["3.10", "3.14"]
        self.assertEqual(planned("--private"), ([linux], {linux: ends}, False))
        machines, tries, whole = planned("--private", "--every")
        self.assertEqual((len(machines), len(tries[linux]), whole), (6, 5, True))
        self.assertEqual(tries["macos-latest"], ends)
        self.assertEqual(tries["windows-11-arm"], ["3.11", "3.14"])
        self.assertEqual(sum(map(len, planned()[1].values())), 15)
        self.assertEqual(sum(map(len, planned("--every")[1].values())), 29)
        mac, every = "macos-latest", ["3.10", "3.11", "3.12", "3.13", "3.14"]
        self.assertEqual(planned("--private", "--mac"), ([mac], {mac: every}, False))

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
