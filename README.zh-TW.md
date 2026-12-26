<h1 align="center"><img src="pictures/mark.svg" width="44" align="center" alt=""> Karyo</h1>

<p align="center"><b>把 agent 迴圈做成函式庫。</b><br>支援 Python、TypeScript／JavaScript、Rust 和 C，以 Rust 實作。</p>

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/board-tall-dark-zh.svg">
  <source media="(max-width: 600px)" srcset="pictures/board-tall-light-zh.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/board-dark-zh.svg">
  <img src="pictures/board-light-zh.svg" width="100%" alt="事件從你、你的計時器或另一個 agent 送進 Karyo。它呼叫模型、詢問你的規則、執行你的 tool，再收回文字、決定和結果。有 session 時，每一步都寫進硬碟。">
</picture>
</p>

Karyo 是一個指揮 agent 迴圈的函式庫。迴圈是這樣轉的：問模型、執行模型要求的 tool、把結果送回去、再問一次。

呼叫模型和執行 tool 的是你的程式，Karyo 不做這兩件事。它一次交給你的程式一個要求，叫做 **want**（*呼叫模型*、*這個 call 能不能執行*、*執行這個 tool*、*這一輪結束*），迴圈裡麻煩的事由它處理：call 的順序、停止、tool 執行中插進來的訊息、對話分支，以及寫在硬碟上、可以接著做的紀錄。

<p align="center">
  <a href="https://pypi.org/project/karyo/"><img src="https://img.shields.io/pypi/v/karyo?color=5a4fcf&amp;labelColor=4a4038" alt="PyPI 上的最新版本"></a>
  <a href="https://www.npmjs.com/package/@kohaku-lab/karyo"><img src="https://img.shields.io/npm/v/%40kohaku-lab%2Fkaryo?color=0f52ba&amp;labelColor=4a4038" alt="npm 上的最新版本"></a>
  <a href="https://crates.io/crates/karyo"><img src="https://img.shields.io/crates/v/karyo?color=966200&amp;labelColor=4a4038" alt="crates.io 上的最新版本"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-1b6b5a?labelColor=4a4038" alt="授權：Apache 2.0"></a>
</p>

<p align="center"><a href="README.md">English</a> · 繁體中文</p>

## 支援的語言

| 語言與安裝方式 | 執行環境 |
|---|---|
| [**Python**](python/examples/1_smallest.py)<br>`pip install karyo` | 3.10 以上：Linux、Windows、macOS、Android |
| [**TypeScript, JavaScript**](wasm)<br>`npm install @kohaku-lab/karyo` | Node、Deno、瀏覽器 (WebAssembly) |
| [**Rust**](rust)<br>`cargo add karyo` | Rust 1.89 以上，零相依 |
| [**C**，以及能呼叫 C 的語言](c/include/karyo.h)：Go、Java、C#、Swift …<br>函式庫從 [release](https://github.com/Kohaku-Lab/Karyo/releases) 下載 | Linux、Windows、macOS |

Python、TypeScript 和 Rust 都附了迴圈，也就是 `Kernel`。`FileStorage` 把 session 存成一個檔案，Python、Rust、Node 都讀得了彼此的檔案；瀏覽器裡用 `PageStorage`。用 C 的話要自己呼叫 `step`，Karyo 會把 session 的每一筆紀錄交給你。

## 最小的 agent

你要寫呼叫模型的函式和 tool，tool 的名稱和 schema 由你放進給模型的請求。接著逐一回覆 want：`want.start(tools)` 會執行模型點名的 tool，Rust 則是自己用 `match` 比對名稱。下面三支程式是同一個 agent，模型用假的代替；它們都是這個 repository 裡的檔案，測試時會實際執行，輸出都是：

```text
user      How is the fern?
assistant (tool call: look)
tool      dry
assistant It is dry.
```

<details>
<summary><b>TypeScript</b></summary>

在空資料夾裡把下面這段存成 `smallest.mts`：

<!-- code: wasm/examples/smallest.ts -->
```ts
/** The smallest whole agent: a model, one tool, one message. */
import { Kernel, ToolCall } from "@kohaku-lab/karyo";
import type { Message } from "@kohaku-lab/karyo";

/** Your model service goes here. This one calls the tool, then answers. */
async function* model(messages: Message[]) {
  if (messages.at(-1)!.role === "user") {
    yield new ToolCall("a", "look", { at: "fern" });
  } else {
    yield "It is dry.";
  }
}

const tools = {
  look: async (_: { at: string }) => "dry",
};

const kernel = await Kernel.open();
kernel.put("How is the fern?");
for await (const want of kernel) {
  if (want.type === "ask_model") want.start(() => model(want.messages));
  if (want.type === "may_call") want.run(); // may this call run? yes
  if (want.type === "call_tool") want.start(tools);
  if (want.type === "turn_over") break;
}
for (const message of kernel.line) {
  const text = message.content ?? "(tool call: look)";
  console.log(message.role.padEnd(10) + text);
}
```

接著在同一個資料夾，用 Node 24 以上執行：

<!-- run: typescript -->
```sh
npm init -y
npm install @kohaku-lab/karyo
node smallest.mts
```

</details>

<details>
<summary><b>Rust</b></summary>

<!-- code: rust/examples/smallest.rs -->
```rust
//! The smallest whole agent: a model, one tool, one message.

use karyo::creature::conversation::Role;
use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};

/// Your model service goes here. This one calls the tool, then answers.
fn model(want: AskModel) -> Result<(), Failed> {
    let last = want.messages().last().expect("a message").role;
    if last == Role::User {
        want.answer(ToolCall::new("a", "look", "fern".into()));
    } else {
        want.answer("It is dry.");
    }
    Ok(())
}

/// What goes wrong in here is told to the model.
fn tool(want: CallTool) -> Result<String, String> {
    match want.name.as_str() {
        "look" => Ok("dry".into()),
        other => Err(format!("there is no tool {other}")),
    }
}

fn main() {
    let kernel = Kernel::new();
    kernel.put("How is the fern?");
    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::MayCall(want) => want.run(), // may this call run? yes
            Want::CallTool(want) => want.start_thread(tool),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    for message in kernel.line().messages() {
        let text = message.content().map_or("(tool call: look)", |one| one);
        println!("{:10}{text}", message.role.name());
    }
}
```

</details>

<details open>
<summary><b>Python</b></summary>

<!-- code: python/examples/1_smallest.py -->
```python
"""The smallest whole agent: a model, one tool, one message."""

import asyncio

from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    ToolCall,
    TurnOver,
)


async def model(messages):
    """Your model service goes here. This one calls the tool, then answers."""
    if messages[-1].role == "user":
        yield ToolCall("a", "look", {"at": "fern"})
    else:
        yield "It is dry."


async def look(at):
    return "dry"


async def main():
    kernel = Kernel()
    kernel.put("How is the fern?")
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():  # may this call run? yes
                want.run()
            case CallTool():
                want.start({"look": look})
            case TurnOver():
                break
    for message in kernel.line:  # the conversation
        print(f"{message.role:10}{message.content or '(tool call: look)'}")


asyncio.run(main())
```

</details>

## 幫你處理掉的事

- **tool 還在跑，有人傳訊息**。模型馬上就讀得到。執行中的 call 移到背景繼續跑：模型會先知道它還在跑，有結果時再收到結果。模型自己正在輸出的話，訊息要等這段回覆結束。[詳細說明](docs/messages.md)
- **模型一次要好幾個 tool**。它們平行執行；你也可以指定哪些要一個接一個。每個 call 都剛好有一個結果，模型讀到的順序就是它發出呼叫的順序。tool 不存在或執行失敗，也是一種結果。[詳細說明](docs/calls.md)
- **你按停止**。call 會被要求停止，而且每個仍然都有結果，模型服務才會接受下一次請求。背景中的 call 會繼續跑，除非你要求全部停止。[詳細說明](docs/stop.md)
- **模型服務沒回應**。打開一個選項就會自動重試：先等 1 秒，再等 2 秒、4 秒。[詳細說明](docs/choices.md#how-a-turn-goes-on-and-ends)
- **編輯、開分支、做摘要**。對話不會被原地修改：這三種操作都是另外組出一條新的對話，較早的訊息兩條共用。[詳細說明](docs/lines.md)
- **程式被砍掉**。session 存在檔案裡（瀏覽器是 `PageStorage`）的話，call 會先存下來，tool 才開始跑。重新打開後 agent 接著做，除非你要求，否則沒有任何 call 會執行第二次，模型也會知道哪些被中斷了。[詳細說明](docs/sessions.md)

這些都是預設行為。[Karyo 決定了什麼、怎麼改](docs/choices.md)。

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/turn-tall-dark-zh.svg">
  <source media="(max-width: 600px)" srcset="pictures/turn-tall-light-zh.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/turn-dark-zh.svg">
  <img src="pictures/turn-light-zh.svg" width="100%" alt="一輪的時間軸，由左到右。你說：幫蕨類澆水。模型開始回覆，話還沒講完就呼叫了 tool。tool 執行中，你問：你還在嗎？模型馬上回答。tool 跑完，模型把結果告訴你。">
</picture>
</p>

## 你要準備的

呼叫模型服務的程式、tool，以及決定什麼能執行的規則。

Karyo 沒有外掛機制：原本要靠外掛做的事，在收到 want 和回覆之間寫一般程式就好（[規則和外掛](docs/rules.md)）。它的幾個元件（訊息 queue、call 的順序、對話、紀錄）在 Python 和 Rust 也能[單獨拿來用](docs/parts.md)。

## Karyo 不包含什麼

不含模型 client、tool、prompt、計時器和使用者介面。它不會讓 agent 變聰明。

想要現成的 tool、外掛、sub-agent、多個 agent 組隊、伺服器和網頁，請用 [KohakuTerrarium](https://github.com/Kohaku-Lab/KohakuTerrarium)，一個打造複雜 agent 的框架。

## 效能開銷

這是 Karyo 本身花的時間，不含模型。2026 年 12 月 26 日用 [`python/scripts/measure.py`](python/scripts/measure.py) 量測；機器是閒置中的 Intel Xeon 工作站，Windows 11、Python 3.13。

| 項目 | 時間 |
|---|---:|
| 迴圈推進一步 | 0.7 到 1.5 µs |
| 轉送模型串流的一小段文字 | 0.3 µs |
| 跑完一整輪（一次 tool call），含 asyncio | 0.11 ms |
| 同上，加上存在記憶體的 session | 0.56 ms |
| 把一筆 2.2 KB 的紀錄寫進 session 檔案 | 0.04 ms |
| 從 32,000 則訊息的對話開一條分支 | 0.8 ms |

## 範例

[五支程式](examples)各有 Python、TypeScript、Rust 三種寫法：從最小的 agent 開始，接著是先問使用者、call 的順序、停止，最後一支會中途被砍掉再接著跑。

[`python/examples/`](python/examples) 另外有十一支不需要 API key 就能跑的程式：tool、規則、重新打開 session、兩個 agent、串流等等。另外一支 [`with_a_real_model.py`](python/examples/with_a_real_model.py) 接真的模型，任何 OpenAI 相容 API 都行。十一支裡有三支是照知名 agent 處理訊息、call 和停止的先後順序寫的：[pi](python/examples/in_the_way_of_pi.py) 和 [Claude Code](python/examples/in_the_way_of_claude_code.py) 在檔案開頭列出的情況下，跟 pi-agent-core 1.12.0 和 Claude Code 2.1.358 比對過；[agy](python/examples/in_the_way_of_agy.py) 只依照文件寫成，沒有比對過。

另外有[瀏覽器頁面的範例](wasm/examples/page.html)，以及自己寫 `step` 迴圈的最小 agent：[TypeScript](wasm/examples/steps.ts)、[Rust](rust/examples/steps.rs)、[C](c/examples/smallest.c)。

<details>
<summary>從原始碼建置</summary>

```bash
cargo test --release                  # 各元件單元測試、整輪測試、隨機事件順序測試
cd python
python scripts/build_here.py          # 建置函式庫
PYTHONPATH=. python -m unittest discover -s tests  # 從 Python 再測一次
python scripts/measure.py             # 在你的電腦上量出上面那張表
```

其他語言見 [docs/building.md](docs/building.md)。

</details>

## 名字

*Káryon* 在希臘文裡指堅果，也指果核；生物學借這個字稱呼細胞核。Apache 2.0。
