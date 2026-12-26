"""What may run on a Mac of our own, and who can send it there."""

import re
import unittest
from pathlib import Path

FOLDER = Path(__file__).parents[2] / ".github/workflows"
TEXTS = {file.name: file.read_text("utf-8") for file in sorted(FOLDER.glob("*.yml"))}
OURS = "${{ matrix.os == 'macos-latest' && inputs.mac || matrix.os }}"


def jobs():
    """Each job of each workflow: file, name, and its text."""
    for file, text in TEXTS.items():
        parts = re.split(r"^  ([\w-]+):\n", text.partition("\njobs:\n")[2], flags=re.M)
        for name, said in zip(parts[1::2], parts[2::2]):
            yield file, name, said


class AMacOfOurOwn(unittest.TestCase):
    def test_it_takes_the_macos_jobs_and_gets_nothing_worth_stealing(self):
        found = set()
        for file, name, said in jobs():
            runs_on = re.findall(r"^    runs-on: (.*)$", said, re.M)
            if not any("${{" in one for one in runs_on):
                continue
            with self.subTest(file=file, job=name):
                found.add(name)
                self.assertEqual(runs_on, [OURS])
                for word in ("secrets.", "github.token", "permissions:", "environment:", "sudo"):
                    self.assertNotIn(word, said)
                self.assertIn("\npermissions:\n  contents: read\n\n", TEXTS[file])
                # It looks for /Users/runner, which only GitHub's Macs have.
                self.assertNotIn("uses: actions/setup-python", said)
                # What it built is not in the cache that a release starts from.
                caches = said.count("Swatinem/rust-cache")
                self.assertEqual(said.count("save-if: ${{ !inputs.mac }}"), caches)
        self.assertEqual(found, {"core", "library", "wheels", "try"})

    def test_alone_it_brings_along_only_what_its_jobs_need(self):
        """GitHub counts the minutes of every other machine."""
        for file, name, said in jobs():
            if file != "ci.yml" or "needs: plan" in said or name == "plan":
                continue
            with self.subTest(job=name):
                self.assertIn("    if: ${{ !inputs.mac || inputs.every_target }}\n", said)

    def test_a_push_and_a_pull_request_name_none(self):
        for file, text in TEXTS.items():
            with self.subTest(file=file):
                events = text.partition("\non:\n")[2].partition("\njobs:\n")[0]
                parts = re.split(r"^  (\w+):", events, flags=re.M)
                can = {on for on, said in zip(parts[1::2], parts[2::2]) if "\n      mac:\n" in said}
                self.assertLessEqual(can, {"workflow_dispatch", "workflow_call"})
                self.assertNotIn("self-hosted", text)
                self.assertNotIn("pull_request_target", text)

    def test_nothing_waits_for_the_registries_with_a_switch(self):
        """PyPI and the release on GitHub go out also while crates.io or npm is not set up."""
        said = {name: text for file, name, text in jobs() if file == "release.yml"}
        for name, switch in (("crates-io", "PUBLISH_CRATES"), ("npm", "PUBLISH_NPM")):
            with self.subTest(job=name):
                asked = "needs.meta.outputs.publish == 'true' && vars.%s == 'true'" % switch
                self.assertIn(f"    if: {asked}\n", said[name])
                needs = [re.findall(r"^    needs: (.*)$", text, re.M) for text in said.values()]
                self.assertNotIn(name, str(needs))

    def test_a_release_takes_none(self):
        said = [line.strip() for line in TEXTS["release.yml"].splitlines() if "inputs.mac" in line]
        self.assertEqual(said, ["mac: ${{ inputs.dry_run && inputs.mac || '' }}"])


if __name__ == "__main__":
    unittest.main()
