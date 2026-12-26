# Take only a part

Each part works without the others, from Python and from Rust.

| Part | Take it alone when |
|---|---|
| `Queue` | people, timers and machines all want to be heard, and nobody twice |
| `Calls` | some work runs side by side, some in order, and every piece needs one answer |
| `Line` | you keep conversations that branch and are shortened |
| `Session` | several write into one record and have to agree on the order |
| `Core` | you drive the loop yourself, without asyncio. TypeScript has this one too: [`steps.ts`](../wasm/examples/steps.ts), and in Rust [`steps.rs`](../rust/examples/steps.rs) |

```python
from karyo.creature import Queue

queue = Queue()
queue.put("Shall we begin?", sender="ann")
queue.put("It is nine.", sender="timer", own_turn=True)
queue.put("I am here too.", sender="bob")
while events := queue.claim():
    print([event.content for event in events])
```

```
['Shall we begin?', 'I am here too.']
['It is nine.']
```

`Core` takes one thing that happened, gives back what it wants, and ends. It has no clock, no thread and no await in it, so the same events always give the same wants. [What a host has to do](host.md) is one page.
