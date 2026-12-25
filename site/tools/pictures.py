"""Takes the pictures of Karyo's README for the site: python tools/pictures.py FOLDER, one with board-dark.svg.

The drawing is one for both. Here one file holds both themes, the names in it are its own, so that several can
stand in one page, and a drop of light says how far it goes (`data-go`), so that the page can move it. The
words of the mainland are in src/pictures/words.zh-CN.json, by those for Taiwan.
"""

import json
import re
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parents[1]
DRAWN, OUT = Path(sys.argv[1]), SITE / "src/pictures"
HEX = re.compile(r"#[0-9a-fA-F]{6}\b")
CHINESE = re.compile(r"[一-鿿]")
NAMES = ("board", "board-tall", "turn", "turn-tall", "ground", "ground-tall", "order", "lines", "power")
TONGUES = {"en": "", "zh-TW": "-zh", "zh-CN": "-zh"}
MAINLAND = json.loads((OUT / "words.zh-CN.json").read_text("utf-8"))


def both(dark, light, name):
    """One picture for both themes, which differ in colours and in how strong the glow is."""
    colours = HEX.findall(light)
    shape = [re.sub(r'opacity="[^"]*"', "", HEX.sub("", one)) for one in (dark, light)]
    assert shape[0] == shape[1] and len(colours) == len(HEX.findall(dark)), name
    colours = iter(colours)

    def pair(found):
        one = next(colours)
        return one if one == found[0] else f"light-dark({one},{found[0]})"

    return HEX.sub(pair, dark)


def own(drawn, name):
    """Names in the file get the name of the picture in front, and its title becomes a label."""
    for one in re.findall(r'id="([^"]+)"', drawn):
        drawn = re.sub(rf'(id="|#){re.escape(one)}(?=["){{ ])', rf"\g<1>{name}-{one}", drawn)
    drawn = re.sub(r"\bbead(\d+)\b", rf"{name}-bead\1", drawn)
    ways = dict(re.findall(rf"@keyframes {name}-bead(\d+){{.*?translate\(([-\d.]+px,[-\d.]+px)\)", drawn))
    drawn = re.sub(rf'class="bead {name}-bead(\d+)"', lambda m: f'{m[0]} data-go="{ways[m[1]]}"', drawn)
    title = re.search(r"<title>(.*?)</title>", drawn)[1]
    drawn = drawn.replace(f"<title>{title}</title>", "", 1)
    return drawn.replace('role="img"', f'role="img" aria-label="{title}"', 1)


def mainland(drawn, name):
    """The same picture with the words of the mainland. A word without one ends the script."""

    def word(found):
        said = found[1]
        if not CHINESE.search(said):
            return found[0]
        assert said in MAINLAND, f"{name}: no word for {said}"
        return f">{MAINLAND[said]}<"

    drawn = re.sub(r">([^<>{}]+)<", word, drawn)
    return drawn.replace("PingFang TC", "PingFang SC").replace("Noto Sans TC", "Noto Sans SC").replace("Microsoft JhengHei", "Microsoft YaHei")


for file in OUT.glob("*.svg"):
    file.unlink()
for name in NAMES:
    for code, tongue in TONGUES.items():
        dark, light = ((DRAWN / f"{name}-{theme}{tongue}.svg").read_text("utf-8") for theme in ("dark", "light"))
        drawn = both(dark, light, name)
        if code == "zh-CN":
            drawn = mainland(drawn, name)
        (OUT / f"{name}-{code}.svg").write_text(own(drawn, name), "utf-8", newline="\n")
for name in ("mark", "mark-small"):
    (OUT / f"{name}.svg").write_text((DRAWN.parent / f"{name}.svg").read_text("utf-8"), "utf-8", newline="\n")
print(len(list(OUT.glob("*.svg"))), "pictures,", sum(file.stat().st_size for file in OUT.iterdir()) // 1024, "KB")
