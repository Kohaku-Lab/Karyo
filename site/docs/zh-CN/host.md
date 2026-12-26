---
title: host 要做的事
summary: host 必须做哪些事、按什么顺序，以及哪些事绝对不能做。
of: f2619064b1
---

host 是包在 `Core` 外面的程序：把 want 送到模型、工具和硬盘，再把结果带回来。`Kernel` 就是现成的 host：Python 的用 asyncio，另外有 JavaScript 的，Rust 的可以用线程或任何异步运行时。这一页写给想自己再写一个 host 的人；只用 `Kernel` 的话不必读。下面的事情里，不需要时钟、也不需要同时做好几件事的部分，Rust 的 `karyo::creature::host` 已经做好了；收发字节的接口则是打开 `loop` 选项，见[字节格式](format.md#the-loop)的 The loop 一节。

这里的名称是 Rust 和 Python 用的。

```
wants = core.start()                 # 打开后调用一次
while 程序还在运行:
    依次完成每个 want                  # 一个都不能漏
    wants = core.step(inputs)        # 有结果回来，或有人说话，就立刻调用
```

从名称就看得出方向。动词开头的是要做的事：`AskModel`、`StopTurn`。名词开头的是已经发生的事：`ModelDone`、`RowsCommitted`、`TurnOver`。

每个 want、输入和通知都只有一个名称，写法按各语言的命名习惯：

| | Python（`karyo.creature.core`） | TypeScript，以及 C 的 map | Rust |
|---|---|---|---|
| 打开 | `Core(choose=True)`、`Core.open(session, "agent")` | `(await load()).open({ choose: true })` | `Core::new(point, record, texts, options)` |
| 推进一步 | `core.step(one, other)` | `core.step(one, other)` | `core.step(one)`、`core.step_all([one, other])` |
| want | `case MayCall(question, tool_call):` | `{ type: "may_call", question, tool_call }` | `Want::MayCall { question, tool_call }` |
| 输入 | `ToolResult(call, content, "ignored_stop")` | `{ type: "tool_result", call, content, how: "ignored_stop" }` | `Input::ToolResult { call, content, how: CallEnd::IgnoredStop }` |
| 通知 | `TurnOver(how)` | `{ type: "turn_over", how }` | `Want::Tell(Notice::TurnOver(how))` |
| 决定 | `CallDecided(question, Refuse(why))` | `{ type: "call_decided", question, decision: { refuse: why } }` | `Input::CallDecided { question, decision: Decision::Refuse(why) }` |

每一种的字段和默认值列在[字节格式](format.md)，是 TypeScript 和 C 用的写法。在 Rust 里，没有默认值的字段要自己写出来。

## 每个 want 要做什么

| want | 要做的事 | 怎么回答 | 不回答的后果 |
|---|---|---|---|
| `AskModel(request, line)` | 把这条对话发给模型 | 收到一段就回一段 `ModelSaid` 或 `ModelCalled`，最后回一次 `ModelDone` 或 `ModelFailed`。在第一段之前也可以改回 `ModelNotAsked` | 这一轮不会结束，除非被停止 |
| `MayCall(question, call)` | 决定能不能跑，可以立刻决定，也可以先问人 | 回一次 `CallDecided`，内容是 `Run` 或 `Refuse` | 模型写在这个调用后面的内容全部等待 |
| `CallTool(call, id, run)` | 开始执行工具 | 回一次 `ToolResult` | 这一轮会一直等；停止之后也不会开始新的一轮 |
| `Cancel(request=)`、`Cancel(question=)`、`Cancel(wait=)` | 结束它 | 不用回答 | |
| `Cancel(call=)` | 要求工具停止 | 还是要回 `ToolResult`：`stopped`，如果它先跑完了就是 `ok` | 不会开始新的一轮 |
| `CommitRows(up_to)` | 把到这一行为止的记录写进硬盘，同时其他工作照常进行 | `RowsCommitted(up_to)` 或 `RowsNotCommitted(up_to)` | 等待这些记录的调用不会开始 |
| `ComposeMessages(ticket, ...)`，只在 `compose` 时 | 把这些事件写成消息 | `MessagesComposed`：有事件就至少一条消息；事件没什么可说的话，用 `drop_events` 略过（这时只有对话还欠一条回复，或加上 `ask_anyway`，才会调用模型）。`now_in_background` 里每个调用各一段文字。期间新到的事件也能写进去，在 `also` 里列出来 | 这一轮停在原地 |
| `ChooseEvents(ticket, at, events)`，只在 `choose` 时 | 决定这一轮要读哪些。时机有四种：调用还在跑时有人说话（`running`，挑了消息，调用就移到后台）、一条回复的调用都结束（`calls`）、这一轮正要结束（`end`）、当前没有在跑（`idle`） | 回一次 `EventsChosen(ticket, numbers)`，一个都不选也要回；选了就继续，没选就结束 | 这一轮停在原地，也不会开始新的一轮；`running` 时则等调用结束后继续 |
| `WrapUpTurn(ticket, ...)`，只在 `wrap_up` 时 | 一轮结束前该做的事 | `TurnWrappedUp(ticket)` | 不会开始新的一轮 |
| `WaitForModel(request)`，只在 `wait` 时 | 等到模型服务恢复 | `WaitOver(request, why)` | 这一轮停在原地，直到有人说话（`retry_on_message=False` 时除外）或被停止 |

下面这些只是告知进度，不必回答：`TurnBegan`、`TurnOver(how)`、`CallWaits(call, behind)`、`CallInBackground(call)`、`EventSettled(tag, how)`、`LineSwitched(line)`，以及 `AnswerTakenBack(request)`：模型在这次请求里说过的话已经全部收回，因为你送出了 `forget`。如果有人在等某个事件引发的那一轮，而你不打算跑完它就要退出，也得告诉对方：`Kernel` 会回 `suspended`。这些在 Python 里全部放在 `karyo.creature.core`。其中需要回答的，加上 `TurnOver`，在 `karyo.creature` 有同名的类，由 `Kernel` 交给你，回答的方法就在上面。

每一项的默认行为和改法，见 [Karyo 决定了什么、怎么改](choices.md)。

## 随时可以发出的指令

| 指令 | 作用 |
|---|---|
| `Event(content, sender, tag=)` | 有人说了一句话。`own_turn`、`first`、`wakes=False` 决定它怎么进入一轮 |
| `DropEvent(tag)` | 收回它；加上 `stop_turn` 会停止已经读了它的那一轮 |
| `WakeFor(tags)`、`DontWakeFor(tags)` | 等待中的事件要不要开始新的一轮 |
| `HoldEvents()`、`ReleaseEvents()` | 在解除之前，任何一轮都不读新的事件 |
| `PauseTurns()`、`ResumeTurns()` | 在恢复之前不开始新的一轮；正在跑的会继续 |
| `StopTurn()`、`StopCall(call)` | 停止这一轮，或单个调用。用 `for_event`、`for_waiting`、`not_needed` 说明原因 |
| `StopAll()` | 停止这一轮和所有调用，后台的也一样，而且不会因为它们结束就去调用模型 |
| `MoveToBackground(call)`、`UnblockBehind(call)` | 这一轮不再等这个调用；或排在它后面的调用不再等它 |
| `SwitchLine(line)`、`AskAgain()` | 换到另一条对话；或请模型重新回答最后一条。加上 `keep_turn`，进行中的这一轮会继续，例如为了正要发出的请求缩短对话时 |
| `CommitAgain()`、`SkipCommit()` | 写入失败之后怎么办 |
| `Close(stop=)` | 不再开始新的一轮 |

## 顺序

1. 一次 step 返回的 want 要按列表顺序完成，下一次 step 的排在它们后面。处理 want 途中又调用了 step，新的 want 不能插队。
2. 一次只调用一个 step。core 里没有锁。
3. 收到 `CallTool` 就立刻开始。如果收到之后还在等别的事，停止指令看不到它：已经取消的工具还是会执行。需要先问的事，放在 `MayCall`。
4. 不要等一件做完才开始下一件。一个请求、几个调用和一次写入会同时进行。
5. 回复的每一段按原来的顺序，一收到就送进去。模型写完一个调用，它就会开始执行，不必等整条回复。
6. 同一时刻发生的事放进同一次 step：`step(SwitchLine(line), Event("something else"))` 就是一次编辑。拆成两次，中间可能会因为等待中的事件开始新的一轮。

## 写在文字里的调用

有些模型不支持工具调用，会把调用写在回复的文字里，要由你自己解析出来。送进去时 `id` 留空：`ModelCalled(request, ToolCall("", name, args))`。这时模型的消息里只有文字，这类调用也没有各自对应的回复消息：等这一轮的调用全部结束，它们的结果会和期间别人说的话一起，通过 `ComposeMessages` 交给你，由你合成一条消息，或每个结果写一条。移到后台的调用会列在 `now_in_background`，要在消息里写明这一点，因为 `background_texts` 里属于它的文字不会用到。停止之后才结束的调用，会变成一条用户消息，内容就是它的 `ToolResult`。

## 绝对不能做的事

- **没有写进硬盘，就不能回 `RowsCommitted`**。要回 `RowsNotCommitted(up_to)`。这样记录还没写入的调用都不会开始，模型则继续输出，由你决定下一步：`CommitAgain` 会再发出一个 `CommitRows`；`SkipCommit` 让这些调用在没有记录的情况下开始。两种情况下记录都还在 session 里，下次写入成功时会一起存进硬盘。“在硬盘上”的保证由你的 storage 决定。用 `FileStorage` 时，写入完成的内容断电后也还在。进程被杀掉时，`VaultStorage` 已写入的内容都在；断电或系统崩溃时，最后几次写入可能丢失，但文件不会损坏。
- **同一个调用不能跑两次**。重启之后，只有你在 `ResumePoint` 里设了 `rerun` 的调用，core 才会再发出 `CallTool`，例如问用户的问题，重问一次没有副作用。其他的都会告诉模型已经丢失，消息里有 `how="lost"`。
- **两个 core 不能用同一个名称写入**。`session.writer(name)` 会拒绝第二个。
- **送进去的内容不能再修改**。要改就用 `line[3].changed(content=...)` 分出新的一条，它仍然算同一条消息。core 保留的就是那个对象本身。在 Python 里也可以是你自己的类的对象：用 `__content__()` 方法返回文字、数字、list 或 dict，session 存的就是那个内容。

## 太晚、重复或不存在的报告

- 已经结束的编号会被忽略：被取消的请求又送来一段文字、第二个 `ToolResult`、第二个 `CallDecided`。
- 从没有过的编号、同一条回复里两个调用用了同一个 id、接不上的对话、`after` 指到回复里没有的调用，都会得到 `Misuse`。状态不会有任何改变，错误信息会说明最后送进去的是什么。这说明 host 有 bug。
- 一次 step 送了好几件事时，出错的那一件之前都有效。异常会指出是第几件（`at`，从 0 数起），并带着它之前那几件的 want，要照常完成。排在它后面的没有处理，要重新送。

## 时间

core 里没有时钟。下面这些由你计时，上限自定：

| 时机 | 发出 |
|---|---|
| 要求工具停止，但它没有停 | `ToolResult(call, ..., "ignored_stop")`：之后不再等它。它真的结束时，可以再送一次 `ToolResult` |
| 一个调用让后面按顺序的调用等太久 | `UnblockBehind(call)` |
| 一个调用跑很久，想让这一轮继续 | `MoveToBackground(call)` |
| 原本不叫醒任何人的事件，时间到了 | `WakeFor(tags)` |
| 模型服务中断过 | `WaitOver(request, "time")`，或 `"gave_up"` |
| 硬盘写入失败 | 过一会儿发 `CommitAgain()` |

## 重启之后

1. 打开 session。`session.resume_point(name)` 会告诉你从哪里接下去。
2. 还需要结果的调用设 `rerun`；之后还要提到的未读事件设 `tag`。
3. 用这个 resume point 和同名的 writer 建立 core，再调用 `start()`。没跑完的一轮会接着跑，被停止的不会。不调用 `start()` 就不会自动开始，模型会在下一轮得知哪些调用丢失了。
