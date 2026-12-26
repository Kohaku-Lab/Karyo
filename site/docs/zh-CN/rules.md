---
title: 规则和插件
summary: 限额、询问和改写，都用普通代码实现。
of: 8e21b5e6ad
---

Karyo 没有插件机制。想在中间插手的逻辑，直接写在收到 want 和回复它之间：

<!-- pieces: rules -->

## 等人回答的时候

一次调用还没决定之前，模型的这条回复就不算结束。程序会继续跑，但模型写在这次调用后面的内容要等，新的消息也要等：模型在你决定之后才读得到。如果希望有人在考虑时，其他人还能继续对话，就让调用马上执行，在工具里面再询问：

```python
async def delete(it):
    if not await the_user_agrees(f"delete {it}?"):
        return "The user does not want that."
    ...

case MayCall():
    want.run()                                       # 询问也是工作的一部分
case CallTool():
    want.start({"delete": delete})
```

这样有人说话时，这次调用就和其他运行中的调用一样移到后台。重启之后它算是丢失，除非用 `rerun` 指定可以再调用一次。

如果你还没决定，这一轮就被停止，这次调用会留在对话里，结果是 `stopped_text`。

## Agent 里的 Agent

子代理就是同一个 session 里的另一个 `Kernel`，用自己的名字。插件里的 Agent 也一样。
