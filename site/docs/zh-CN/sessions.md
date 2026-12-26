---
title: 进程被杀，再重新打开
summary: 工具开始前硬盘上有什么，以及记录存在哪里。
of: 89e6fa9030
---

<!-- pieces: power -->

有 session 时，工具开始执行之前，这次调用已经写进文件。进程被杀掉后重新打开同一个文件，Agent 会从原来的地方接着做。任何工具调用都不会自动重跑，模型会知道哪些被中断。如果是电脑断电，最后一小段记录可能丢失，但文件不会损坏。

<!-- picture: power -->

## 记录存在哪里

| 语言 | 存在哪里 |
|---|---|
| Python | `VaultStorage`（文件）、`MemoryStorage`，或自己实现的存储 |
| Rust | `MemoryStorage`，或自己实现 `Storage` 这个 trait |
| TypeScript、C | 用 `rows` 选项：`commit_rows` 这个 want 把记录交给你，存好后回 `rows_committed` |

host 对硬盘要保证什么，请看 [host 要做的事](host.md)。

## 开销有多大

50 个子代理各调用模型十次，留下 3,876 条记录，文件 3.6 MB；打开期间旁边还有一个 8.2 MB 的 journal 文件。查出其中一个子代理做到哪里，花了 3 毫秒。2026 年 12 月 26 日用 [`python/scripts/measure.py`](https://github.com/Kohaku-Lab/Karyo/blob/main/python/scripts/measure.py) 测量：空闲的 Intel Xeon 工作站、Windows 11、Python 3.13。
