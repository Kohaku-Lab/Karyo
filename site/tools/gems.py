"""Takes from Kohaku Gems the rules this site uses: python tools/gems.py FOLDER, one with kohaku-gems.css.

Kept is every rule without a `kg-` class and every rule with one that src/pages or src/client names. The fonts
are those of kohaku-docs, which are the same.
"""

import re
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parents[1]
CLASS = re.compile(r"\.(kg-[\w-]+)")


def rules(text):
    """Each rule of a style sheet as its head and its body."""
    at = 0
    while (start := text.find("{", at)) != -1:
        depth, end, quote = 0, start, ""
        while True:
            letter = text[end]
            if quote:
                quote = "" if letter == quote else quote
            elif letter in "\"'":
                quote = letter
            elif letter in "{}":
                depth += 1 if letter == "{" else -1
                if not depth:
                    break
            end += 1
        yield text[at:start].strip(), text[start + 1 : end].strip()
        at = end + 1


def parts(head):
    """A list of selectors, split where no bracket is open."""
    depth, out = 0, [""]
    for letter in head:
        depth += {"(": 1, "[": 1, ")": -1, "]": -1}.get(letter, 0)
        if letter == "," and not depth:
            out.append("")
        else:
            out[-1] += letter
    return [one.strip() for one in out]


def kept(text, used):
    out = []
    for head, body in rules(text):
        if head.startswith("@font-face"):
            continue
        if head.startswith(("@media", "@supports")):
            if inside := kept(body, used):
                out.append(f"{head} {{\n{inside}\n}}")
        elif head.startswith("@"):
            out.append(f"{head} {{ {body} }}")
        else:
            mine = [one for one in parts(head) if not CLASS.search(one) or used & set(CLASS.findall(one))]
            if mine:
                out.append(f"{', '.join(mine)} {{ {body} }}")
    return "\n".join(out)


def main():
    pages = [file.read_text("utf-8") for folder in ("pages", "client") for file in sorted((SITE / "src" / folder).rglob("*.*js"))]
    used = set(re.findall(r"kg-[\w-]+", "\n".join(pages)))
    whole = (Path(sys.argv[1]) / "kohaku-gems.css").read_text("utf-8")
    text = re.sub(r"/\*.*?\*/", "", whole, flags=re.S)
    css = kept(text, used)
    moves = {name for name in re.findall(r"@keyframes ([\w-]+)", css) if len(re.findall(rf"(?<![\w-]){re.escape(name)}(?![\w-])", css)) == 1}
    for name in moves:
        css = re.sub(rf"^@keyframes {re.escape(name)} {{.*\n?", "", css, flags=re.M)
    head = "/* The rules of Kohaku Gems that this site uses, taken by tools/gems.py. Do not edit. */\n"
    (SITE / "src/styles/gems.css").write_text(head + css + "\n", "utf-8", newline="\n")
    print(len(whole) // 1024, "KB ->", len(css) // 1024, "KB")


if __name__ == "__main__":
    main()
