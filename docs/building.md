# Working on Karyo

| Folder | What it is |
|---|---|
| `rust/` | the crate `karyo`: the kernel. It depends on nothing and knows no other folder |
| `vault/` | a session in a KohakuVault file, a crate of its own that is not published |
| `python/` | the package `karyo` for Python: the binding in `src/`, and `Kernel` for asyncio in `karyo/creature/aio.py` |
| `c/` | the C door: `include/karyo.h`, a handful of functions over MessagePack, and `include/karyo_pack.h`, which packs and reads for programs without a library for it. The same crate is built as WebAssembly |
| `wasm/` | the package for TypeScript and JavaScript over that |
| `courses/` | what goes in and what has to come out, as files that Rust, Python, C and TypeScript all pass |

All have one version, in `Cargo.toml`; `python scripts/release.py version X.Y.Z` writes it wherever it stands. What is one agent lies below `creature` in every one of them.

```
cargo test --release                    # the kernel: each part alone, whole turns, 20,000 random courses
cargo test --release -p karyo-vault     # what lies in the file
cargo run --example smallest

cd python
python scripts/build_here.py            # builds karyo/_native, for use from this folder
python -m unittest discover -s tests    # with PYTHONPATH=.
python examples/8_streaming.py          # with PYTHONPATH=.
python scripts/measure.py               # what each part costs
maturin build --release --out ../dist   # a wheel for every Python from 3.10 on
python scripts/build_for_android.py     # on Linux, with the NDK in ANDROID_NDK_HOME: wheels for Android in ../dist

# C, from the root. The library is target/release/karyo_c, shared and static
cargo build --release -p karyo-c
python courses/pack.py courses target/courses.bin
cc -std=c11 -Ic/include c/tests/courses.c -o target/courses -Ltarget/release -lkaryo_c
target/courses target/courses.bin       # with a number behind it, what a step costs
cc -std=c11 -Ic/include c/examples/smallest.c -o target/smallest -Ltarget/release -lkaryo_c
python scripts/pack_c.py target/release TARGET dist     # as it is published: header, library, example

cd wasm                                 # needs the target wasm32-unknown-unknown of Rust
npm install
npm run build                           # dist/: karyo.wasm, and the face as JavaScript with types
npm run check
npm test
node examples/smallest.ts               # Node 24 or later runs TypeScript as it is
node scripts/in_a_browser.ts CHROME     # examples/page.html in a browser without a window
node scripts/measure.ts
```

What the static library needs besides stands in `karyo.h`. It is what Rust's own library needs, and may change with it: `door-c.yml` tries it.

What a step costs, on a desktop of 2026: a piece of text 0.3 microseconds in Python, 0.6 in C, 3 in WebAssembly. `ask_model` carries the whole conversation. With 3,000 rows,
which are 1,500 messages, that step takes 0.2 ms in C when each result has 100 bytes, 1.5 ms with 2 KB each and 14 ms with 20 KB each, 15 MB in all. To open such a
session takes 4, 8 and 36 ms. WebAssembly needs about 1.3 times as long, with the reading of the message in JavaScript.

## On GitHub

`ci.yml` runs with every push to main, and `scripts/release.py plan` says where. While the repository is private its minutes are counted, those of macOS tenfold: a push
then tries everything on one Linux, with the oldest and the newest Python. All six machines come with `release.yml`, also as a dry run, and with `ci.yml` started by hand.
A public repository gets Linux, Windows and macOS with every push. A push to main stops the run of the one before.
The wheels for Android come from one of the Linux machines. They are built and looked at there, but not tried.

### A release

`python scripts/release.py version X.Y.Z`, a part `## X.Y.Z` in `CHANGELOG.md`, and on main the tag `vX.Y.Z`. `release.yml` then builds and tries all six machines and
publishes on PyPI and as a release on GitHub, with that part of the changelog. crates.io follows when the variable `PUBLISH_CRATES` of the repository is `true`, npm when
`PUBLISH_NPM` is. Both know the repository only for a package that is there already, so the first version is another way: on crates.io with a token as the secret
`CARGO_REGISTRY_TOKEN` of the environment `crates-io`, on npm by hand with the `.tgz` of the release. npm forgets a new trusted publisher after two days without a release.

## Adding to it

A new input or want gets a row in `docs/format.md` and a place in a course: a test of the crate `karyo` compares both with the names that it has seen.

The examples run with answers written down before. `examples/with_a_real_model.py` asks a service with the API of OpenAI.
