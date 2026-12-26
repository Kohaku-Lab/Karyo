---
title: TypeScript 和 JavaScript
summary: 从第一行到把 session 存成文件或存在浏览器里，一个 Agent 的完整写法，在 Node、Deno 和网页里都能用。
of: 5c765a8951
---

`Kernel` 就是一个完整的 Agent，只差该由你写的部分。发生的事用 `put` 送进去，`for await` 会告诉你要做什么：调用模型、决定某次工具调用能不能执行、执行工具。你做完之后，把结果回给同一个 want。它和 [Python](README.md) 的 `Kernel` 一样，底层的核心是 WebAssembly。

<!-- if pypi -->
```bash
npm install @kohaku-lab/karyo
```

Node、Deno 和浏览器里的网页都能跑，没有其他依赖。

<!-- end -->
## 一个完整的 Agent

<!-- code: smallest.mts -->

把这个文件存成空文件夹里的 `smallest.mts`，再用 Node 24 及以上运行：

```sh
npm init -y
npm install @kohaku-lab/karyo
node smallest.mts
```

用 JavaScript 的话，文件名改成 `smallest.mjs`，类型去掉。

这里模型的回复是事先写好的。接真实模型时，它同样是一个 async generator：收到消息列表，服务返回什么就 yield 什么，文字或 `ToolCall`。

## 它要你做什么

| `want.type` | 你要做的事 | 怎么回答 |
|---|---|---|
| `ask_model` | 把 `want.messages` 发给模型 | `want.start(() => model(want.messages))`，或逐段 `answer(piece)` 再 `end()` |
| `may_call` | 决定能不能执行，可以先问人 | `want.run()` 或 `want.refuse(why)` |
| `call_tool` | 执行工具 | `want.start(tools)`，或 `done(result)`、`fail(why)` |
| `turn_over` | 什么都不用做。`how` 是结束的方式，`why` 是失败的原因 | |

其他的 want 要在 `Kernel.open` 时打开才会出现：[Karyo 决定了什么、怎么改](choices.md)。

`want.start(tools)` 接受你所有的工具，一个名称对应一个函数。模型指定哪一个，就用它写的参数执行哪一个。函数抛出的错误会变成模型看得到的错误；名称不存在也一样。每个工具的第二个参数是 `AbortSignal`，把它交给 `fetch`，停止时请求也会一起中断。

## 加上规则和 session

<!-- code: karyo/typescript/hero.mts -->

`model` 和 `tools` 由你写，写法和第一个示例一样。session 存在 `garden` 这个文件里。

## 中途插话、停止、回到前面

工具还在跑，有人发了消息。工具调用移到后台继续跑，模型马上被调用：

<!-- code: karyo/typescript/cases.mts#say -->

停止。这一轮的工具调用会被要求停止，有五秒收尾。停止后每次调用都有结果，所以对话能继续：

<!-- code: karyo/typescript/cases.mts#stop -->

从前两条消息处分出一个新分支，后面接不同的话。之前用 `kernel.line` 拿到的内容不会变：

<!-- code: karyo/typescript/cases.mts#back -->

回答 `may_call` 时，可以让会修改东西的调用按顺序执行：

<!-- code: karyo/typescript/cases.mts#order -->

await `put` 的返回值，就知道这一轮是怎么结束的。

## 重启后接着做

<!-- code: karyo/typescript/cases.mts#power -->

有 storage 时，每一步都会在工具开始前存好。重新打开后，Agent 会接着做程序结束时还没做完的事。任何调用都不会自己重跑，模型会知道哪些被中断；哪些可以安全地重跑，用 `rerun` 这个选项指定。

| storage | 从哪里 import | 存在哪里 |
|---|---|---|
| `FileStorage` | `@kohaku-lab/karyo/node` | 文件，Python 和 Rust 也读得到 |
| `PageStorage` | `@kohaku-lab/karyo/page` | 浏览器的 IndexedDB |
| `MemoryStorage` | `@kohaku-lab/karyo` | 内存，程序结束就没了 |

想存进数据表或别的服务，就自己写两个方法。下面是完整的写法：

<!-- code: karyo/typescript/parts/storage.mts -->

## 在网页里

`Kernel.open()` 会在自己的脚本旁边找 `karyo.wasm`。用了打包工具之后，文件可能在别的位置，这时写 `Kernel.open({ karyo: await load(address) })`，`load` 在同一个包里。`PageStorage` 的每个 session 同一时间只能由一个网页写入，第二个会被拒绝。不再需要某个 Agent 时，调用 `await kernel.close()`。

## 接上真实模型

一个会查库存的店员，支持任何兼容 OpenAI API 的服务：

<!-- code: karyo/typescript/clerk.mts -->

## 延伸阅读

- [Karyo 决定了什么、怎么改](choices.md)，附 TypeScript 的写法
- [host 要做的事](host.md)：想直接用底层的 `Core` 自己写循环时看这页。`Core` 一次推进一步，返回一串 want，最小的示例是 [`steps.ts`](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts)
