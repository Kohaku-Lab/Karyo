"""The code that a README shows is the code of a file that is run."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
SHOWN = re.compile(r"^<!-- code: (\S+) -->\n```\w*\n(.*?)^```$", re.M | re.S)
# A reader imports the package by its name, the file in the repository by its place.
AS_INSTALLED = ('"../dist/index.js"', '"@kohaku-lab/karyo"')
READMES = {
    "README.md": 3,
    "README.zh-TW.md": 3,
    "rust/README.md": 1,
    "wasm/README.md": 1,
}


class Readme(unittest.TestCase):
    def test_shows_the_files_as_they_are(self):
        for name, count in READMES.items():
            shown = SHOWN.findall((ROOT / name).read_text("utf-8"))
            self.assertEqual(len(shown), count, name)
            for path, code in shown:
                with self.subTest(name, path=path):
                    file = (ROOT / path).read_text("utf-8").replace(*AS_INSTALLED)
                    self.assertEqual(code, file)


if __name__ == "__main__":
    unittest.main()
