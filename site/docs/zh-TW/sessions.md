---
title: 程式被砍掉，再重新開啟
summary: tool 開始前硬碟上有什麼，以及紀錄存在哪裡。
of: 89e6fa9030
---

<!-- pieces: power -->

有 session 時，tool call 會先寫進硬碟，tool 才開始執行。程式被砍掉後重新開啟同一個檔案，agent 會從原本的地方接著做。tool call 不會自己跑第二次，模型會知道哪些被中斷。如果是電腦斷電，最後一小段可能遺失，但檔案不會損毀。

<!-- picture: power -->

## 紀錄存在哪裡

| 語言 | 存在哪裡 |
|---|---|
| Python | `VaultStorage`（檔案）、`MemoryStorage`，或自己寫的 storage |
| Rust | `MemoryStorage`，或自己實作 `Storage` 這個 trait |
| TypeScript、C | 用 `rows` 選項：`commit_rows` 這個 want 把紀錄交給你，存好後回 `rows_committed` |

host 對硬碟要保證什麼，請看 [host 要做的事](host.md)。

## 需要多少空間

50 個 sub-agent 各呼叫模型十次，留下 3,876 筆紀錄，檔案 3.6 MB；開啟期間旁邊另有 8.2 MB 的 journal。查出其中一個 sub-agent 做到哪裡，花了 3 毫秒。2026 年 12 月 26 日用 [`python/scripts/measure.py`](https://github.com/Kohaku-Lab/Karyo/blob/main/python/scripts/measure.py) 量測；機器是閒置中的 Intel Xeon 工作站，Windows 11、Python 3.13。
