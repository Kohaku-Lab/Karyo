---
title: Rust
summary: 从第一行到把 session 存成文件，一个 Agent 的完整写法，用线程或你习惯的异步运行时都行。
of: 53986f2f63
---

`Kernel` 就是一个完整的 Agent，只差该由你写的部分。发生的事用 `put` 送进去，再用 `for` 循环读它，它会告诉你要做什么：调用模型、决定某次工具调用能不能执行、执行工具。你做完之后，把结果回给同一个 want。它和 [Python](README.md) 的 `Kernel` 一样，而且不绑定任何异步运行时。

<!-- if pypi -->
```bash
cargo add karyo
```

需要 Rust 1.89 及以上，没有其他依赖。所有名称都在 [docs.rs](https://docs.rs/karyo)。

<!-- end -->
## 一个完整的 Agent

<!-- code: smallest.rs -->

这里模型的回复是事先写好的。`start_thread` 在另一个线程上执行函数，循环不用等它。工具用 `Err` 返回的内容，会变成模型看得到的错误。

这里的内容用 `String`；想放图片之类的东西，就给自己的类型实现 `Content` 这个 trait。

## 它要你做什么

| `Want` | 你要做的事 | 怎么回答 |
|---|---|---|
| `AskModel` | 把 `want.messages()` 发给模型 | `want.start_thread(model)`，在里面每收到一段文字或一个 `ToolCall`，就调用 `want.answer(piece)` |
| `MayCall` | 决定能不能执行，可以先问人 | `want.run()` 或 `want.refuse(why)` |
| `CallTool` | 用 `want.args` 执行名称是 `want.name` 的工具 | `want.start_thread(tool)`，或 `done(result)`、`fail(why)` |
| `TurnOver` | 什么都不用做。`how` 是结束的方式，`why` 是失败的原因 | |

其他的 want 要在 `Options` 里打开才会出现：[Karyo 决定了什么、怎么改](choices.md)。

用异步运行时的话，`kernel.next().await` 会给你下一个 want；`want.start(work)` 接受一个返回 future 的函数，由循环自己 poll，不再需要时就丢掉。在线程上跑的工作，要时不时用 `want.is_cancelled()` 看看还需不需要继续。

## 加上规则和 session

<!-- code: karyo/rust/src/bin/hero.rs -->

`my_model` 和 `my_tool` 由你写，写法和第一个示例一样。session 存在 `garden` 这个文件里。

## 中途插话、停止、回到前面

`kernel.clone()` 得到的是同一个 Agent，所以循环在跑的时候，别的线程也能跟它说话。

工具还在跑，有人发了消息。工具调用移到后台继续跑，模型马上被调用：

<!-- code: karyo/rust/src/bin/cases.rs#say -->

停止。这一轮的工具调用会被要求停止，有五秒收尾。停止后每次调用都有结果，所以对话能继续：

<!-- code: karyo/rust/src/bin/cases.rs#stop -->

从前两条消息处分出一个新分支，后面接不同的话。原来的分支还在：

<!-- code: karyo/rust/src/bin/cases.rs#back -->

回答 `MayCall` 时，可以让会修改东西的调用按顺序执行：

<!-- code: karyo/rust/src/bin/cases.rs#order -->

`put` 返回一个 `Turn`，告诉你这一轮怎么结束：可以 await，也可以在没有跑循环的线程上调用 `wait()`。

## 重启后接着做

<!-- code: karyo/rust/src/bin/cases.rs#power -->

有 session 时，每一步都会在工具开始前写进文件。重新打开后，Agent 会接着做程序结束时还没做完的事。任何调用都不会自己重跑，模型会知道哪些被中断；哪些可以安全地重跑，用 `Kernel::builder().rerun(...)` 指定。Python 和 Node 也能读同一个文件。

想存进数据表或别的服务，就实现 `Storage` 的三个方法。下面是完整的写法：

<!-- code: karyo/rust/src/bin/part_storage.rs -->

## 接上真实模型

一个会查库存的店员，支持任何兼容 OpenAI API 的服务。需要 `serde_json`，以及打开 `json` feature 的 `ureq`。

<!-- code: karyo/rust/src/bin/clerk.rs -->

## 延伸阅读

- [Karyo 决定了什么、怎么改](choices.md)，附 Rust 的写法
- [host 要做的事](host.md)：想直接用底层的 `Core` 自己写循环时看这页。`Core` 不开线程，也不读时钟，最小的示例是 [`steps.rs`](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs)
