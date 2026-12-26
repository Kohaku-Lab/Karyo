---
title: 規則和外掛
summary: 上限、詢問和修改，都是一般的程式碼。
of: 4394f7eb31
---

Karyo 沒有外掛機制。原本要靠外掛做的事，在收到 want 和回覆之間寫一般程式就好：

<!-- pieces: rules -->

sub-agent 就是同一個 session 裡的另一個 `Kernel`，用自己的名字。外掛裡的 agent 也一樣。
