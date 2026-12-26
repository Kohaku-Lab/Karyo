---
title: 一次回覆裡有好幾個 tool call
summary: 平行、照順序或在背景執行，每個都有一個結果。
of: 12320a8196
---

同一則回覆裡的 tool call 預設平行執行，你指定要照順序的才會一個接一個。每個都剛好有一個結果，模型讀到結果的順序，就是它發出呼叫的順序。

<!-- picture: order -->

<!-- pieces: order -->

`after=[ids]` 可以讓一個 tool call 等同一則回覆裡較早的幾個。能決定的事都列在 [Karyo 決定了什麼、怎麼改](choices.md)。

## 執行 tool

```python
case CallTool():
    want.start({"water": water, "look": look})
```

把你所有的 tool 都交給它，模型指定哪一個，就用它寫的參數執行哪一個。在 TypeScript 是 `want.start(tools)`；在 Rust 則是一個用 `want.name` 做 match 的函式。模型天天都會寫錯名稱或參數。因為找 tool 和呼叫 tool 都在這份工作裡面進行，寫錯只算一次失敗的 call：模型會看到哪裡錯了，可以再試一次。如果自己找，例如 `want.start(tools[name](**args))`，同樣的錯誤就會讓讀取 want 的迴圈中斷，等待這一輪的人也會永遠等下去。

tool 失敗時你也會知道：`on_notice` 會收到 `WorkFailed`，裡面有 exception。Python 會連同 traceback 寫進 log；TypeScript 和 Rust 在沒有人接收時會印到 console。
