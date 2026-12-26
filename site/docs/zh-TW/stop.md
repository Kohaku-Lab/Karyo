---
title: 停止
summary: 執行中的 tool call 會怎麼樣。
of: 708ea8f359
---

<!-- pieces: stop -->

用 `Kernel` 時，被要求停止的 tool 有五秒收尾。時間到了，對話就不再等它。每個 tool call 都會有結果；少了結果，模型服務會拒絕下一次請求。

核心本身不看時鐘。用 Rust、TypeScript 和 C 時，停止會對每個 tool call 發出 `Cancel`，由你的程式回報它怎麼結束：[host 要做的事](host.md)。
