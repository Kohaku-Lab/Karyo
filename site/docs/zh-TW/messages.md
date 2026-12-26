---
title: tool 還在跑，有人傳訊息
summary: agent 還沒做完，有人傳訊息來會怎樣。
of: a729c6c792
---

模型一寫完 tool call，tool 就開始執行，不必等整則回覆寫完。這時有人傳訊息，模型馬上就讀得到，不用等 tool：執行中的 tool call 移到背景繼續跑，模型先回覆，有結果時再告訴你。模型自己正在輸出的話，訊息要等這段回覆結束。

<!-- picture: turn -->

<!-- pieces: say -->

訊息什麼時候讀，由你決定：[Karyo 決定了什麼、怎麼改](choices.md)。
