---
title: TypeScript 和 JavaScript
summary: 從第一行到把 session 存成檔案或存在瀏覽器裡，一個 agent 的完整寫法，在 Node、Deno 和網頁裡都能用。
of: 5c765a8951
---

`Kernel` 就是一個完整的 agent，只差該由你寫的部分。用 `put` 把發生的事送進去，`for await` 會告訴你接下來要做什麼：呼叫模型、決定某個 tool call 能不能跑、執行 tool。你做完之後，把結果回給同一個 want。它跟 [Python](README.md) 的 `Kernel` 一樣，底層的核心是 WebAssembly。

<!-- if pypi -->
```bash
npm install @kohaku-lab/karyo
```

Node、Deno 和瀏覽器裡的網頁都能跑，沒有其他相依套件。

<!-- end -->
## 一個完整的 agent

<!-- code: smallest.mts -->

把這個檔案存成空資料夾裡的 `smallest.mts`，再用 Node 24 以上執行：

```sh
npm init -y
npm install @kohaku-lab/karyo
node smallest.mts
```

用 JavaScript 的話，檔名改成 `smallest.mjs`，型別拿掉。

這裡模型的回覆是事先寫好的。真的模型也是一個 async generator：收到訊息列表，服務送來什麼就 yield 什麼，文字或 `ToolCall`。

## 它會要你做什麼

| `want.type` | 你要做的事 | 怎麼回答 |
|---|---|---|
| `ask_model` | 把 `want.messages` 送給模型 | `want.start(() => model(want.messages))`，或逐段 `answer(piece)` 再 `end()` |
| `may_call` | 決定能不能執行，可以先問人 | `want.run()` 或 `want.refuse(why)` |
| `call_tool` | 執行 tool | `want.start(tools)`，或 `done(result)`、`fail(why)` |
| `turn_over` | 不必處理。`how` 是結束的方式，`why` 是失敗的原因 | |

其他的 want 要在 `Kernel.open` 打開才會出現：[Karyo 決定了什麼、怎麼改](choices.md)。

`want.start(tools)` 接受你所有的 tool，一個名稱對應一個函式。模型指定哪一個，就用它寫的參數執行哪一個。函式丟出的錯誤會變成模型看得到的錯誤；名稱不存在也一樣。每個 tool 的第二個參數是 `AbortSignal`，把它交給 `fetch`，停止時請求也會一起中斷。

## 加上規則和 session

<!-- code: karyo/typescript/hero.mts -->

`model` 和 `tools` 由你寫，寫法跟第一個範例一樣。session 存在 `garden` 這個檔案。

## 中途插話、停止、回到前面

tool 還在跑，有人傳了訊息。tool call 移到背景繼續跑，模型馬上被呼叫：

<!-- code: karyo/typescript/cases.mts#say -->

停止。這一輪的 tool call 會被要求停止，有五秒收尾。停止後每個都有結果，所以對話能繼續：

<!-- code: karyo/typescript/cases.mts#stop -->

從前兩則訊息分出新的一條，後面接不同的話。先前用 `kernel.line` 拿到的內容不會變：

<!-- code: karyo/typescript/cases.mts#back -->

回答 `may_call` 時，可以讓會改東西的 tool call 照順序跑：

<!-- code: karyo/typescript/cases.mts#order -->

`put` 的回傳值可以 await，會得到這一輪怎麼結束。

## 重啟後接著做

<!-- code: karyo/typescript/cases.mts#power -->

有 storage 時，每一步都會在 tool 開始前存好。重新開啟後，agent 會接著做程式結束時還沒做完的事。tool call 不會自己重跑，模型會知道哪些被中斷；哪些可以安全地重跑，用 `rerun` 這個選項指定。

| storage | 從哪裡 import | 存在哪裡 |
|---|---|---|
| `FileStorage` | `@kohaku-lab/karyo/node` | 檔案，Python 和 Rust 也讀得到 |
| `PageStorage` | `@kohaku-lab/karyo/page` | 瀏覽器的 IndexedDB |
| `MemoryStorage` | `@kohaku-lab/karyo` | 記憶體，程式結束就沒了 |

想存進資料表或別的服務，就自己寫兩個方法。下面是完整的寫法：

<!-- code: karyo/typescript/parts/storage.mts -->

## 在網頁裡

`Kernel.open()` 會在自己的 script 旁邊找 `karyo.wasm`。用了 bundler 之後，檔案可能在別的位置，這時寫 `Kernel.open({ karyo: await load(address) })`，`load` 在同一個套件裡。`PageStorage` 的每個 session 一次只能由一個網頁寫入，第二個會被拒絕。agent 用不到了，就呼叫 `await kernel.close()`。

## 接上真的模型

一個會查庫存的店員，支援任何 OpenAI 相容 API：

<!-- code: karyo/typescript/clerk.mts -->

## 延伸閱讀

- [Karyo 決定了什麼、怎麼改](choices.md)，附 TypeScript 的寫法
- [host 要做的事](host.md)：想直接用底層的 `Core` 自己寫迴圈時看這頁。`Core` 一次推進一步，回傳一串 want，最小的範例是 [`steps.ts`](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts)
