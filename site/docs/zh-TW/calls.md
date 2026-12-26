---
title: 一次回覆裡有好幾個 tool call
summary: 平行、照順序或在背景執行，每個都有一個結果。
of: 0759d32288
---

同一則回覆裡的 tool call 預設平行執行，你指定要照順序的才會一個接一個。每個都剛好有一個結果，模型讀到結果的順序，就是它發出呼叫的順序。

<!-- picture: order -->

<!-- pieces: order -->

`after=[ids]` 可以讓一個 tool call 等同一則回覆裡較早的幾個。能決定的事都列在 [Karyo 決定了什麼、怎麼改](choices.md)。
