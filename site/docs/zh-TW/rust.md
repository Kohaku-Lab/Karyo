---
title: Rust
summary: 用自己寫的迴圈跑核心，從第一行到把 session 存成檔案。
of: 052eae5618
---

這個 crate 包含核心和各個元件。它不開 thread，也不看時鐘：把發生的事交給 `step`，它馬上回傳接下來要做什麼。外圍的迴圈由你寫，可以像這一頁用 thread，也可以用你慣用的 async runtime。現成的迴圈 `Kernel` 只有 [Python](README.md) 有。

<!-- if pypi -->
```bash
cargo add karyo
```

需要 Rust 1.87 以上，沒有其他相依套件。所有名稱都在 [docs.rs](https://docs.rs/karyo)。

<!-- end -->
## 一個完整的 agent

<!-- code: smallest.rs -->

每一步回傳的 want 要照順序做。每個事件都有 `tag`，是你自己給的編號，不能重複。這裡的內容用 `String`；想放圖片之類的東西，就替自己的型別實作 `Content` 這個 trait。

## 它會要你做什麼

| `Want` | 你要做的事 | 送回去的內容 |
|---|---|---|
| `AskModel { request, .. }` | 把 `core.line()` 送給模型 | 每收到一段就送 `ModelSaid` 或 `ModelCalled`，最後送 `ModelDone`；失敗送 `ModelFailed` |
| `MayCall { question, tool_call }` | 決定能不能執行，可以先問人 | `CallDecided`，內容是 `Decision::Run` 或 `Decision::Refuse` |
| `CallTool { call, run, .. }` | 執行 tool | `ToolResult` |
| `Cancel(work)` | 中止那件工作 | 不用回；但如果是 tool call，還是要送 `ToolResult` |
| `CommitRows(up_to)` | 把 session 寫進硬碟 | `RowsCommitted` 或 `RowsNotCommitted` |
| `Tell(notice)` | 不必處理，只是告訴你目前的狀況，例如 `TurnOver` | |

其他的 want 要在 `Options` 打開才會出現。完整的清單，以及沒回覆會怎樣，請看 [host 要做的事](host.md)。

## 可以直接複製的 host

上面的範例會停下來等模型和 tool。這個檔案把它們放到 thread 上跑，所以人隨時都能插話或停止。除了這個 crate，它不需要別的套件：可以直接複製，也可以自己寫。

<!-- code: karyo/rust/src/host.rs -->

有了它，agent 只要寫自己的部分：模型、tool call 能不能執行，以及 tool。

<!-- code: karyo/rust/src/bin/hero.rs -->

`my_model` 和 `my_tool` 由你寫。`open` 會把 session 存成檔案，寫法在下面。這一頁範例裡的 `karyo_pieces`，放進你自己的程式（加上 `mod host;` 和 `mod kept;`）時要改成 `crate`。

## 中途插話、停止、回到前面

前兩段程式裡的 `happened` 就是 `host.sender()`，任何 thread 都能用它回報發生的事。

tool 還在跑，有人傳了訊息。tool call 移到背景繼續跑，模型馬上被呼叫：

<!-- code: karyo/rust/src/bin/cases.rs#say -->

停止。執行中的 tool call 會收到 `Cancel`，等它們結束，對話就能繼續：

<!-- code: karyo/rust/src/bin/cases.rs#stop -->

從前兩則訊息分出新的一條，後面接不同的話。原本那條還在：

<!-- code: karyo/rust/src/bin/cases.rs#back -->

回覆 `MayCall` 時，可以讓會改東西的 tool call 照順序跑：

<!-- code: karyo/rust/src/bin/cases.rs#order -->

## 把 session 存成檔案

這個 crate 只提供存在記憶體的 session。要存進檔案或資料庫，就實作 `Storage` 的三個方法。下面是完整的寫法，檔案裡的每一行用 `serde_json` 讀寫：

<!-- code: karyo/rust/src/kept.rs -->

`open("garden")` 開啟的 session 下次還能接著用，`in_memory()` 的會隨程式結束而消失。host 一開始就會呼叫 `core.start()`，接著做程式結束時還沒做完的事。tool call 不會自己重跑，模型會知道哪些被中斷。收到 `CommitRows(up_to)` 就呼叫 `session.commit(up_to)`；tool call 寫進硬碟之前，tool 不會開始執行。

## 接上真的模型

一個會查庫存的店員，支援任何 OpenAI 相容 API。用到上面的 host、`serde_json`，以及打開 `json` feature 的 `ureq`。

<!-- code: karyo/rust/src/bin/clerk.rs -->

## 延伸閱讀

- [Karyo 決定了什麼、怎麼改](choices.md)
- [host 要做的事](host.md)：順序、絕對不能做的事，以及 session 需要什麼
