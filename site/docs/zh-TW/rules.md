---
title: 規則和外掛
summary: 上限、詢問和修改，都是一般的程式碼。
of: 8e21b5e6ad
---

Karyo 沒有外掛機制。原本要靠外掛做的事，在收到 want 和回覆之間寫一般程式就好：

<!-- pieces: rules -->

## 等人回答的時候

一個 tool call 還沒決定之前，模型的這則回覆就不算結束。程式會繼續跑，但模型寫在這個 call 後面的內容要等，新的訊息也要等：模型在你決定之後才讀得到。如果希望有人在考慮時，其他人還能繼續對話，就讓 call 馬上執行，在 tool 裡面再詢問：

```python
async def delete(it):
    if not await the_user_agrees(f"delete {it}?"):
        return "The user does not want that."
    ...

case MayCall():
    want.run()                                       # 詢問也是工作的一部分
case CallTool():
    want.start({"delete": delete})
```

這樣有人說話時，這個 call 就跟其他執行中的 call 一樣移到背景。重啟之後它算是遺失，除非用 `rerun` 指定可以再呼叫一次。

如果你還沒決定，這一輪就被停止，這個 call 會留在對話裡，結果是 `stopped_text`。

## agent 裡的 agent

sub-agent 就是同一個 session 裡的另一個 `Kernel`，用自己的名字。外掛裡的 agent 也一樣。
