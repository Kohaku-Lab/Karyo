---
title: 规则和插件
summary: 限额、询问和改写，都用普通代码实现。
of: 4394f7eb31
---

Karyo 没有插件机制。想在中间插手的逻辑，直接写在收到 want 和回复它之间：

<!-- pieces: rules -->

子代理就是同一个 session 里的另一个 `Kernel`，用自己的名字。插件里的 Agent 也一样。
