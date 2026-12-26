---
title: 只拿一个组件来用
summary: 单独使用事件队列、调用顺序、对话和记录。
of: 8f2e6b3008
---

在 Python 和 Rust 里，每个组件都能单独使用。

| 组件 | 什么时候单独用 |
|---|---|
| `Queue` | 人、定时器和其他程序都要发事件进来，每一件都要处理到，而且只处理一次 |
| `Calls` | 有些工作要并行，有些要按顺序，每一件都要有一个结果 |
| `Line` | 你保存的对话要支持开分支和缩短 |
| `Session` | 多方写入同一份记录，并且要就顺序达成一致 |
| `Core` | 你想自己驱动循环，不用 asyncio。TypeScript 也有这一个：[`steps.ts`](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts)；Rust 的示例是 [`steps.rs`](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs) |

<!-- pieces: queue -->

`Core` 接收一件发生的事，返回它要你做的事，调用就结束了。里面没有时钟、没有线程，也没有 await，所以同样的事件一定得到同样的 want。[host 要做的事](host.md)一页就讲完了。
