"""Draws the picture that a link to the site shows, with the headline of each language: python tools/cards.py

src/pictures/card.svg is the drawing, `home.h` in src/words/home.mjs the words. Needs `playwright` with its
Chromium, Node, and for Chinese the fonts Noto Sans TC and Noto Sans SC.
"""

import json
import subprocess
from pathlib import Path

from playwright.sync_api import sync_playwright

SITE = Path(__file__).resolve().parents[1]
PICTURES = SITE / "src/pictures"
INTER = SITE / "node_modules/kohaku-docs/src/styles/fonts/inter-latin.woff2"
WORDS = "import home from './src/words/home.mjs'; import { CODES } from './src/words/index.mjs'; console.log(JSON.stringify(Object.fromEntries(CODES.map((code, at) => [code, home['home.h'][at]]))))"
PAGE = """<!doctype html><html lang="{code}"><style>
@font-face {{ font-family: Inter; src: url({font}); font-weight: 100 900; }}
body {{ margin: 0; }} svg {{ display: block; font-family: Inter, "Noto Sans {han}", sans-serif; }}
</style>{drawing}"""
# The room for the words, up to the edge of the stone's box.
ROOM = 830


def main():
    said = subprocess.run(["node", "--input-type=module", "-e", WORDS], cwd=SITE, capture_output=True, check=True)
    drawing = (PICTURES / "card.svg").read_text("utf-8")
    there = SITE / "drawn/card.html"
    there.parent.mkdir(exist_ok=True)
    with sync_playwright() as play:
        browser = play.chromium.launch()
        page = browser.new_page(viewport={"width": 1280, "height": 640})
        for code, words in json.loads(said.stdout).items():
            han = "SC" if code == "zh-CN" else "TC"
            there.write_text(PAGE.format(code=code, font=INTER.as_uri(), han=han, drawing=drawing), "utf-8")
            page.goto(there.as_uri())
            wide = page.evaluate("async (words) => { const one = document.querySelector('#headline'); one.textContent = words; await document.fonts.load('500 47px Inter', words); return one.getBBox().width }", words)
            assert wide <= ROOM, f"{code}: the headline is {wide:.0f} wide, there is room for {ROOM}"
            page.screenshot(path=PICTURES / f"card-{code}.png")
            print(code, round(wide), words)
        browser.close()
    there.unlink()


if __name__ == "__main__":
    main()
