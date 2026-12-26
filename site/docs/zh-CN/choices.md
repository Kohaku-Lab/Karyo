---
title: Karyo 决定了什么、怎么改
summary: 你没有另外指定时 Karyo 会怎么做，以及每一项的改法。
of: f1a6317a3f
---

Agent 该是什么样子，Karyo 没有意见。它管好一轮的顺序，每个决定都有默认值，所以最小的 Agent 可以很短。默认值全都能改：用选项、在合适的时候发出一个指令，或对 want 给出不同的回答。选项指的是 `Kernel(...)` 和 `Core(...)` 的参数。大写开头、又不是 want 的名称是送进去的指令，来自 `karyo.creature.core`：`kernel.step(PauseTurns())`。

有三段程序演示能改到什么程度，各自模仿一个知名的 Agent，开头写明跟什么比对过、哪里不同：[模仿 pi](examples/in_the_way_of_pi.md)、[模仿 Claude Code](examples/in_the_way_of_claude_code.md)、[模仿 agy](examples/in_the_way_of_agy.md)。

## 消息什么时候被读到

| 决定 | 默认 | 改法 |
|---|---|---|
| 等待中的事件何时加入正在跑的一轮 | 一条回复的调用都结束时，以及这一轮正要结束时；一次全部加入 | `choose=True`：每到这些时刻，`ChooseEvents` 会问你，用 `take` 按你要的顺序挑出要读的。没挑的继续等，在你挑它之前不会有任何作用。这样就能一次读一条，或让某些消息等到最后。用 `first` 放进来的事件，以及某次停止专门给它让路的事件，不会问 |
| 什么会开始新的一轮 | 所有等待中的事件；指定自成一轮的则单独一轮 | `choose=True`，此时 `at="idle"`；或对单个事件用 `own_turn`、`wakes=False`、`WakeFor`、`DontWakeFor` |
| 新的一轮立刻开始 | 是 | `PauseTurns`、`HoldEvents` |
| 有人发消息时，正在跑的调用怎么办 | 移到后台继续跑，消息立刻被读到 | `background_on_message=False`：消息等它们跑完。`choose=True` 时会问你（`at="running"`），你挑了消息它们才移到后台。单个调用随时可用 `kernel.to_background(call)` |
| 模型服务断开期间有人发消息 | 不再等待，立刻重新调用模型 | `retry_on_message=False` |
| 事件怎么变成消息 | 一个事件一条，前面加上发送者 | `compose=True`：`ComposeMessages` 会请你写，可以一个事件一条，也可以全部并成一条 |

## 哪些调用会跑、何时跑

| 决定 | 默认 | 改法 |
|---|---|---|
| 这个调用能不能跑 | 每次都用 `MayCall` 问你 | |
| 何时开始 | 你一允许就开始，模型还在输出也一样 | 晚一点再允许，例如等整条回复写完。模型写在它后面的内容会跟着等 |
| 哪些一起跑 | 全部 | `ordered=True`：标了这个的调用之间一个接一个。`after=[ids]`：等同一条回复里的这些调用结束。两者搭配可以排出任何顺序：全部排队、读取并行而写入单独，或一张依赖图 |
| 这一轮等不等调用 | 等 | `background=True`，或之后再用 `kernel.to_background(call)` |
| 调用等不等记录写进硬盘 | 有 session 时会等 | `skip_commits=True`：照样开始，等硬盘恢复时再补写记录 |
| 硬盘写入失败时 | `Kernel` 在 1 秒后重试，之后每次间隔加倍，最长 30 秒 | `commit_again()` 立刻重试，`skip_commit()` 跳过这一次；不用 `Kernel` 时全部由你处理 |
| 有调用在等许可时 | 写在它后面的都不会开始 | 先允许这个调用，在工具里面再询问 |

## 一轮怎么继续、怎么结束

| 决定 | 默认 | 改法 |
|---|---|---|
| 调用都结束后再次调用模型 | 是 | `AskModel.skip()` 以 `ok` 结束这一轮，`refuse()` 以 `refused` 结束；加上 `suspend=True` 则之后再继续 |
| 回复里没有调用就结束这一轮 | 是 | `ModelDone(ask_again=True)`；或在 `at="end"` 时选一个事件 |
| 模型出错 | 已输出的内容保留，这一轮以 `failed` 结束 | `wait=True`：由 `WaitForModel` 请你等待，之后模型从中断的半条回复接着写 |
| 结束前要做的事 | 没有 | `wrap_up=True`：`WrapUpTurn` 会等你做完 |

## 停止时会发生什么

| 决定 | 默认 | 改法 |
|---|---|---|
| 这一轮的调用 | 要求它们停止 | 先调用 `kernel.to_background()` |
| 后台的调用 | 继续跑 | 逐个调用 `kernel.stop(call)` |
| 等待中的事件 | 开始下一轮。只有 `drive` 这种 Agent 用来叫醒自己的事件会被丢掉 | `kernel.drop(...)`、`PauseTurns`；或给它们别的 `kind` |
| 只写了一半的回复 | 留在对话里 | 用 `SwitchLine` 换到没有它的那条 |
| 不肯停的调用 | 下一轮会等它 | 随时可发 `ToolResult(call, content, "ignored_stop")`；`Kernel` 在五秒后自动发出，秒数用 `start(patience=)` 改 |
| 停止是为了给别的事让路 | 搭配 `compose=True` 时，下一条人发的消息可以写明有什么没做完 | 没有 `compose` 就不会提到 |

## 模型看到什么

| 决定 | 默认 | 改法 |
|---|---|---|
| 调用移到后台时 | `background_text` | 改这个选项，或用 `compose=True` 逐个调用写 |
| 调用还没开始就被停止，或重启后丢失 | `stopped_text`、`lost_text` | 改这两个选项；`rerun` 让丢失的调用重跑 |
| 后台的调用结束时 | 自成一个事件，会开始新的一轮 | `notify=False`；需要时再自己发 `Event` |

## 对话从哪里接下去

| 决定 | 默认 | 改法 |
|---|---|---|
| 编辑之后 | 新的一轮立刻开始。只有它第一个按顺序的调用，会等旧对话里还在跑的按顺序调用 | `UnblockBehind(call)` |
| 旧对话里的调用 | 停止，不读取结果 | 后台的调用会继续跑，前提是新对话里还留有发出它的那条消息 |
| 编辑前就在等的事件 | 编辑后读取 | `kernel.drop(...)` |

## 不能改的部分

| 规则 | 原因 |
|---|---|
| 还有调用没拿到结果时，不会调用模型 | 模型服务不接受这样的对话 |
| 调用的结果紧接在发出它的消息后面 | 同上 |
| 一次只跑一轮 | 对话是一条线。要两条线就用两个 `Kernel`，可以共用一个 session |
| 一个调用只有一个结果，模型只读一次 | 读这份对话的人要能相信它 |
| 回复按写出来的顺序处理 | session 里的记录是这个顺序，重启时也按这个顺序读 |
