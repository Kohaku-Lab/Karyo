"""Takes from the library what the site shows of it, and writes src/data/library.json and docs/en/.

    python tools/karyo/library.py FOLDER [--readme FOLDER] [--check]

FOLDER is a checkout of Karyo whose `karyo` this Python imports. Taken are the reference, from the stub and
the docstrings; the examples and what they print; and the pages in docs/. With `--check` nothing is written,
and it says what is different. The words in src/words/readme.json have to stand in the README files, which are
those of FOLDER or of `--readme`, and what Karyo costs is read from there.
"""

import argparse
import ast
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

SITE = Path(__file__).resolve().parents[2]
KEPT = None
# Its title here, when the one of the file is too long for a list; what it is about; and what the site shows in the
# place of each block of code: a piece in every language (src/snippets/karyo/languages.mjs), nothing, or KEPT for
# the block itself. Without such a list the page keeps its code. They come in the order of the README.
PAGES = {
    "messages": ("", "What happens when somebody writes before the agent has finished.", ["say"]),
    "calls": ("", "Side by side, in order or in the background, and each with one result.", ["order", KEPT]),
    "stop": ("", "What becomes of the calls that run.", ["stop"]),
    "lines": ("", "A new conversation that shares the older messages.", ["back"]),
    "sessions": ("", "What is on disk before a tool begins, and where the record is.", ["power"]),
    "rules": ("", "Limits, questions and changes as plain code.", ["rules", KEPT]),
    "parts": ("", "The queue, the calls, the conversation and the record by themselves.", ["queue", ""]),
    "choices": ("", "What Karyo does unless you say otherwise, and how to say it.", None),
    "host": ("", "What a host has to do, in which order, and what it must never do.", None),
    "format": ("The written format", "What goes in and out as bytes, through the C library and WebAssembly.", None),
}
SOURCE = "https://github.com/Kohaku-Lab/Karyo/blob/main/"
PICTURE = re.compile(r'<p>\n<picture>.*?<img src="\.\./pictures/([\w-]+?)-light\.svg".*?</picture>\n</p>', re.S)
CODE = re.compile(r"^```.*?^```$", re.S | re.M)
GROUPS = [
    ("The kernel", ["Kernel", "RunningCall"]),
    ("What it wants", ["AskModel", "MayCall", "CallTool", "TurnOver"]),
    ("What it asks when you want it to", ["ChooseEvents", "ComposeMessages", "WrapUpTurn", "WaitForModel"]),
    ("When something goes wrong", ["RequestFailed", "WorkFailed", "Retry", "Temporary"]),
    ("The parts", ["Queue", "Calls", "Message", "Line", "ToolCall", "Session", "MemoryStorage", "FileStorage", "VaultStorage"]),
    ("Around a session", ["Storage", "Writer", "ResumePoint", "UnreadEvent", "OpenCall"]),
]
CORE = {"a call": "A call", "what goes into a core": "What goes in", "what a core wants": "What it wants"}
HELPERS = ("models", "bus")


def signed(name, node, without=1):
    """How a function is called: its name and arguments, on one line where they fit."""
    given = node.args
    plain = given.posonlyargs + given.args
    first = len(plain) - len(given.defaults)
    parts = []
    for at, one in enumerate(plain):
        value = given.defaults[at - first] if at >= first else None
        parts.append(argument(one, value))
        if given.posonlyargs and at == len(given.posonlyargs) - 1:
            parts.append("/")
    parts = parts[without:]
    if given.vararg:
        parts.append("*" + argument(given.vararg))
    elif given.kwonlyargs:
        parts.append("*")
    parts += [argument(one, value) for one, value in zip(given.kwonlyargs, given.kw_defaults)]
    if given.kwarg:
        parts.append("**" + argument(given.kwarg))
    gives = node.returns and ast.unparse(node.returns)
    end = f" -> {gives}" if gives and gives != "None" else ""
    line = f"{name}({', '.join(parts)}){end}"
    if len(line) <= 88:
        return line
    return f"{name}(\n" + "".join(f"    {one},\n" for one in parts) + f"){end}"


def argument(one, value=None):
    kind = f": {ast.unparse(one.annotation)}" if one.annotation else ""
    if value is None:
        return one.arg + kind
    return f"{one.arg}{kind}{' = ' if kind else '='}{ast.unparse(value)}"


def described(node):
    """A class: what it is for, how it is made, its fields and its methods."""
    signature, methods, fields = "", [], []
    for one in node.body:
        if isinstance(one, ast.AnnAssign):
            fields.append([one.target.id, ast.unparse(one.annotation)])
        if not isinstance(one, ast.FunctionDef | ast.AsyncFunctionDef):
            continue
        marks = [ast.unparse(mark) for mark in one.decorator_list]
        doc = ast.get_docstring(one) or ""
        if one.name == "__init__":
            signature = signed(node.name, one)
            made_of = [arg.arg for arg in one.args.args + one.args.kwonlyargs]
        elif "property" in marks:
            gives = f": {ast.unparse(one.returns)}" if one.returns else ""
            methods.append({"signature": one.name + gives, "doc": doc})
        elif not one.name.startswith("_"):
            name = f"{node.name}.{one.name}" if "classmethod" in marks else one.name
            wait = "await " if isinstance(one, ast.AsyncFunctionDef) else ""
            methods.append({"signature": wait + signed(name, one), "doc": doc})
    if signature:
        fields = [one for one in fields if one[0] not in made_of]
    doc = ast.get_docstring(node) or ""
    return {"name": node.name, "doc": doc, "signature": signature, "fields": fields, "methods": methods}


def classes(file):
    """The classes of a file in its order, each with the heading of the part it stands in."""
    text = file.read_text("utf-8")
    heads = [(text[: found.start()].count("\n") + 1, found[1]) for found in re.finditer(r"^# ── (.+?) ──$", text, re.M)]
    for node in ast.parse(text).body:
        if isinstance(node, ast.ClassDef) and not node.name.startswith("_"):
            part = [title for line, title in heads if line < node.lineno]
            yield part[-1] if part else "", node


def modules(package):
    stub = {node.name: (part, node) for part, node in classes(package / "_native.pyi")}
    kernel = {node.name: ("", node) for _, node in classes(package / "creature/aio.py")}
    top = ast.parse((package / "creature/__init__.py").read_text("utf-8"))
    names = ast.literal_eval(next(one.value for one in top.body if isinstance(one, ast.Assign)))
    listed = [name for _, group in GROUPS for name in group]
    left = set(names) - set(listed) - {"core"}
    assert not left, f"not in the reference: {left}"
    first = [{"title": title, "classes": [described((kernel.get(name) or stub[name])[1]) for name in group]} for title, group in GROUPS]
    core = ast.parse((package / "creature/core.py").read_text("utf-8"))
    names = set(ast.literal_eval(next(one.value for one in core.body if isinstance(one, ast.Assign))))
    second = [{"title": "The core", "classes": [described(stub["Core"][1])]}]
    for part, title in CORE.items():
        there = [described(node) for where, node in stub.values() if where == part and node.name in names]
        second.append({"title": title, "classes": there})
    shown = {one["name"] for group in second for one in group["classes"]}
    rest = [described(stub[name][1]) for name in sorted(names - shown - set(listed)) if name in stub]
    if rest:
        second.append({"title": "Besides", "classes": rest})
    more = "\n\n".join((ast.get_docstring(core) or "").split("\n\n")[1:])
    said = re.search(r"((?:^# .*\n)+)Content = Any", (package / "_native.pyi").read_text("utf-8"), re.M)[1]
    content = "`Content`: " + " ".join(line.removeprefix("# ") for line in said.splitlines())
    return [
        {"name": "karyo.creature", "intro": content, "groups": first},
        {"name": "karyo.creature.core", "intro": f"{more}\n\n{content}", "groups": second},
    ]


def number(file):
    """The numbered ones first and in their order, then the others by name."""
    start = re.match(r"\d+", file.stem)
    return (int(start[0]) if start else 99, file.stem)


def examples(folder):
    out = []
    env = {key: value for key, value in os.environ.items() if not re.search("KEY|TOKEN|SECRET", key)}
    env |= {"PYTHONUTF8": "1", "PYTHONDONTWRITEBYTECODE": "1"}
    for file in sorted(folder.glob("*.py"), key=number):
        if file.stem in HELPERS:
            continue
        code, printed = file.read_text("utf-8"), ""
        if file.stem != "with_a_real_model":
            with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as there:
                done = subprocess.run([sys.executable, str(file)], cwd=there, env=env, capture_output=True, text=True, encoding="utf-8", timeout=60)
            if done.returncode or done.stderr:
                sys.exit(f"{file.name}\n{done.stdout}{done.stderr}")
            printed = done.stdout
        out.append({"name": file.stem, "doc": ast.get_docstring(ast.parse(code)), "code": code, "printed": printed})
    return out


def placed(block, piece):
    """What stands in the place of a block of code."""
    if piece is KEPT:
        return block
    return f"<!-- pieces: {piece} -->" if piece else ""


def pages(folder):
    """The pages of docs/ as the site has them, with places for its own pictures and code."""
    texts = {name: (folder / f"{name}.md").read_text("utf-8").split("\n", 1) for name in PAGES}
    titles = {name: PAGES[name][0] or title.removeprefix("# ") for name, (title, _) in texts.items()}
    out = {}
    for name, (_, summary, pieces) in PAGES.items():
        text = PICTURE.sub(r"<!-- picture: \1 -->", texts[name][1])
        if pieces is not None:
            if len(CODE.findall(text)) != len(pieces):
                sys.exit(f"docs/{name}.md has another number of code blocks than PAGES says")
            left = iter(pieces)
            text = CODE.sub(lambda block: placed(block[0], next(left)), text)
        text = re.sub(r"\[(\w+)\.md\]\(\1\.md\)", lambda one: f"[{titles[one[1]]}]({one[1]}.md)" if one[1] in titles else one[0], text)
        text = re.sub(r"\n{3,}", "\n\n", text.replace("](../", f"]({SOURCE}"))
        head = f"---\ntitle: {json.dumps(titles[name])}\nsummary: {json.dumps(summary)}\n---\n"
        out[f"docs/en/{name}.md"] = head + text
    return out


def not_in(readme):
    """The words of the page that a README does not have. A README is broken into lines where it likes."""
    words = json.loads((SITE / "src/words/readme.json").read_text("utf-8"))
    said = [re.sub(r"\s+", " ", (readme / name).read_text("utf-8")) for name in ("README.md", "README.zh-TW.md")]
    return [f"not in the README: {one}" for both in words.values() for one, text in zip(both, said) if one not in text]


def costs(readme):
    """The table of the README under "What it costs": what, and how long it takes."""
    part = re.search(r"^## What it costs\n(.*?)^## ", (readme / "README.md").read_text("utf-8"), re.S | re.M)
    return dict(re.findall(r"^\| (?!\|)([^|]+?) \| ([^|]+?) \|$", part[1], re.M)) if part else {}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--readme", type=Path)
    parser.add_argument("--check", action="store_true")
    given = parser.parse_args()
    root = given.folder.resolve()
    commit = subprocess.run(["git", "-C", str(root), "rev-parse", "--short=10", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    version = re.search(r'^version = "(.+?)"', (root / "Cargo.toml").read_text("utf-8"), re.M)[1]
    there = root / "python/examples"
    helpers = [{"name": name, "code": (there / f"{name}.py").read_text("utf-8")} for name in HELPERS]
    library = {"version": version, "commit": commit, "modules": modules(root / "python/karyo"), "examples": examples(there), "helpers": helpers, "costs": costs(given.readme or root)}
    new = {"src/data/library.json": json.dumps(library, ensure_ascii=False, indent=1) + "\n"} | pages(root / "docs")
    wrong = not_in(given.readme or root)
    for name, text in new.items():
        file = SITE / name
        if not given.check:
            file.write_text(text, "utf-8", newline="\n")
        elif not file.exists() or file.read_text("utf-8") != text:
            wrong.append(f"different now: {name}")
    print("\n".join(wrong) or f"Karyo {version} at {commit}: {len(library['examples'])} examples")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
