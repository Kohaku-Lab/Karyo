---
title: C 和其他語言
summary: 函式庫、它的函式，以及傳遞的資料。
of: a1beb1ebaf
---

能呼叫 C 的語言都能用。函式庫裡是核心，外圍的迴圈由你寫，session 的紀錄也由你存。打開 `loop` 這個選項，它還會記住哪些 want 還沒回答、不再等停不下來的工作，寫入失敗時也會要你重試：[迴圈](format.md#the-loop)。進出的資料都是 MessagePack，多數語言都有現成的函式庫。

到 [release 的檔案](https://github.com/Kohaku-Lab/Karyo/releases/latest)下載 `karyo-c-版本-系統`，支援 Windows、macOS、Linux 的 x86-64 和 ARM。裡面有動態和靜態函式庫、兩個 header，以及下面的範例。寫 C 的話，`karyo_pack.h` 可以打包和讀取這些 bytes。

## 函式

| 函式 | 作用 |
|---|---|
| `karyo_open(options, length, &one)` | 開一個核心；session 的紀錄也放在 options 裡 |
| `karyo_start(one, how, length)` | 開啟後呼叫一次，接著做還沒做完的事 |
| `karyo_step(one, inputs, length)` | 送進同一時刻發生的所有事 |
| `karyo_look(one)` | 看目前的對話、還沒結束的 tool call 和等待中的事件 |
| `karyo_out(one, &length)` | 上一次呼叫的結果：want，或 `karyo_look` 看到的內容 |
| `karyo_error(one)`、`karyo_error_at(one)` | 上一次呼叫為什麼失敗，是哪一筆輸入 |
| `karyo_free(one)` | 釋放 |

所有函式都會馬上返回。核心可以換 thread 用，但同一時間只能有一個 thread 使用。

## 最小的 agent

<!-- code: smallest.c -->

在 Linux 和 macOS，到解壓縮後的資料夾執行：

```bash
cc -std=c11 -Iinclude smallest.c -Llib -lkaryo_c -o smallest
```

執行時，程式要找得到動態函式庫。在 Windows 連結 `lib/karyo_c.dll.lib`；用 MinGW 則連結 `lib/karyo_c.dll`。

## 延伸閱讀

- [位元組格式](format.md)：所有輸入、want 和 session 的紀錄
- [host 要做的事](host.md)：順序、絕對不能做的事，以及 session 需要什麼
