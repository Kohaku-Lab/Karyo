---
title: host 要做的事
summary: host 必須做哪些事、照什麼順序，以及哪些事絕對不能做。
of: f2619064b1
---

host 是包在 `Core` 外面的程式：把 want 送到模型、tool 和硬碟，再把結果帶回來。`Kernel` 就是現成的 host：Python 的用 asyncio，另外有 JavaScript 的，Rust 的可以用 thread 或任何 async runtime。這一頁寫給要自己寫另一個 host 的人；只用 `Kernel` 的話不必讀。下面的事情裡，不需要時鐘、也不需要同時做好幾件事的部分，Rust 的 `karyo::creature::host` 已經做好了；收發 bytes 的介面則是打開 `loop` 選項，見[位元組格式](format.md#the-loop)的 The loop 一節。

這裡的名稱是 Rust 和 Python 用的。

```
wants = core.start()                 # 開啟後呼叫一次
while 程式還在執行:
    依序完成每個 want                  # 一個都不能漏
    wants = core.step(inputs)        # 有結果回來，或有人說話，就立刻呼叫
```

從名稱就看得出方向。動詞開頭的是要做的事：`AskModel`、`StopTurn`。名詞開頭的是已經發生的事：`ModelDone`、`RowsCommitted`、`TurnOver`。

每個 want、輸入和通知都只有一個名稱，照各語言的習慣寫：

| | Python（`karyo.creature.core`） | TypeScript，以及 C 的 map | Rust |
|---|---|---|---|
| 開啟 | `Core(choose=True)`、`Core.open(session, "agent")` | `(await load()).open({ choose: true })` | `Core::new(point, record, texts, options)` |
| 推進一步 | `core.step(one, other)` | `core.step(one, other)` | `core.step(one)`、`core.step_all([one, other])` |
| want | `case MayCall(question, tool_call):` | `{ type: "may_call", question, tool_call }` | `Want::MayCall { question, tool_call }` |
| 輸入 | `ToolResult(call, content, "ignored_stop")` | `{ type: "tool_result", call, content, how: "ignored_stop" }` | `Input::ToolResult { call, content, how: CallEnd::IgnoredStop }` |
| 通知 | `TurnOver(how)` | `{ type: "turn_over", how }` | `Want::Tell(Notice::TurnOver(how))` |
| 決定 | `CallDecided(question, Refuse(why))` | `{ type: "call_decided", question, decision: { refuse: why } }` | `Input::CallDecided { question, decision: Decision::Refuse(why) }` |

每一種的欄位和預設值列在[位元組格式](format.md)，是 TypeScript 和 C 用的寫法。在 Rust 裡，沒有預設值的欄位要自己寫出來。

## 每個 want 要做什麼

| want | 要做的事 | 怎麼回答 | 不回答的後果 |
|---|---|---|---|
| `AskModel(request, line)` | 把這條對話送給模型 | 收到一段就回一段 `ModelSaid` 或 `ModelCalled`，最後回一次 `ModelDone` 或 `ModelFailed`。在第一段之前也可以改回 `ModelNotAsked` | 這一輪不會結束，除非被停止 |
| `MayCall(question, call)` | 決定能不能跑，可以立刻決定，也可以先問人 | 回一次 `CallDecided`，內容是 `Run` 或 `Refuse` | 模型寫在這個 call 後面的內容全部等待 |
| `CallTool(call, id, run)` | 開始執行 tool | 回一次 `ToolResult` | 這一輪會一直等；停止之後也不會開始新的一輪 |
| `Cancel(request=)`、`Cancel(question=)`、`Cancel(wait=)` | 結束它 | 不用回答 | |
| `Cancel(call=)` | 要求 tool 停止 | 還是要回 `ToolResult`：`stopped`，如果它先跑完了就是 `ok` | 不會開始新的一輪 |
| `CommitRows(up_to)` | 把到這一筆為止的紀錄寫進硬碟，同時其他工作照常進行 | `RowsCommitted(up_to)` 或 `RowsNotCommitted(up_to)` | 等待這些紀錄的 call 不會開始 |
| `ComposeMessages(ticket, ...)`，只在 `compose` 時 | 替這些 event 寫成訊息 | `MessagesComposed`：有 event 就至少一則訊息；event 沒什麼好說的話，用 `drop_events` 略過（這時只有對話還欠一則回覆，或加上 `ask_anyway`，才會呼叫模型）。`now_in_background` 裡每個 call 各一段文字。期間新到的 event 也能寫進去，在 `also` 列出來 | 這一輪停在原地 |
| `ChooseEvents(ticket, at, events)`，只在 `choose` 時 | 決定這一輪要讀哪些。時機有四種：call 還在跑時有人說話（`running`，挑了訊息，call 就移到背景）、一則回覆的 call 都結束（`calls`）、這一輪正要結束（`end`）、目前沒有任何一輪在跑（`idle`） | 回一次 `EventsChosen(ticket, numbers)`，一個都不選也要回；選了就繼續，沒選就結束 | 這一輪停在原地，也不會開始新的一輪；`running` 時則等 call 結束後繼續 |
| `WrapUpTurn(ticket, ...)`，只在 `wrap_up` 時 | 一輪結束前該做的事 | `TurnWrappedUp(ticket)` | 不會開始新的一輪 |
| `WaitForModel(request)`，只在 `wait` 時 | 等到模型服務恢復 | `WaitOver(request, why)` | 這一輪停在原地，直到有人說話（`retry_on_message=False` 時除外）或被停止 |

下面這些只是告知進度，不必回答：`TurnBegan`、`TurnOver(how)`、`CallWaits(call, behind)`、`CallInBackground(call)`、`EventSettled(tag, how)`、`LineSwitched(line)`，以及 `AnswerTakenBack(request)`：模型在這次請求裡說過的話已經全部收回，因為你送出了 `forget`。有人在等某個 event 那一輪的結果，而你在它跑完前就要結束時，也要告訴他：`Kernel` 會說 `suspended`。這些在 Python 裡全部放在 `karyo.creature.core`。其中需要回答的，加上 `TurnOver`，在 `karyo.creature` 有同名的類別，由 `Kernel` 交給你，回答的方法就在上面。

每一項的預設和改法，見 [Karyo 決定了什麼、怎麼改](choices.md)。

## 隨時可以送出的指令

| 指令 | 作用 |
|---|---|
| `Event(content, sender, tag=)` | 有人說了一句話。`own_turn`、`first`、`wakes=False` 決定它怎麼進入一輪 |
| `DropEvent(tag)` | 收回它；加上 `stop_turn` 會停止已經讀了它的那一輪 |
| `WakeFor(tags)`、`DontWakeFor(tags)` | 等待中的 event 要不要開始新的一輪 |
| `HoldEvents()`、`ReleaseEvents()` | 在解除之前，任何一輪都不讀新的 event |
| `PauseTurns()`、`ResumeTurns()` | 在恢復之前不開始新的一輪；正在跑的會繼續 |
| `StopTurn()`、`StopCall(call)` | 停止這一輪，或單一 call。用 `for_event`、`for_waiting`、`not_needed` 說明原因 |
| `StopAll()` | 停止這一輪和所有 call，背景中的也一樣，而且不會因為它們結束就去呼叫模型 |
| `MoveToBackground(call)`、`UnblockBehind(call)` | 這一輪不再等這個 call；或排在它後面的 call 不再等它 |
| `SwitchLine(line)`、`AskAgain()` | 換到另一條對話；或請模型重新回答最後一則。加上 `keep_turn`，進行中的這一輪會繼續，例如在送出這次請求之前先縮短對話 |
| `CommitAgain()`、`SkipCommit()` | 寫入失敗之後怎麼辦 |
| `Close(stop=)` | 不再開始新的一輪 |

## 順序

1. 一次 step 傳回的 want 要照列表順序完成，下一次 step 的排在它們後面。處理 want 途中又呼叫了 step，新的 want 不能插隊。
2. 一次只呼叫一個 step。core 裡沒有 lock。
3. 收到 `CallTool` 就立刻開始。如果收到之後還在等別的事，停止指令看不到它：已經取消的 tool 還是會執行。需要先問的事，放在 `MayCall`。
4. 不要等一件做完才開始下一件。一個請求、幾個 call 和一次寫入會同時進行。
5. 回覆的每一段照原本的順序，一收到就送進去。模型寫完一個 call，它就會開始執行，不必等整則回覆。
6. 同一時刻發生的事放進同一次 step：`step(SwitchLine(line), Event("something else"))` 就是一次編輯。拆成兩次，中間可能會因為等待中的 event 開始新的一輪。

## 寫在文字裡的 call

有些模型不支援 tool call，會把 call 寫在回覆的文字裡，由你自己找出來。把它送進核心時，`id` 留空：`ModelCalled(request, ToolCall("", name, args))`。模型的訊息就只會有文字，這種 call 也不會各自有一則回應它的訊息：等這一輪所有的 call 都結束，結果會跟期間收到的其他內容一起隨 `ComposeMessages` 交給你，由你全部寫成一則訊息，或每個結果各寫一則。移到背景的 call 會列在 `now_in_background`，要在訊息裡說明，因為 `background_texts` 裡屬於它的文字不會用到。停止之後才結束的 call，會變成一則使用者訊息，內容就是它的 `ToolResult`。

## 絕對不能做的事

- **沒有寫進硬碟，就不能回 `RowsCommitted`**。要回 `RowsNotCommitted(up_to)`。這樣紀錄還沒寫入的 call 都不會開始，模型則繼續輸出，由你決定下一步：`CommitAgain` 會再發出一個 `CommitRows`；`SkipCommit` 讓這些 call 在沒有紀錄的情況下開始。兩種情況下紀錄都還在 session 裡，下次寫入成功時會一起存進硬碟。「在硬碟上」的保證由你的 storage 決定。用 `FileStorage` 時，寫入完成的內容斷電後也還在。程式被砍掉時，`VaultStorage` 已寫入的內容都在；斷電或系統當機時，最後幾次寫入可能遺失，但檔案不會損毀。
- **同一個 call 不能跑兩次**。重啟之後，只有你在 `ResumePoint` 裡設了 `rerun` 的 call，core 才會再發出 `CallTool`，例如問使用者的問題，重問一次沒有副作用。其他的都會告訴模型已經遺失，訊息裡有 `how="lost"`。
- **兩個 core 不能用同一個名稱寫入**。`session.writer(name)` 會拒絕第二個。
- **送進去的內容不能再修改**。要改就用 `line[3].changed(content=...)` 分出新的一條，它仍然算同一則訊息。core 保留的就是那個物件本身。在 Python 裡也可以送你自己類別的物件：讓它的 `__content__()` 方法回傳文字、數字、list 或 dict，session 存的就是這個回傳值。

## 太晚、重複或不存在的回報

- 已經結束的編號會被忽略：被取消的請求又送來一段文字、第二個 `ToolResult`、第二個 `CallDecided`。
- 從沒有過的編號、同一則回覆裡兩個 call 用了同一個 id、接不上的對話、`after` 指到回覆裡沒有的 call，都會得到 `Misuse`。狀態不會有任何改變，錯誤訊息會說明最後送進去的是什麼。這代表 host 有 bug。
- 一次 step 送了好幾件事時，出錯的那一件之前都有效。exception 會指出是第幾件（`at`，從 0 起算），也帶著之前那幾件的 want，要照常完成。排在它後面的完全沒處理，要重新送一次。

## 時間

core 裡沒有時鐘。下面這些由你計時，上限自訂：

| 時機 | 送出 |
|---|---|
| 要求 tool 停止，但它沒有停 | `ToolResult(call, ..., "ignored_stop")`：之後不再等它。它真的結束時，可以再送一次 `ToolResult` |
| 一個 call 讓後面照順序的 call 等太久 | `UnblockBehind(call)` |
| 一個 call 跑很久，想讓這一輪繼續 | `MoveToBackground(call)` |
| 原本不叫醒任何人的 event，時間到了 | `WakeFor(tags)` |
| 模型服務中斷過 | `WaitOver(request, "time")`，或 `"gave_up"` |
| 硬碟寫入失敗 | 過一會兒送 `CommitAgain()` |

## 重啟之後

1. 開啟 session。`session.resume_point(name)` 會告訴你從哪裡接下去。
2. 還需要結果的 call 設 `rerun`；之後還要指涉的未讀 event 設 `tag`。
3. 用這個 resume point 和同名的 writer 建立 core，再呼叫 `start()`。沒跑完的一輪會接著跑，被停止的不會。不呼叫 `start()` 就不會自動開始，模型會在下一輪得知哪些 call 遺失了。
