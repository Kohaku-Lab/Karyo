---
title: Karyo 決定了什麼、怎麼改
summary: 你沒有另外指定時 Karyo 會怎麼做，以及每一項的改法。
of: da7b1cd544
---

Karyo 不預設 agent 該長什麼樣子。它管好一輪的順序，每個決定都有預設值，所以最小的 agent 可以很短。預設值全都能改：用選項、在適當的時候送出一個指令，或對 want 給出不同的回答。選項指的是 `Kernel(...)` 和 `Core(...)` 的參數。大寫開頭、又不是 want 的名稱是送進去的指令，來自 `karyo.creature.core`：`kernel.step(PauseTurns())`。

有三支程式示範能改到什麼程度，各自模仿一個知名的 agent，開頭註明跟什麼比對過、哪裡不同：[模仿 pi](examples/in_the_way_of_pi.md)、[模仿 Claude Code](examples/in_the_way_of_claude_code.md)、[模仿 agy](examples/in_the_way_of_agy.md)。

## 換成你用的語言

下面的表格用 Python 的寫法。另外兩種語言的對應如下：

| | Python | TypeScript | Rust |
|---|---|---|---|
| 選項 | `Kernel(choose=True)` | `Kernel.open({ choose: true })` | `Kernel::builder().options(Options { choose: true, ..Options::default() })` |
| 模型看到的文字 | `Kernel(lost_text="gone")` | `Kernel.open({ lost_text: "gone" })` | `Builder::new(Texts { lost_text: "gone".into(), ..Texts::default() })` |
| 存在哪裡 | `Kernel(session, "agent")` | `Kernel.open({ storage, name: "agent" })` | `Kernel::builder().session(&session, "agent")` |
| 重新呼叫模型 | `Kernel(retry=Retry(first=2))` | `Kernel.open({ retry: { first: 2000 } })` | `.retry(Retry { first: Duration::from_secs(2), ..Retry::default() })` |
| 重啟後重跑 call | `Kernel(session, rerun=lambda run: run.name == "ask")` | `rerun: (run) => run.name === "ask"` | `.rerun(\|one\| one.run.name == "ask")` |
| 不自動開始 | `Kernel(session, start=False)` | `start: false` | `.starts(false)` |
| 硬碟寫不進去也繼續 | `Kernel(session, skip_commits=True)`、`commit_again()`、`skip_commit()` | `skip_commits: true`、`commitAgain()`、`skipCommit()` | `.skip_commits(true)`、`commit_again()`、`skip_commit()` |
| 接收其他通知 | `Kernel(on_notice=show)` | `on_notice: show` | `.on_news(show)` |
| 傳訊息 | `kernel.put("Hi.", sender="ann", own_turn=True)` | `kernel.put("Hi.", { sender: "ann", own_turn: true })` | `kernel.put(Event::new("Hi.").from("ann").when(When::OwnTurn))` |
| 收回訊息 | `kernel.drop(turn, stop=True)` | `kernel.drop(turn, { stop: true })` | `kernel.drop_event(turn.tag(), true)` |
| 停止 | `kernel.stop()`、`stop(one)`、`stop_all()` | `kernel.stop()`、`stop(one)`、`stopAll()` | `kernel.stop()`、`stop_call(one)`、`stop_all()` |
| 移到背景 | `kernel.to_background(one)` | `kernel.toBackground(one)` | `kernel.to_background(one)` |
| 送進一個指令 | `kernel.step(PauseTurns())` | `kernel.step({ type: "pause_turns" })` | `kernel.step([Input::PauseTurns])` |
| 交給它執行 | `want.start(work, patience=1)` | `want.start(work, { patience: 1000 })` | `want.start(work)`（future）、`want.start_thread(work)`（函式） |
| `MayCall`：怎麼跑 | `want.run(ordered=True, after=["a"])`、`background=True`、`notify=False` | `want.run({ ordered: true, after: ["a"] })`、`background: true`、`notify: false` | `want.ordered(true).after(["a"]).run()`、`.background(true)`、`.notify(false)` |
| `MayCall`：換成別的 tool | `want.run("search", {"limit": 5})` | `want.run({ name: "search", args: { limit: 5 } })` | `want.with_name("search").with_args("5").run()` |
| `AskModel`：不呼叫 | `want.skip()`、`refuse()`、`refuse(suspend=True)` | `want.skip()`、`refuse()`、`refuse({ suspend: true })` | `want.skip()`、`refuse()`、`suspend()` |
| `AskModel`：再呼叫一次 | `want.end(ask_again=True)` | `want.end({ ask_again: true })` | `want.done(None, true)` |
| `AskModel`：失敗了 | `want.fail(why, temporary=True)` | `want.fail(why, { temporary: true })` | `want.fail(Failed::for_now(why), None)` |
| `ChooseEvents` | `want.take(*events)` | `want.take(...events)` | `want.take(numbers)`、`take_all()` |
| `ComposeMessages` | `want.write("one text")` | `want.write(["one text"])` | `want.write(["one text".into()])` |
| `WrapUpTurn`、`WaitForModel` | `want.done()`、`want.over("time")` | `want.done()`、`want.over("time")` | `want.done()`、`want.over(WaitEnd::Time)` |

在 TypeScript 裡用 `want.type` 分辨 want，`MayCall` 是 `"may_call"`；時間的單位是毫秒。在 Rust 裡是 `Want::MayCall(want)`。

## 訊息什麼時候被讀到

| 決定 | 預設 | 改法 |
|---|---|---|
| 等待中的 event 何時加入正在跑的一輪 | 一則回覆的 call 都結束時，以及這一輪正要結束時；一次全部加入 | `choose=True`：每到這些時刻，`ChooseEvents` 會問你，用 `take` 照你要的順序挑出要讀的。沒挑的繼續等，在你挑它之前不會有任何作用。這樣就能一次讀一則，或讓某些訊息等到最後。用 `first` 放進來的，還有讓某次停止讓路給它的那些，不會拿來問你 |
| 什麼會開始新的一輪 | 所有等待中的 event；指定自成一輪的則單獨一輪 | `choose=True`，此時 `at="idle"`；或對單一 event 用 `own_turn`、`wakes=False`、`WakeFor`、`DontWakeFor` |
| 新的一輪立刻開始 | 是 | `PauseTurns`、`HoldEvents` |
| 有人傳訊息時，正在跑的 call 怎麼辦 | 移到背景繼續跑，訊息立刻被讀到 | `background_on_message=False`：訊息等它們跑完。`choose=True` 時會問你（`at="running"`），你挑了訊息它們才移到背景。單一 call 隨時可用 `kernel.to_background(call)` |
| 模型服務連不上時有人傳訊息 | 不再等待，立刻重新呼叫模型 | `retry_on_message=False` |
| event 怎麼變成訊息 | 一個 event 一則，前面加上傳送者 | `compose=True`：`ComposeMessages` 會請你寫，可以一個 event 一則，也可以全部併成一則 |

## 哪些 call 會跑、何時跑

| 決定 | 預設 | 改法 |
|---|---|---|
| 這個 call 能不能跑 | 每次都用 `MayCall` 問你 | |
| 何時開始 | 你一同意就開始，模型還在輸出也一樣 | 晚一點再同意，例如等整則回覆寫完。模型寫在它後面的內容會跟著等 |
| 哪些一起跑 | 全部 | `ordered=True`：標了這個的 call 之間一個接一個。`after=[ids]`：等同一則回覆裡的這些 call 結束。兩者搭配可以排出任何順序：全部排隊、讀取平行而寫入單獨，或一張相依圖 |
| 這一輪等不等 call | 等 | `background=True`，或之後再用 `kernel.to_background(call)` |
| call 等不等紀錄寫進硬碟 | 有 session 時會等 | `skip_commits=True`：照樣開始，等硬碟恢復時再補寫紀錄 |
| 硬碟寫入失敗時 | `Kernel` 在 1 秒後重試，之後每次間隔加倍，最長 30 秒 | `commit_again()` 立刻重試，`skip_commit()` 略過這一次；不用 `Kernel` 時全部由你處理 |
| 有 call 在等許可時 | 寫在它後面的都不會開始，新的訊息也要等你決定之後才讀得到 | 先同意這個 call，[在 tool 裡面再詢問](rules.md#等人回答的時候) |

## 一輪怎麼繼續、怎麼結束

| 決定 | 預設 | 改法 |
|---|---|---|
| call 都結束後再次呼叫模型 | 是 | `AskModel.skip()` 以 `ok` 結束這一輪，`refuse()` 以 `refused` 結束；加上 `suspend=True` 則之後再繼續 |
| 回覆裡沒有 call 就結束這一輪 | 是 | `ModelDone(ask_again=True)`；或在 `at="end"` 時選一個 event |
| 模型出錯 | 已輸出的內容保留，這一輪以 `failed` 結束 | `retry=True`：`Kernel` 自己重新呼叫，間隔 1 秒、2 秒、4 秒地拉長，持續十分鐘，或照 `Retry` 指定的時間；寫到一半的回覆會收回，並用 `AnswerTakenBack` 通知畫面。`wait=True`：由 `WaitForModel` 請你等待，之後模型從中斷的半則回覆接著寫。兩者都只在等待可能有用時才會發生。Python：`OSError`，httpx、aiohttp 和以它們為底層的 client 斷線，`status_code` 是後面 TypeScript 那幾個數字，以及 `Temporary`。Rust：`io::Error` 和 `Failed::for_now`。TypeScript：`fetch` 斷線、逾時，以及 `status` 是 408、409、425、429 或 500 以上的物件，所以寫 `throw answer` 就行；其他情況用 `Temporary`。要自己決定就用 `fail(why, temporary=)` |
| 結束前要做的事 | 沒有 | `wrap_up=True`：`WrapUpTurn` 會等你做完 |

## 停止時會發生什麼

| 決定 | 預設 | 改法 |
|---|---|---|
| 這一輪的 call | 要求它們停止 | 先呼叫 `kernel.to_background()` |
| 背景中的 call | 繼續跑，`kernel.stop()` 會回傳它們 | `kernel.stop_all()`，或用 `kernel.stop(one)` 停止其中一個 |
| 等待中的 event | 開始下一輪。只有 `drive` 這種 agent 用來叫醒自己的 event 會被丟掉 | `kernel.drop(...)`、`PauseTurns`；或給它們別的 `kind` |
| 只寫了一半的回覆 | 留在對話裡，裡面的 call 也是，每個都有結果 | 用 `SwitchLine` 換到沒有它的那條 |
| 不肯停的 call | 下一輪會等它 | 隨時可送 `ToolResult(call, content, "ignored_stop")`；`Kernel` 在五秒後自動送出，秒數用 `start(patience=)` 改 |
| 停止是為了讓路給別的事 | 搭配 `compose=True` 時，下一則人傳的訊息可以寫明有什麼沒做完 | 沒有 `compose` 就不會提到 |

## 模型看到什麼

| 決定 | 預設 | 改法 |
|---|---|---|
| call 移到背景時 | `background_text` | 改這個選項，或用 `compose=True` 逐個 call 寫 |
| call 還沒開始就被停止，包括你還在決定的時候 | `stopped_text`，`how` 是 `stopped` | 改這個選項 |
| call 跑到一半被停止 | tool 最後說的話：停止後回傳或丟出的內容，就當作它做到哪裡的回報。什麼都沒說時是 `halfway_text`。`how` 都是 `stopped` | 改這個選項 |
| 程式結束時還在跑的 call | `lost_text`，`how` 是 `lost` | 改這個選項；`rerun` 讓它重跑 |
| 背景中的 call 結束時 | 自成一個 event，會開始新的一輪 | `notify=False`；需要時再自己送 `Event` |

## 對話從哪裡接下去

| 決定 | 預設 | 改法 |
|---|---|---|
| 編輯之後 | 新的一輪立刻開始。只有它第一個照順序的 call，會等舊對話裡還在跑的照順序 call | `UnblockBehind(call)` |
| 舊對話裡的 call | 停止，不讀取結果 | 背景中的 call 會繼續跑，前提是新對話裡還留有發出它的那則訊息 |
| 編輯前就在等的 event | 編輯後讀取 | `kernel.drop(...)` |

## 不能改的部分

| 規則 | 原因 |
|---|---|
| 還有 call 沒拿到結果時，不會呼叫模型 | 模型服務不接受這樣的對話 |
| call 的結果緊接在發出它的訊息後面 | 同上 |
| 一次只跑一輪 | 對話是一條線。要兩條線就用兩個 `Kernel`，可以共用一個 session |
| 一個 call 只有一個結果，模型只讀一次 | 讀這段對話的人必須能信賴它 |
| 回覆照寫出來的順序處理 | session 裡的紀錄是這個順序，重啟時也照這個順序讀 |
