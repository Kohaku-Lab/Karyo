---
title: Rust
summary: 從第一行到把 session 存成檔案，一個 agent 的完整寫法，用 thread 或你慣用的 async runtime 都行。
of: 53986f2f63
---

`Kernel` 就是一個完整的 agent，只差該由你寫的部分。用 `put` 把發生的事送進去，再用 `for` 迴圈讀它，它會告訴你接下來要做什麼：呼叫模型、決定某個 tool call 能不能跑、執行 tool。你做完之後，把結果回給同一個 want。它跟 [Python](README.md) 的 `Kernel` 一樣，而且不綁任何 async runtime。

<!-- if pypi -->
```bash
cargo add karyo
```

需要 Rust 1.89 以上，沒有其他相依套件。所有名稱都在 [docs.rs](https://docs.rs/karyo)。

<!-- end -->
## 一個完整的 agent

<!-- code: smallest.rs -->

這裡模型的回覆是事先寫好的。`start_thread` 會在另一個 thread 上執行函式，迴圈不必等它。tool 用 `Err` 回傳的內容，會變成模型看得到的錯誤。

這裡的內容用 `String`；想放圖片之類的東西，就替自己的型別實作 `Content` 這個 trait。

## 它會要你做什麼

| `Want` | 你要做的事 | 怎麼回答 |
|---|---|---|
| `AskModel` | 把 `want.messages()` 送給模型 | `want.start_thread(model)`，在裡面每收到一段文字或一個 `ToolCall`，就呼叫 `want.answer(piece)` |
| `MayCall` | 決定能不能執行，可以先問人 | `want.run()` 或 `want.refuse(why)` |
| `CallTool` | 用 `want.args` 執行名稱是 `want.name` 的 tool | `want.start_thread(tool)`，或 `done(result)`、`fail(why)` |
| `TurnOver` | 不必處理。`how` 是結束的方式，`why` 是失敗的原因 | |

其他的 want 要在 `Options` 打開才會出現：[Karyo 決定了什麼、怎麼改](choices.md)。

用 async runtime 的話，`kernel.next().await` 會給你下一個 want；`want.start(work)` 接受一個回傳 future 的函式，由迴圈自己 poll，不再需要時就丟掉。在 thread 上跑的工作，要不時用 `want.is_cancelled()` 看看還需不需要繼續。

## 加上規則和 session

<!-- code: karyo/rust/src/bin/hero.rs -->

`my_model` 和 `my_tool` 由你寫，寫法跟第一個範例一樣。session 存在 `garden` 這個檔案。

## 中途插話、停止、回到前面

`kernel.clone()` 得到的是同一個 agent，所以迴圈在跑的時候，別的 thread 也能跟它說話。

tool 還在跑，有人傳了訊息。tool call 移到背景繼續跑，模型馬上被呼叫：

<!-- code: karyo/rust/src/bin/cases.rs#say -->

停止。這一輪的 tool call 會被要求停止，有五秒收尾。停止後每個都有結果，所以對話能繼續：

<!-- code: karyo/rust/src/bin/cases.rs#stop -->

從前兩則訊息分出新的一條，後面接不同的話。原本那條還在：

<!-- code: karyo/rust/src/bin/cases.rs#back -->

回答 `MayCall` 時，可以讓會改東西的 tool call 照順序跑：

<!-- code: karyo/rust/src/bin/cases.rs#order -->

`put` 會回傳一個 `Turn`，告訴你這一輪怎麼結束：可以 await，也可以在沒有跑迴圈的 thread 上呼叫 `wait()`。

## 重啟後接著做

<!-- code: karyo/rust/src/bin/cases.rs#power -->

有 session 時，每一步都會在 tool 開始前寫進檔案。重新開啟後，agent 會接著做程式結束時還沒做完的事。tool call 不會自己重跑，模型會知道哪些被中斷；哪些可以安全地重跑，用 `Kernel::builder().rerun(...)` 指定。Python 和 Node 也能讀同一個檔案。

想存進資料表或別的服務，就實作 `Storage` 的三個方法。下面是完整的寫法：

<!-- code: karyo/rust/src/bin/part_storage.rs -->

## 接上真的模型

一個會查庫存的店員，支援任何 OpenAI 相容 API。需要 `serde_json`，以及打開 `json` feature 的 `ureq`。

<!-- code: karyo/rust/src/bin/clerk.rs -->

## 延伸閱讀

- [Karyo 決定了什麼、怎麼改](choices.md)，附 Rust 的寫法
- [host 要做的事](host.md)：想直接用底層的 `Core` 自己寫迴圈時看這頁。`Core` 不開 thread，也不看時鐘，最小的範例是 [`steps.rs`](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs)
