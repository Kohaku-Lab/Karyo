---
title: Kernel
summary: 從第一行到重啟後接著做，一個 agent 的完整寫法。這裡的每段程式碼都不需要 API key 就能跑。
of: aeac5e4c97
---

`Kernel` 就是一個完整的 agent，只差該由你寫的部分。用 `put` 把發生的事送進去，`async for` 會告訴你接下來要做什麼：呼叫模型、決定某個 tool call 能不能跑、執行 tool。你做完之後，把結果回給同一個 want。

這一頁講 Python。[Rust](rust.md) 以及 [TypeScript 和 JavaScript](typescript.md) 有同樣的 `Kernel`。[C](c.md) 直接用它底層的核心，迴圈要自己寫。

<!-- if pypi -->
```bash
pip install karyo
```

需要 Python 3.10 以上，沒有其他相依套件。

<!-- end -->
## 一個完整的 agent

<!-- code: smallest.py -->

這裡模型的回覆是事先寫好的。真的模型也是一個 async generator：收到訊息列表，服務送來什麼就 yield 什麼，文字或 `ToolCall`。[接上真的模型](examples/with_a_real_model.md)有現成的寫法，支援任何 OpenAI 相容 API。

## `Kernel` 會要你做什麼

| want | 你要做的事 | 怎麼回答 |
|---|---|---|
| `AskModel(messages)` | 把訊息送給模型 | `want.start(want.answer_all(pieces))`，或逐段 `answer(piece)` 再 `end()` |
| `MayCall(name, args)` | 決定能不能執行，可以先問人 | `want.run()` 或 `want.refuse(why)` |
| `CallTool(name, args)` | 執行 tool | `want.start(tools)`，或 `done(result)`、`fail(why)` |
| `TurnOver(how)` | 不必處理。`how` 是 `ok`、`stopped`、`failed`、`refused` 或 `suspended` | |

`want.start(work)` 接受一個 coroutine，跟迴圈並行執行，不再需要時會自動取消。回傳值就是結果；丟出的 exception 會變成模型看得到的錯誤。

`want.start(tools)` 接受你所有的 tool，也就是一個用名稱對應函式的 dict。模型指定哪一個，就用它寫的參數執行哪一個。名稱或參數寫錯了，也會變成模型看得到的錯誤。

下面的例子都用同一個迴圈：

<!-- code: garden.py -->

## 中途收到訊息

`put` 隨時都能呼叫，訊息可以來自人、計時器或另一個 agent。

<!-- code: talk.py -->

第二則訊息沒有等 tool 跑完。那個 call 移到背景繼續跑，結束後才回報結果。`own_turn` 讓計時器的訊息自成一輪，不跟人說的話併在一起。`put` 的回傳值可以 await，會得到這一輪怎麼結束。

## 哪些 call 可以跑、怎麼跑

迴圈裡的 `may` 由你寫，每個 call 都會先經過它。

<!-- code: tools.py -->

同一則回覆裡的 call 預設平行執行。會改東西的用 `ordered` 排成一個接一個；`after=[ids]` 讓一個 call 等另外幾個；`background=True` 讓這一輪不等它。模型讀到結果的順序，就是它發出呼叫的順序。

想先問使用者，就寫 `want.start(ask_the_user(want))`。這時只有這個 call，以及模型寫在它後面的內容會等。

## 停止

<!-- code: stop.py -->

被要求停止的 tool 有五秒收尾，也可以用 `want.start(work, patience=...)` 指定秒數。停止後每個 call 都有結果，所以對話能繼續。

## 回到前面、開分支、縮短

對話是一條 `Line`，本身不會被改動。要改就組出另一條，相同的訊息兩條共用。

<!-- code: lines.py -->

## 重啟後接著做

<!-- code: keep.py -->

有 session 時，每一步都會在 tool 開始前寫進檔案。沒有 call 會自己跑第二次：模型會被告知哪些被中斷了；哪些可以安全地重跑，用 `rerun` 指定。Rust 和 Node 也能讀同一個檔案。

## sub-agent

sub-agent 就是同一個 session 裡的另一個 `Kernel`，用自己的名字。

<!-- code: helper.py -->

## 決定更多細節

Karyo 自己做的決定，都可以改由你來做。例如加上 `choose=True`，它會問你這一輪要讀哪些訊息，沒挑的繼續等：

<!-- code: choose.py -->

所有決定點都列在[Karyo 決定了什麼、怎麼改](choices.md)。能改到什麼程度，可以看這三支程式：[模仿 pi](examples/in_the_way_of_pi.md)、[模仿 Claude Code](examples/in_the_way_of_claude_code.md)、[模仿 agy](examples/in_the_way_of_agy.md)。

## 延伸閱讀

- [外掛](examples/3_plugin.md)：設上限、先問使用者、修改 tool call
- [全部自己寫](examples/7_all_your_own.md)：模型、tool、計時器、輸出、紀錄都是自己的
- [host 要做的事](host.md)：不想用 asyncio，或要用別的語言時
- [API](reference/README.md)：所有名稱和型別
