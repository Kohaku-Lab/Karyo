---
title: Rust
summary: 用自己写的循环跑核心，从第一行到把 session 存成文件。
of: 052eae5618
---

这个 crate 包含核心和各个组件。它不开线程，也不读时钟：把发生的事交给 `step`，它马上返回接下来要做什么。外围的循环由你写，可以像这一页用线程，也可以用你习惯的异步运行时。现成的循环 `Kernel` 只有 [Python](README.md) 有。

<!-- if pypi -->
```bash
cargo add karyo
```

需要 Rust 1.87 及以上，没有其他依赖。所有名称都在 [docs.rs](https://docs.rs/karyo)。

<!-- end -->
## 一个完整的 Agent

<!-- code: smallest.rs -->

每一步返回的 want 要按顺序做。每个事件都有 `tag`，是你自己给的编号，不能重复。这里的内容用 `String`；想放图片之类的东西，就给自己的类型实现 `Content` 这个 trait。

## 它要你做什么

| `Want` | 你要做的事 | 送回去的内容 |
|---|---|---|
| `AskModel { request, .. }` | 把 `core.line()` 发给模型 | 每收到一段就送 `ModelSaid` 或 `ModelCalled`，最后送 `ModelDone`；失败送 `ModelFailed` |
| `MayCall { question, tool_call }` | 决定能不能执行，可以先问人 | `CallDecided`，内容是 `Decision::Run` 或 `Decision::Refuse` |
| `CallTool { call, run, .. }` | 执行工具 | `ToolResult` |
| `Cancel(work)` | 中止那项工作 | 不用回；但如果是工具调用，还是要送 `ToolResult` |
| `CommitRows(up_to)` | 把 session 写入硬盘 | `RowsCommitted` 或 `RowsNotCommitted` |
| `Tell(notice)` | 不用处理，只是告诉你当前的情况，例如 `TurnOver` | |

其他的 want 要在 `Options` 里打开才会出现。完整的列表，以及不回会怎样，请看 [host 要做的事](host.md)。

## 可以直接复制的 host

上面的示例会停下来等模型和工具。这个文件把它们放到线程里运行，所以人随时都能插话或停止。它只依赖这个 crate：直接复制，或者自己写一个都行。

<!-- code: karyo/rust/src/host.rs -->

基于它的 Agent 只需写自己特有的部分：模型、某次调用能不能执行，以及工具。

<!-- code: karyo/rust/src/bin/hero.rs -->

`my_model` 和 `my_tool` 由你写。`open` 会把 session 存成文件，写法在下面。本页代码里写 `karyo_pieces` 的地方，在用 `mod host;` 和 `mod kept;` 引入这两个文件的程序里要写成 `crate`。

## 中途插话、停止、回到前面

前两段代码里的 `happened` 就是 `host.sender()`，任何线程都能用它报告发生的事。

工具还在跑，有人发了消息。工具调用移到后台继续跑，模型马上被调用：

<!-- code: karyo/rust/src/bin/cases.rs#say -->

停止。运行中的工具调用会收到 `Cancel`，等它们结束，对话就能继续：

<!-- code: karyo/rust/src/bin/cases.rs#stop -->

从前两条消息处分出一个新分支，后面接不同的话。原来的分支还在：

<!-- code: karyo/rust/src/bin/cases.rs#back -->

回复 `MayCall` 时，可以让会修改东西的调用按顺序执行：

<!-- code: karyo/rust/src/bin/cases.rs#order -->

## 把 session 存成文件

这个 crate 只提供存在内存里的 session。要存进文件或数据库，就实现 `Storage` 的三个方法。下面是完整的写法，每一行用 `serde_json` 处理：

<!-- code: karyo/rust/src/kept.rs -->

`open("garden")` 打开的 session 下次还能接着用，`in_memory()` 的会随程序结束而消失。host 启动时先调用 `core.start()`，它会接着做上次程序结束时还没做完的事。工具调用不会自己重跑，模型会知道哪些被中断。收到 `CommitRows(up_to)` 就调用 `session.commit(up_to)`；工具调用写入硬盘之前，工具不会开始执行。

## 接上真实模型

一个会查库存的店员，支持任何兼容 OpenAI API 的服务。用到上面的 host、`serde_json`，以及打开 `json` feature 的 `ureq`。

<!-- code: karyo/rust/src/bin/clerk.rs -->

## 延伸阅读

- [Karyo 决定了什么、怎么改](choices.md)
- [host 要做的事](host.md)：顺序、绝对不能做的事，以及 session 需要什么
