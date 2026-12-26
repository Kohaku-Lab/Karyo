---
title: 程式被砍掉，再重新開啟
summary: tool 開始前硬碟上有什麼，以及紀錄存在哪裡。
of: a685605956
---

<!-- pieces: power -->

有 session 時，tool call 會先寫進硬碟，tool 才開始執行。程式被砍掉後重新開啟同一個檔案，agent 會從原本的地方接著做。tool call 不會自己跑第二次，模型會知道哪些被中斷。這樣的訊息有 `how="lost"`；被人停止的則是 `"stopped"`。

<!-- picture: power -->

## 紀錄存在哪裡

| 語言 | 存在哪裡 |
|---|---|
| Python | `FileStorage`（一個檔案）、`VaultStorage`（SQLite 檔案）、`MemoryStorage`，或自己寫的 storage |
| TypeScript | `@kohaku-lab/karyo/node` 的 `FileStorage`、給瀏覽器用的 `PageStorage`（在 `@kohaku-lab/karyo/page`）、`MemoryStorage`，或自己寫的 |
| Rust | `FileStorage`、`MemoryStorage`，或自己實作 `Storage` 這個 trait |
| C，以及 TypeScript 裡不用 `Kernel` 的 `Core` | 用 `rows` 選項：`commit_rows` 這個 want 把紀錄交給你，存好後回 `rows_committed` |

`FileStorage` 的檔案在三種語言裡都一樣。它寫入完成的內容，斷電後也還在。用 `VaultStorage` 的話，斷電時最後一小段可能遺失，但檔案不會損毀。一個程式正在寫入檔案時，第二個會被拒絕。

host 對硬碟要保證什麼，請看 [host 要做的事](host.md)。

## 需要多少空間

50 個 sub-agent 各呼叫模型十次，留下 3,876 筆紀錄，檔案 3.6 MB；開啟期間旁邊另有 8.2 MB 的 journal。查出其中一個 sub-agent 做到哪裡，花了 3 毫秒。2026 年 12 月 26 日用 [`python/scripts/measure.py`](https://github.com/Kohaku-Lab/Karyo/blob/main/python/scripts/measure.py) 量測；機器是閒置中的 Intel Xeon 工作站，Windows 11、Python 3.13。
