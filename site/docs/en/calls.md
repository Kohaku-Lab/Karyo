---
title: "Several calls in one answer"
summary: "Side by side, in order or in the background, and each with one result."
---

Calls of one answer run side by side, or one after the other where you say so. Each gets exactly one answer, and the model reads them in the order in which it asked.

<!-- picture: order -->

<!-- pieces: order -->

`after=[ids]` has a call wait for earlier calls of the same answer. All that can be decided is in [What Karyo decides, and how to choose otherwise](choices.md).

## Run them

```python
case CallTool():
    want.start({"water": water, "look": look})
```

Give all your tools, and the one that the model named is called with the arguments that it wrote. In TypeScript this is `want.start(tools)`; in Rust it is a function that
matches on `want.name`. Models write a wrong name or a wrong argument every day. Because the tool is looked up and called inside the started work, that is a failed call like
any other: the model reads what was wrong and may try again. Look up the tool yourself, as in `want.start(tools[name](**args))`, and the same mistake ends the loop that
reads the wants, and whoever waits for the turn waits for ever.

You hear of each failed tool too: `WorkFailed`, a notice for `on_notice`, has the exception. Python writes it to the log with its traceback; TypeScript and Rust write it to the
console when nobody listens.
