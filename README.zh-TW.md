<h1 align="center"><img src="pictures/mark.svg" width="44" align="center" alt=""> Karyo</h1>

<p align="center"><b>把 agent 迴圈做成函式庫。</b><br>支援 Python、TypeScript／JavaScript、Rust 和 C，以 Rust 實作。</p>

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

| 語言與安裝方式 | 執行環境 | 你另外要寫 |
|---|---|---|
| [**Python**](python/examples/1_smallest.py)<br>`pip install karyo` | 3.10 以上：Linux、Windows、macOS、Android | — |
| [**TypeScript, JavaScript**](wasm)<br>`npm install @kohaku-lab/karyo` | Node、Deno、瀏覽器 (WebAssembly) | `step` 迴圈、保存紀錄 |
| [**Rust**](rust)<br>`cargo add karyo` | Rust 1.87 以上，零相依 | `step` 迴圈、保存紀錄 |
| [**C**，以及能呼叫 C 的語言](c/include/karyo.h)：Go、Java、C#、Swift …<br>函式庫從 [release](https://github.com/Kohaku-Lab/Karyo/releases) 下載 | Linux、Windows、macOS | `step` 迴圈、保存紀錄 |

Python 版附了這個迴圈（`Kernel`，用 `async for` 跑），紀錄也能直接存成檔案。其他語言要自己寫迴圈呼叫 `step`，Karyo 會把每一筆紀錄交給你保存。

## 最小的 agent

你要寫呼叫模型的函式和 tool，tool 的名稱和 schema 由你放進給模型的請求。接著逐一回覆 want 就好。下面三支程式是同一個 agent，模型用假的代替；它們都是這個 repository 裡的檔案，測試時會實際執行，輸出都是：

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
import { load } from "@kohaku-lab/karyo";
import type { Input, Message } from "@kohaku-lab/karyo";

/** Your model service goes here. This one calls the tool, then answers. */
function model(messages: Message[], request: number): Input {
  if (messages.at(-1)!.role !== "user") {
    return { type: "model_said", request, content: "It is dry." };
  }
  const tool_call = { id: "a", name: "look", args: { at: "fern" } };
  return { type: "model_called", request, tool_call };
}

const look = (_args: unknown) => "dry";

const core = (await load()).open();
const wants = core.step({ type: "event", content: "How is the fern?" });
let want;
while ((want = wants.shift())) {
  switch (want.type) {
    case "ask_model": {
      const { request, messages } = want;
      const said = model(messages, request);
      wants.push(...core.step(said, { type: "model_done", request }));
      break;
    }
    case "may_call": {
      // May this call run? Yes, as the model wrote it.
      const { question } = want;
      const decision = { run: {} };
      wants.push(...core.step({ type: "call_decided", question, decision }));
      break;
    }
    case "call_tool": {
      const { call, run } = want;
      const content = look(run.args);
      wants.push(...core.step({ type: "tool_result", call, content }));
      break;
    }
  }
}
for (const message of core.look().messages) {
  const text = message.content ?? "(tool call: look)";
  console.log(message.role.padEnd(10) + text);
}
core.free();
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
use karyo::creature::core::{Core, Options, Texts};
use karyo::creature::protocol::{Input, NoRecorder, ResumePoint, Want};
use karyo::creature::vocab::{CallEnd, Decision, EventKind, Named};
use karyo::creature::vocab::{RequestNo, Run, ToolCall, When};

/// Your model service goes here. This one calls the tool, then answers.
fn model(last: Role, request: RequestNo) -> Input<String> {
    if last == Role::User {
        let tool_call = ToolCall::new("a", "look", "fern".into());
        Input::ModelCalled { request, tool_call, decision: None }
    } else {
        Input::ModelSaid { request, content: "It is dry.".into() }
    }
}

/// The model has finished its answer.
fn done(request: RequestNo) -> Input<String> {
    Input::ModelDone { request, instead: None, ask_again: false }
}

fn look(_at: &str) -> String {
    "dry".into()
}

fn main() {
    // No earlier record, none is kept, the default texts and options.
    let mut core = Core::<String>::new(
        ResumePoint::default(),
        Box::new(NoRecorder),
        Texts::default(),
        Options::default(),
    );
    let mut wants = core.start();
    let event = Input::Event {
        tag: 1, // your own number for this message
        content: "How is the fern?".into(),
        kind: EventKind::Person,
        sender: "user".into(),
        when: When::Shared,
    };
    wants.extend(core.step(event).unwrap());

    while !wants.is_empty() {
        let happened = match wants.remove(0) {
            Want::AskModel { request, .. } => {
                let said = core.line().messages();
                let last = said.last().expect("a message").role;
                vec![model(last, request), done(request)]
            }
            // May this call run? Yes, as the model wrote it.
            Want::MayCall { question, tool_call } => {
                let run = Run::new(tool_call.name, tool_call.args);
                let decision = Decision::Run(run);
                vec![Input::CallDecided { question, decision }]
            }
            Want::CallTool { call, run, .. } => {
                let content = look(&run.args);
                vec![Input::ToolResult { call, content, how: CallEnd::Ok }]
            }
            _ => continue,
        };
        wants.extend(core.step_all(happened).unwrap());
    }
    for message in core.line().messages() {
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
            case CallTool("look", args):
                want.start(look(**args))
            case TurnOver():
                break
    for message in kernel.line:  # the conversation
        print(f"{message.role:10}{message.content or '(tool call: look)'}")


asyncio.run(main())
```

</details>

## 幫你處理掉的事

- **tool 還在跑，有人傳訊息**。模型馬上就讀得到。執行中的 call 移到背景繼續跑：模型會先知道它還在跑，有結果時再收到結果。模型自己正在輸出的話，訊息要等這段回覆結束。[詳細說明](docs/messages.md)
- **模型一次要好幾個 tool**。它們平行執行；你也可以指定哪些要一個接一個。每個 call 都剛好有一個結果，模型讀到的順序就是它發出呼叫的順序。[詳細說明](docs/calls.md)
- **你按停止**。call 會被要求停止，而且每個仍然都有結果，模型服務才會接受下一次請求。[詳細說明](docs/stop.md)
- **編輯、開分支、做摘要**。對話不會被原地修改：這三種操作都是另外組出一條新的對話，較早的訊息兩條共用。[詳細說明](docs/lines.md)
- **程式被砍掉**。有 session 時，call 會先寫進硬碟，tool 才開始跑。重新打開後 agent 接著做，除非你要求，否則沒有任何 call 會執行第二次，模型也會知道哪些被中斷了。[詳細說明](docs/sessions.md)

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

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/board-tall-dark-zh.svg">
  <source media="(max-width: 600px)" srcset="pictures/board-tall-light-zh.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/board-dark-zh.svg">
  <img src="pictures/board-light-zh.svg" width="100%" alt="事件從你、你的計時器或另一個 agent 送進 Karyo。它呼叫模型、詢問你的規則、執行你的 tool，再收回文字、決定和結果。有 session 時，每一步都寫進硬碟。">
</picture>
</p>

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

[`python/examples/`](python/examples) 有十一支不需要 API key 就能跑的程式：tool、規則、重新打開 session、兩個 agent、串流等等。另外一支 [`with_a_real_model.py`](python/examples/with_a_real_model.py) 接真的模型，任何 OpenAI 相容 API 都行。另有三支是照知名 agent 處理訊息、call 和停止的先後順序寫的：[pi](python/examples/in_the_way_of_pi.py) 和 [Claude Code](python/examples/in_the_way_of_claude_code.py) 在檔案開頭列出的情況下，跟 pi-agent-core 1.12.0 和 Claude Code 2.1.358 比對過；[agy](python/examples/in_the_way_of_agy.py) 只依照文件寫成，沒有比對過。

Rust 範例在 [`rust/examples/`](rust/examples)，TypeScript 範例在 [`wasm/examples/`](wasm/examples)，其中一個是瀏覽器頁面。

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
