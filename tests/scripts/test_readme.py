"""The code that a README shows is the code of a file that is run."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
SHOWN = re.compile(r"^<!-- code: (\S+) -->\n```\w*\n(.*?)^```$", re.M | re.S)
RUN = re.compile(r"^<!-- run: typescript -->\n```sh\n(.*?)^```$", re.M | re.S)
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
                    file = (ROOT / path).read_text("utf-8")
                    self.assertEqual(code, file)

    def test_tells_the_same_commands_for_typescript_everywhere(self):
        # wasm/scripts/as_a_newcomer.ts runs those of the package's README.
        told = {name: RUN.findall((ROOT / name).read_text("utf-8")) for name in READMES}
        package = told.pop("wasm/README.md")
        del told["rust/README.md"]
        self.assertEqual(len(package), 1)
        for name, commands in told.items():
            with self.subTest(name):
                self.assertEqual(commands, package)


if __name__ == "__main__":
    unittest.main()
