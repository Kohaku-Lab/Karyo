# karyo.kohaku-lab.org

The website for developers: Karyo on `/`, KohakuTerrarium as a framework on `/terrarium`, and the docs of Karyo on `/docs`.
All of it is one build of [Kohaku-Docs](https://github.com/Kohaku-Lab/Kohaku-Docs) 0.4, from npm.
Cloudflare builds it with Node 22 from every push of `main`: `npm run build`, into `dist/`.
Write `package-lock.json` with the npm of Node 22 (`npx npm@10 install`): a newer npm leaves out entries that
`npm ci` asks for there.

`src/data/there.json` says what exists already: the public repository, the package on PyPI, KohakuTerrarium 3.0. Links and
sentences that need one of them are not in a build until its value is `true`.

| Path | What |
|---|---|
| `src/pages.mjs`, `src/pages/` | the two pages around the docs, functions that return HTML |
| `src/words/` | their words in English, Chinese for Taiwan and for the mainland. Those in `readme.json` stand in the README too |
| `docs/` | the docs, a folder for each language. In `docs/en` everything but `README.md`, `rust.md`, `typescript.md` and `c.md` comes from the library's `docs/` through `library.py`: change it there. `of:` in a translation names the English text it was made of; `npm test` says which one is older |
| `src/snippets/karyo/`, `src/snippets/terrarium/` | all code of the site, as files that run. `karyo/languages.mjs` says which file is which piece in each language: to show another example, change the file or that line |
| `src/data/ran.json`, `src/data/printed.json` | what they printed, and the turn that the first screen plays |
| `src/data/library.json` | from the library: the reference, the examples with what they print, what Karyo costs |
| `src/pictures/` | the pictures of the README, with words as text and both themes in one file |
| `src/styles/gems.css` | the pieces of Kohaku Gems that the site uses |
| `tools/docs.mjs` | first step of a build: writes the Markdown of all pages into `.docs/` |

After a change of the library, its README or its pictures, with a Python that has `karyo` and `openai` (and `cargo`, `npm` and a C compiler for `run.py`):

```sh
# The smallest agent of each language is python/examples/1_smallest.py, rust/examples/smallest.rs and
# wasm/examples/smallest.ts of the checkout around the site, or of the one that KARYO_LIBRARY names.
python tools/karyo/library.py FOLDER   # reference, examples, docs/en, costs; says which words the README lacks
python tools/karyo/run.py              # runs Karyo's code in every language, with the released packages; --check compares it with the file
python tools/karyo/run.py --here       # the same before a release, see below
python tools/pictures.py FOLDER        # the pictures
python tools/cards.py                 # after a change of the headline: the picture of a link; needs playwright
python tools/gems.py FOLDER            # after a new piece of Kohaku Gems came into use
```

`--here` takes the packages from the checkout that `KARYO_LIBRARY` names. Build them there first (`docs/building.md` of Karyo): the wheel, installed into
the Python that runs this, `wasm/dist` with `npm run build`, and with `scripts/pack_c.py` the archive of the C library in `dist/`.

With a Python that has KohakuTerrarium and its `dev` extra, `python tools/kt/run.py [--write]` runs the code of `/terrarium`.

```sh
npm install
npm run dev     # with live reload
npm run build
npm test        # builds, follows every link, looks for what does not exist yet
KARYO_DRAFT=1 npm run build && npm run draft   # everything, what is not there yet with a mark, in one file
```
