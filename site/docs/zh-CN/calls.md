---
title: 一条回复里有好几次工具调用
summary: 并行、按顺序或在后台执行，每次都有一个结果。
of: 12320a8196
---

同一条回复里的工具调用默认并行，你指定要按顺序的才会一个接一个。每次调用都有且只有一个结果，模型读到结果的顺序，就是它发出调用的顺序。

<!-- picture: order -->

<!-- pieces: order -->

`after=[ids]` 让某次调用等同一条回复里排在前面的几次调用结束后再开始。可以决定的事情都列在 [Karyo 决定了什么、怎么改](choices.md)。

## 执行工具

```python
case CallTool():
    want.start({"water": water, "look": look})
```

把你所有的工具都交给它，模型指定哪一个，就用它写的参数执行哪一个。在 TypeScript 里是 `want.start(tools)`；在 Rust 里则是一个用 `want.name` 做 match 的函数。模型天天都会写错名称或参数。因为查找工具和调用工具都在这份工作里进行，写错只算一次失败的调用：模型会看到哪里错了，可以再试一次。如果自己查找，例如 `want.start(tools[name](**args))`，同样的错误就会让读取 want 的循环中断，等待这一轮的人也会永远等下去。

工具失败时你也会知道：`on_notice` 会收到 `WorkFailed`，里面有异常。Python 会连同 traceback 写进日志；TypeScript 和 Rust 在没有人接收时会输出到控制台。
