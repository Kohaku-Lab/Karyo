---
title: Kernel
summary: 从第一行到重启后接着做，一个 Agent 的完整写法。这里的每段代码都不需要 API 密钥就能跑。
of: aeac5e4c97
---

`Kernel` 就是一个完整的 Agent，只差该由你写的部分。发生的事用 `put` 送进去，`async for` 会告诉你它要什么：调用模型、决定某次工具调用能不能执行、执行工具。你做完之后，把结果回给同一个 want。

这一页讲 Python。[Rust](rust.md) 以及 [TypeScript 和 JavaScript](typescript.md) 有同样的 `Kernel`。[C](c.md) 用的是它底层的核心，循环要自己写。

<!-- if pypi -->
```bash
pip install karyo
```

需要 Python 3.10 及以上，没有其他依赖。

<!-- end -->
## 一个完整的 Agent

<!-- code: smallest.py -->

这里模型的回复是事先写好的。接真实模型时，它同样是一个 async generator：收到消息列表，服务返回什么就 yield 什么，文字或 `ToolCall`。[接上真的模型](examples/with_a_real_model.md)有现成的写法，支持任何兼容 OpenAI API 的服务。

## 它要你做什么

| want | 你要做的事 | 怎么回答 |
|---|---|---|
| `AskModel(messages)` | 把消息发给模型 | `want.start(want.answer_all(pieces))`，或逐段 `answer(piece)` 再 `end()` |
| `MayCall(name, args)` | 决定能不能执行，可以先问人 | `want.run()` 或 `want.refuse(why)` |
| `CallTool(name, args)` | 执行工具 | `want.start(tools)`，或 `done(result)`、`fail(why)` |
| `TurnOver(how)` | 什么都不用做。`how` 是 `ok`、`stopped`、`failed`、`refused` 或 `suspended` | |

`want.start(work)` 接受一个协程，和循环并行执行，不再需要时会自动取消。返回值就是答案；抛出的异常会变成模型看得到的错误。

`want.start(tools)` 接受你所有的工具，也就是一个用名称对应函数的 dict。模型指定哪一个，就用它写的参数执行哪一个。名称或参数写错了，也会变成模型看得到的错误。

下面的例子都用同一个循环：

<!-- code: garden.py -->

## 有人发消息进来

`put` 随时都能调用，消息可以来自人、定时器或另一个 Agent。

<!-- code: talk.py -->

第二条消息没有等工具跑完。那次调用移到后台继续跑，结束后才报告结果。`own_turn` 让定时器的消息自成一轮，不跟人说的话并在一起。await `put` 的返回值，就知道这一轮是怎么结束的。

## 哪些调用可以跑、怎么跑

循环里的 `may` 由你写，每次调用都会先经过它。

<!-- code: tools.py -->

同一条回复里的调用默认并行执行。会改东西的用 `ordered` 排成一个接一个；`after=[ids]` 让一个调用等另外几个；`background=True` 让这一轮不等它。模型读到结果的顺序，就是它发出调用的顺序。

想先问用户，就写 `want.start(ask_the_user(want))`。这时只有这个调用，以及模型写在它后面的内容会等。

## 停止

<!-- code: stop.py -->

被要求停止的工具有五秒收尾，也可以用 `want.start(work, patience=...)` 指定秒数。停止后每次调用都有结果，所以对话能继续。

## 回退、开分支、缩短

对话是一条 `Line`，本身不会被改动。要改就从它分出另一条，相同的消息两条共用。

<!-- code: lines.py -->

## 重启后接着做

<!-- code: keep.py -->

有 session 时，每一步都会在工具开始前写进文件。任何调用都不会自己重跑：模型会被告知哪些被中断了；哪些可以安全地重跑，用 `rerun` 指定。Rust 和 Node 也能读同一个文件。

## 子代理

子代理就是同一个 session 里的另一个 `Kernel`，用自己的名字。

<!-- code: helper.py -->

## 决定更多细节

Karyo 自己做的决定，都可以改由你来做。例如加上 `choose=True`，它会问你这一轮要读哪些消息，没挑的继续等：

<!-- code: choose.py -->

所有决定点都列在[Karyo 决定了什么、怎么改](choices.md)。能改到什么程度，可以看这三段程序：[模仿 pi](examples/in_the_way_of_pi.md)、[模仿 Claude Code](examples/in_the_way_of_claude_code.md)、[模仿 agy](examples/in_the_way_of_agy.md)。

## 继续阅读

- [插件](examples/3_plugin.md)：设上限、先问用户、修改工具调用
- [全部自己写](examples/7_all_your_own.md)：模型、工具、定时器、输出、记录都是自己的
- [host 要做的事](host.md)：不想用 asyncio，或要用别的语言时
- [API](reference/README.md)：所有名称和类型
