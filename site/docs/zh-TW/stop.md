---
title: 停止
summary: 執行中的 tool call 會怎麼樣。
of: 1f1f9dc09b
---

<!-- pieces: stop -->

**停止會結束這一輪，但背景中的 tool call 會繼續跑**。tool call 執行到一半時只要有人說話，它就會移到背景。`stop()` 會回傳這些還在跑的 call，把其中一個再交給 `stop`，就只停止那一個：`kernel.stop(one)`。也可以交給它 `CallTool`，或模型替這個 call 取的 id（訊息裡的 `call_id`）。`stop_all()` 則全部停止。

被要求停止的 tool 有五秒收尾。時間到了，對話就不再等它。每個 tool call 都會有結果；少了結果，模型服務會拒絕下一次請求。tool 在這段時間裡回傳或丟出的內容，模型會把它當成「做到哪裡」的回報，例如「200 個檔案做了 97 個」。

以上是 Python、TypeScript 和 Rust 的 `Kernel`（Rust 裡叫 `stop_call`）。底層的核心不看時鐘：自己推進核心的程式，例如用 C 時，每個 tool call 會收到一個 `Cancel`，再由你回報它怎麼結束：[host 要做的事](host.md)。
