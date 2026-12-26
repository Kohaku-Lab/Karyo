<h1 align="center"><img src="pictures/mark.svg" width="44" align="center" alt=""> Karyo</h1>

<p align="center"><b>蓋 agent 用的地基。</b><br>哪一種 agent 都能拿它當底層，怎麼運作由你決定。</p>

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/board-tall-dark-zh.svg">
  <source media="(max-width: 600px)" srcset="pictures/board-tall-light-zh.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/board-dark-zh.svg">
  <img src="pictures/board-light-zh.svg" width="100%" alt="Karyo 是紫色瓶子裡的一顆琥珀色寶石。你、計時器、另一個 agent 把事件送進來；它呼叫模型、詢問你的規則、執行你的 tool，再收回文字、決定和結果。每一步都寫進硬碟。">
</picture>
</p>

<p align="center">
  <a href="https://pypi.org/project/karyo/"><img src="https://img.shields.io/pypi/v/karyo?color=5a4fcf&amp;labelColor=4a4038" alt="PyPI 上的最新版本"></a>
  <a href="https://pypi.org/project/karyo/"><img src="https://img.shields.io/badge/python-3.10%2B-0f52ba?labelColor=4a4038" alt="Python 3.10 以上"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/rust-no%20dependencies-966200?labelColor=4a4038" alt="作為 Rust 函式庫使用時零相依"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-1b6b5a?labelColor=4a4038" alt="授權：Apache 2.0"></a>
</p>

<p align="center"><a href="README.md">English</a> · 繁體中文</p>

這個迴圈你大概寫過：呼叫模型、執行它要的 tool、再呼叫一次。後來要處理 tool 跑到一半使用者插話、某個 tool call 不准執行、程式中途被砍掉，迴圈越長越大，最後沒人敢動。Karyo 就是把這些都處理好的那個迴圈，除此之外什麼都沒有。以 Rust 實作，可以從 Python、TypeScript 或 Rust 使用，也不限定 agent 的形式。它告訴你要做什麼，你來執行。

```bash
pip install karyo                # Python
cargo add karyo                  # Rust
```

TypeScript、JavaScript 的 `@kohaku-lab/karyo` 這幾天會上 npm；檔案已經在 [Release](https://github.com/Kohaku-Lab/Karyo/releases) 裡。

```python
from karyo.creature import AskModel, CallTool, Kernel, MayCall, TurnOver

async def agent(model, tools, said):
    kernel = Kernel()
    kernel.put(said)
    async for want in kernel:
        match want:
            case AskModel(messages):          # 呼叫模型，回覆逐字串流
                want.start(want.answer_all(model(messages)))
            case MayCall("delete"):           # 這個 tool call 可以執行嗎？
                want.refuse("使用者不想刪除。")
            case MayCall():
                want.run()
            case CallTool(name, args):        # 執行
                want.start(tools[name](**args))
            case TurnOver():                  # 沒有其他事要做
                return kernel.line[-1].content
```

這樣就是一個完整的 agent。`model(messages)` 是你寫的 async generator，模型服務送來什麼就 yield 什麼：文字或 `ToolCall`。`tools` 是一個放 async function 的 dict。`async for` 只負責搬運：把它要做的事交出去，再把結果帶回來。順序由 Karyo 管；agent 的行為寫在這裡，由你決定。

## 手刻迴圈容易漏掉的事

以下是 Karyo 的預設行為。

### tool 還在跑，有人傳訊息

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/turn-tall-dark-zh.svg">
  <source media="(max-width: 600px)" srcset="pictures/turn-tall-light-zh.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/turn-dark-zh.svg">
  <img src="pictures/turn-light-zh.svg" width="100%" alt="一輪的時間軸，由左到右。你說：幫蕨類澆水。模型開始回覆，話還沒講完就呼叫了 tool。tool 執行中，你問：你還在嗎？模型馬上回答。tool 跑完，模型把結果告訴你。">
</picture>
</p>

模型一寫完 tool call，tool 就開始跑，同一則回覆的其餘部分照樣串流。第二則訊息不用等 tool：tool call 移到背景繼續跑，模型先回覆你，結果出來再告訴你。如果模型正在生成回覆，訊息會等它講完。

```python
kernel.put("幫蕨類澆水。")
kernel.put("你還在嗎？")          # 隨時都能呼叫，計時器或其他 agent 也一樣
await kernel.all_done()
```

### 一次四個 tool call，其中兩個要照順序

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="pictures/order-dark-zh.svg">
  <img src="pictures/order-light-zh.svg" width="460" alt="look(shelf)、look(door) 和 water(fern) 同時跑，water(moss) 等 water(fern) 跑完。四個都完成後，再呼叫模型。">
</picture>
</p>

同一則回覆裡的 tool call 預設平行執行，指定照順序的就一個接一個。每個 call 都剛好有一個結果，模型看到的順序就是它發出呼叫的順序。

```python
case MayCall(name):
    want.run(ordered=name == "water", background=name == "grow")
```

### 停止

```python
turn = kernel.put("把所有檔案看過一遍。")
kernel.stop()                    # 執行中隨時可以呼叫，任何地方都行
print(await turn)                # stopped
```

被要求停止的 tool 有五秒收尾。超過時間，對話就不等它了。每個 tool call 一定會有結果；缺了任何一個，模型服務會拒絕整個請求。

### 回到先前的訊息

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="pictures/lines-dark-zh.svg">
  <img src="pictures/lines-light-zh.svg" width="460" alt="一段有三則訊息的對話。從第二則分支出一條新的，接著說：改成澆水。原本那條還在。">
</picture>
</p>

對話是 immutable 的。要改就組出一條新的，相同的訊息兩條共用。編輯、開分支、把前面換成摘要，都是同一個操作：

```python
# 從第二則後面開分支
await kernel.switch(kernel.line.grow(slice(0, 2)), "改成澆水。")

# 把前兩則換成一則摘要
summary = Message("user", "[先前摘要：蕨類的葉子是綠的。]")
kernel.switch(kernel.line.grow(summary, slice(2, None)))
```

### 程式跑到一半被砍

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="pictures/power-dark-zh.svg">
  <img src="pictures/power-light-zh.svg" width="460" alt="dig 這個 tool 跑到一半時，程式被砍掉。在那之前的每一步都已經寫進檔案。重新開啟後迴圈會接著跑，模型問：要再挖一次嗎？">
</picture>
</p>

```python
kernel = Kernel(Session(VaultStorage("garden")))
```

有 session 時，tool call 會先寫進檔案，tool 才開始執行。程式被砍掉後，重開同一個檔案，agent 從中斷處接著做。同一個 call 不會執行第二次，模型會被告知哪些被中斷了。如果整台電腦斷電，最後一小段紀錄可能遺失，但檔案不會損毀。

## 由你決定

Karyo 不預設 agent 該長什麼樣子。訊息何時讀取、哪些 tool call 一起跑、停止時怎麼處理、模型看到什麼，都由你寫；沒寫的部分，就照本頁描述的預設行為。

| | 寫法 | 預設 |
|---|---|---|
| 訊息何時讀取？ | `Kernel(choose=True)`，由 `ChooseEvents` 問你 | 立刻讀取，執行中的 call 移到背景 |
| 哪些 call 一起跑？ | `want.run()` 的 `ordered=True` 或 `after=[ids]` | 全部平行 |
| 一輪何時結束？ | `want.skip()` 可以提早結束 | 模型回覆裡沒有 tool call 時 |
| 停止後給 tool 多久？ | `want.start()` 的 `patience=1` | 五秒 |
| 模型看到什麼？ | 直接改 `messages` | 說過的所有內容 |

[所有決定點、預設值和改法](docs/choices.md)整理在一頁。固定不能改的很少，原因也寫在那裡。例如：還有 tool call 沒拿到結果時，不會呼叫模型，因為模型服務不接受這樣的對話。

### 模仿你熟悉的 agent

三支短程式，照你熟悉的 agent 處理訊息、tool call 和停止的先後順序寫成。前兩支的順序跟 pi-agent-core 1.12.0、Claude Code 2.1.358 本尊比對過，只限檔案開頭列出的情況；第三支依照 agy 的文件，沒有比對過。哪裡不同也都有註明。

- [pi](python/examples/in_the_way_of_pi.py)：有些訊息立刻插入改變方向（steering），有些等工作做完才讀
- [Claude Code](python/examples/in_the_way_of_claude_code.py)：唯讀的 call 平行跑，會改東西的單獨跑
- [agy](python/examples/in_the_way_of_agy.py)：用一個設定決定訊息要不要等這一輪結束

## 規則和外掛

Karyo 沒有外掛機制。想介入的邏輯，就是寫在「它要做的事」和「你回的結果」之間的一般 Python：

```python
case AskModel() if money <= 0:
    want.refuse()                                    # 這一輪到這裡結束
case AskModel(messages):
    messages.append(Message("user", today()))        # 只影響送出的內容，不改紀錄
    want.start(want.answer_all(model(messages)))
case MayCall("bash", args):
    want.start(ask_the_user(want))                   # 只有這個 call 在等，程式不會卡住
case MayCall("search", args):
    want.run(args={**args, "limit": 5})              # 照你改過的參數執行
```

sub-agent 就是同一個 session 裡的另一個 `Kernel`，用自己的名字。外掛裡的 agent 也是。

## 只用其中一個元件

每個元件都能單獨使用，Python 和 Rust 都可以。

| 元件 | 適合單獨使用的情況 |
|---|---|
| `Queue` | 人、計時器、機器都要送訊息進來，而且每則只能處理一次 |
| `Calls` | 有些工作平行跑、有些照順序，每件都要有結果 |
| `Line` | 對話會分支、會縮短 |
| `Session` | 多方寫同一份紀錄，順序要一致 |
| `Core` | 迴圈由你自己驅動，不用 asyncio |

```python
from karyo.creature import Queue

queue = Queue()
queue.put("可以開始了嗎？", sender="小安")
queue.put("九點了。", sender="計時器", own_turn=True)
queue.put("我也到了。", sender="阿波")
while events := queue.claim():
    print([event.content for event in events])
```

```
['可以開始了嗎？', '我也到了。']
['九點了。']
```

`Core` 一次接收一個事件，回傳它要做的事，然後就返回。裡面沒有時鐘、thread 和 await，所以同樣的事件一定得到同樣的結果。[host 要做哪些事](docs/host.md)，一頁寫完。

## 嵌進其他程式

core 不含時鐘、thread、檔案和網路操作，也沒有任何相依套件。有事發生時呼叫它，它回傳需要做的事。已經有 event loop 的程式嵌得進去，沒有的也可以。

Python 和 [Rust](rust) 有各自的原生物件，[TypeScript 和 JavaScript](wasm) 也有，在 Node、Deno 和網頁裡都能用。其他能呼叫 C 的語言有 [C 函式庫](c/include/karyo.h)，進出的資料格式有[書面定義](docs/format.md)。

## 效能開銷

2026 年 12 月 26 日量測：閒置的 Intel Xeon 工作站、Windows 11、Python 3.13。量測程式是 [`python/scripts/measure.py`](python/scripts/measure.py)。

| 項目 | 時間 |
|---|---:|
| 迴圈推進一步 | 0.7 到 1.5 µs |
| 轉送模型串流的一小段文字 | 0.3 µs |
| 跑完一整輪（一次 tool call），含 asyncio | 0.11 ms |
| 同上，加上存在記憶體的 session | 0.56 ms |
| 把一筆 2.2 KB 的紀錄寫進 session 檔案 | 0.04 ms |
| 從 32,000 則訊息的對話組出新的一條 | 0.8 ms |

五十個 sub-agent 各呼叫模型十次，留下 3,876 筆紀錄、3.6 MB 的檔案，開啟期間旁邊另有 8.2 MB 的 journal。查出其中一個停在哪裡，花 3 ms。

## Karyo 不包含什麼

不含 LLM provider、tool、prompt、計時器和介面。它不會讓 agent 變聰明，只負責把順序管好，讓程式的其他部分不必操心。

想全部自己決定，用 Karyo；想要現成的好預設，用 [KohakuTerrarium](https://github.com/Kohaku-Lab/KohakuTerrarium)：做複雜 agent 的框架，內建 tool、外掛、sub-agent 和多 agent 團隊。

## 範例

十一支範例程式，一支一個檔案，不需要 API key 就能跑：[`python/examples/`](python/examples)。[`with_a_real_model.py`](python/examples/with_a_real_model.py) 支援任何 OpenAI 相容 API 的模型服務。

<details>
<summary>從原始碼建置</summary>

```bash
cargo test --release                  # 各元件單元測試、整輪測試、隨機順序測試
cd python
python scripts/build_here.py          # 建置函式庫
python -m unittest discover -s tests  # 從 Python 再測一次，PYTHONPATH=.
python scripts/measure.py             # 在你的電腦上量出上面那張表
```

</details>

## 名字

*Káryon* 是希臘文的堅果，也指果核。生物學借這個字稱呼細胞核：很小，位在中央，周圍的一切照它的指示運作。

Apache 2.0。
