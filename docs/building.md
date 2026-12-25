# Working on Karyo

| Folder | What it is |
|---|---|
| `rust/` | the crate `karyo`: the kernel. It depends on nothing and knows no other folder |
| `vault/` | a session in a KohakuVault file, a crate of its own that is not published |
| `python/` | the package `karyo` for Python: the binding in `src/`, and `Kernel` for asyncio in `karyo/creature/aio.py` |

All have one version, in `Cargo.toml`. What is one agent lies below `creature` in every one of them.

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
```

The examples run with answers written down before. `examples/with_a_real_model.py` asks a service with the API of OpenAI.
