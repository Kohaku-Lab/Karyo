---
title: "Killed, and opened again"
summary: "What is on disk before a tool begins, and where the record is."
---

<!-- pieces: power -->

With a session, a call is in the file before its tool begins. When the program is killed and you open the same file again, the agent goes on where it stood. No call runs a second time: the model is told which ones were cut off. Such a message has `how="lost"`, and that of a call which somebody has stopped `"stopped"`.

<!-- picture: power -->

## Where the record is

| Language | Where |
|---|---|
| Python | `FileStorage`, one file; `VaultStorage`, an SQLite file; `MemoryStorage`; or a storage of your own |
| TypeScript | `FileStorage` from `@kohaku-lab/karyo/node`; `PageStorage` from `@kohaku-lab/karyo/page`, for a browser; `MemoryStorage`; or your own |
| Rust | `FileStorage`; `MemoryStorage`; or your own with the trait `Storage` |
| C, and a `Core` without `Kernel` in TypeScript | the option `rows`: a want `commit_rows` hands them to you, and you answer `rows_committed` |

The files of `FileStorage` are the same in all three. What it has committed is there also when the computer loses power. With a `VaultStorage` the last moments can be missing then;
the file stays whole. While one program writes to a file a second one is refused.

What a host has to promise about the disk is in [The duties of a host](host.md).

## What it takes

Fifty sub-agents that each asked ten times left 3,876 rows and a file of 3.6 MB, with a journal of 8.2 MB beside it while it was open. To find out where one of them stood took 3 ms. Measured with [`python/scripts/measure.py`](https://github.com/Kohaku-Lab/Karyo/blob/main/python/scripts/measure.py) on 26 December 2026, on an idle workstation with an Intel Xeon, Windows 11 and Python 3.13.
