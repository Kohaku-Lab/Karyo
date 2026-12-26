---
title: 进程被杀，再重新打开
summary: 工具开始前硬盘上有什么，以及记录存在哪里。
of: a685605956
---

<!-- pieces: power -->

有 session 时，工具开始执行之前，这次调用已经写进文件。进程被杀掉后重新打开同一个文件，Agent 会从原来的地方接着做。任何工具调用都不会自动重跑，模型会知道哪些被中断。这类调用的消息带 `how="lost"`；被人停止的调用则是 `"stopped"`。

<!-- picture: power -->

## 记录存在哪里

| 语言 | 存在哪里 |
|---|---|
| Python | `FileStorage`（一个文件）、`VaultStorage`（SQLite 文件）、`MemoryStorage`，或自己实现的存储 |
| TypeScript | `@kohaku-lab/karyo/node` 的 `FileStorage`、给浏览器用的 `PageStorage`（在 `@kohaku-lab/karyo/page`）、`MemoryStorage`，或自己实现的 |
| Rust | `FileStorage`、`MemoryStorage`，或自己实现 `Storage` 这个 trait |
| C，以及 TypeScript 里不用 `Kernel` 的 `Core` | 用 `rows` 选项：`commit_rows` 这个 want 把记录交给你，存好后回 `rows_committed` |

`FileStorage` 的文件在三种语言里都一样。它写入完成的内容，断电后也还在。用 `VaultStorage` 的话，断电时最后一小段可能丢失，但文件不会损坏。一个程序正在写入文件时，第二个会被拒绝。

host 对硬盘要保证什么，请看 [host 要做的事](host.md)。

## 开销有多大

50 个子代理各调用模型十次，留下 3,876 条记录，文件 3.6 MB；打开期间旁边还有一个 8.2 MB 的 journal 文件。查出其中一个子代理做到哪里，花了 3 毫秒。2026 年 12 月 26 日用 [`python/scripts/measure.py`](https://github.com/Kohaku-Lab/Karyo/blob/main/python/scripts/measure.py) 测量：空闲的 Intel Xeon 工作站、Windows 11、Python 3.13。
