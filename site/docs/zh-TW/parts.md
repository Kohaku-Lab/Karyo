---
title: 只拿一個元件來用
summary: 單獨使用訊息佇列、tool call 順序、對話和紀錄。
of: 8f2e6b3008
---

在 Python 和 Rust 裡，每個元件都能單獨使用。

| 元件 | 什麼時候單獨用 |
|---|---|
| `Queue` | 人、計時器和其他程式都會送訊息來，每一則都要讀到，而且只讀一次 |
| `Calls` | 有些工作要平行跑，有些要照順序，每一件都要有一個結果 |
| `Line` | 你保存的對話會開分支、會縮短 |
| `Session` | 好幾方寫進同一份紀錄，順序要一致 |
| `Core` | 你要自己跑迴圈，不用 asyncio。TypeScript 也有這一個：[`steps.ts`](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts)；Rust 的範例是 [`steps.rs`](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs) |

<!-- pieces: queue -->

`Core` 收進一件發生的事，回傳它要你做的事，就結束了。裡面沒有時鐘、沒有 thread，也沒有 await，所以同樣的事件一定得到同樣的 want。[host 要做的事](host.md)只有一頁。
