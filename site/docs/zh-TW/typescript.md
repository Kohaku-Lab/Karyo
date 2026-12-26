---
title: TypeScript 和 JavaScript
summary: WebAssembly 版的核心，配上自己寫的迴圈，在 Node、Deno 和網頁裡都能用。
of: 655419798a
---

這個套件是 WebAssembly 版的核心，附型別。把發生的事交給 `step`，它馬上回傳接下來要做什麼，兩邊都是一般的物件。外圍的迴圈由你寫。現成的迴圈 `Kernel` 只有 [Python](README.md) 有。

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

## 它會要你做什麼

| want | 你要做的事 | 送回去的內容 |
|---|---|---|
| `ask_model` | 把 `messages` 送給模型 | 每收到一段就送 `model_said` 或 `model_called`，最後送 `model_done`；失敗送 `model_failed` |
| `may_call` | 決定能不能執行，可以先問人 | `call_decided`，內容是 `{ run: {} }` 或 `{ refuse: 原因 }` |
| `call_tool` | 執行 tool | `tool_result` |
| `cancel` | 中止那件工作 | 不用回；但如果是 `call`，還是要送 `tool_result` |
| `commit_rows` | 存下 `rows` | `rows_committed` 或 `rows_not_committed` |
| `turn_over` | 不必處理，`how` 是結束的方式 | |

其他的 want 有些只是告訴你目前的狀況，有些要在 `open` 時打開才會出現。所有欄位都在[位元組格式](format.md)，沒回覆會怎樣請看 [host 要做的事](host.md)。

## 可以直接複製的 host

上面的範例會停下來等模型和 tool。這個檔案讓它們同時進行，所以人隨時都能插話或停止。除了 `@kohaku-lab/karyo`，它不需要別的套件：可以直接複製，也可以自己寫。

<!-- code: karyo/typescript/host.mts -->

有了它，agent 只要寫自己的部分：模型、tool、tool call 能不能執行，以及紀錄存在哪裡。

<!-- code: karyo/typescript/hero.mts -->

`model` 和 `tools` 由你寫。`kept` 和 `keep` 會把 session 存成檔案，寫法在下面。

## 中途插話、停止、回到前面

tool 還在跑，有人傳了訊息。tool call 移到背景繼續跑，模型馬上被呼叫：

<!-- code: karyo/typescript/cases.mts#say -->

停止。執行中的 tool call 會收到 `cancel`，等它們結束，對話就能繼續：

<!-- code: karyo/typescript/cases.mts#stop -->

從前兩則訊息分出新的一條，後面接不同的話。先前用 `core.look().messages` 拿到的內容不會變：

<!-- code: karyo/typescript/cases.mts#back -->

回覆 `may_call` 時，可以讓會改東西的 tool call 照順序跑：

<!-- code: karyo/typescript/cases.mts#order -->

## session

核心把紀錄以 bytes 交給你，由你存起來：檔案、資料表、瀏覽器都行。下面是在 Node 存成檔案的寫法：

<!-- code: karyo/typescript/kept.mts -->

把所有紀錄交給 `open`。host 一開始就會呼叫 `core.start()`，接著做程式結束時還沒做完的事。tool call 不會自己重跑，模型會知道哪些被中斷。收到 `commit_rows`，存好之後回 `rows_committed`；在那之前，tool 不會開始執行。

## 在網頁裡

`load()` 會在自己的 script 旁邊找 `karyo.wasm`。用了 bundler 之後，檔案可能在別的位置，這時把網址或檔案內容傳給 `load`。repo 裡有[不用 bundler 的網頁範例](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html)。

agent 用不到了，就呼叫 `core.free()`。

## 接上真的模型

一個會查庫存的店員，支援任何 OpenAI 相容 API，用到上面的 host：

<!-- code: karyo/typescript/clerk.mts -->

## 延伸閱讀

- [Karyo 決定了什麼、怎麼改](choices.md)
- [host 要做的事](host.md)：順序、絕對不能做的事，以及 session 需要什麼
