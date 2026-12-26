---
title: TypeScript 和 JavaScript
summary: WebAssembly 版的核心，配上自己写的循环，在 Node、Deno 和网页里都能用。
of: 655419798a
---

这个包是 WebAssembly 版的核心，附类型。把发生的事交给 `step`，它马上返回接下来要做什么，两边都是普通的对象。外围的循环由你写。现成的循环 `Kernel` 只有 [Python](README.md) 有。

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

## 它要你做什么

| want | 你要做的事 | 送回去的内容 |
|---|---|---|
| `ask_model` | 把 `messages` 发给模型 | 每收到一段就送 `model_said` 或 `model_called`，最后送 `model_done`；失败送 `model_failed` |
| `may_call` | 决定能不能执行，可以先问人 | `call_decided`，内容是 `{ run: {} }` 或 `{ refuse: 原因 }` |
| `call_tool` | 执行工具 | `tool_result` |
| `cancel` | 中止那项工作 | 不用回；但如果是 `call`，还是要送 `tool_result` |
| `commit_rows` | 存下 `rows` | `rows_committed` 或 `rows_not_committed` |
| `turn_over` | 不用处理，`how` 是结束的方式 | |

其他的 want 有些只是告诉你当前的情况，有些要在 `open` 时打开才会出现。所有字段都在[字节格式](format.md)，不回会怎样请看 [host 要做的事](host.md)。

## 可以直接复制的 host

上面的示例会停下来等模型和工具。这个文件让它们同时进行，所以人随时都能插话或停止。它只依赖 `@kohaku-lab/karyo`：直接复制，或者自己写一个都行。

<!-- code: karyo/typescript/host.mts -->

基于它的 Agent 只需写自己特有的部分：模型、工具、某次调用能不能执行，以及记录存在哪里。

<!-- code: karyo/typescript/hero.mts -->

`model` 和 `tools` 由你写。`kept` 和 `keep` 会把 session 存成文件，写法在下面。

## 中途插话、停止、回到前面

工具还在跑，有人发了消息。工具调用移到后台继续跑，模型马上被调用：

<!-- code: karyo/typescript/cases.mts#say -->

停止。运行中的工具调用会收到 `cancel`，等它们结束，对话就能继续：

<!-- code: karyo/typescript/cases.mts#stop -->

从前两条消息处分出一个新分支，后面接不同的话。之前用 `core.look().messages` 拿到的内容不会变：

<!-- code: karyo/typescript/cases.mts#back -->

回复 `may_call` 时，可以让会修改东西的调用按顺序执行：

<!-- code: karyo/typescript/cases.mts#order -->

## session

核心把记录以字节交给你，由你存起来：文件、数据表、浏览器都行。下面是在 Node 里存成文件的写法：

<!-- code: karyo/typescript/kept.mts -->

把所有记录交给 `open`。host 启动时先调用 `core.start()`，它会接着做上次程序结束时还没做完的事。工具调用不会自己重跑，模型会知道哪些被中断。收到 `commit_rows`，存好之后回 `rows_committed`；在那之前，工具不会开始执行。

## 在网页里

`load()` 会在自己的脚本旁边找 `karyo.wasm`。用了打包工具之后，文件可能在别的位置，这时把地址或文件内容传给 `load`。仓库里有[不用打包工具的网页示例](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html)。

不再需要某个 Agent 时，调用 `core.free()`。

## 接上真实模型

一个会查库存的店员，支持任何兼容 OpenAI API 的服务，用到上面的 host：

<!-- code: karyo/typescript/clerk.mts -->

## 延伸阅读

- [Karyo 决定了什么、怎么改](choices.md)
- [host 要做的事](host.md)：顺序、绝对不能做的事，以及 session 需要什么
