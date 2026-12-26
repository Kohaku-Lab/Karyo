# Several calls in one answer

Calls of one answer run side by side, or one after the other where you say so. Each gets exactly one answer, and the model reads them in the order in which it asked.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/order-dark.svg">
  <img src="../pictures/order-light.svg" width="460" alt="look(shelf) and look(door) run at the same time as water(fern). water(moss) waits for water(fern). The model is asked again once all four have ended.">
</picture>
</p>

```python
case MayCall(name):
    want.run(ordered=name == "water", background=name == "grow")
```

`after=[ids]` has a call wait for earlier calls of the same answer. All that can be decided is in [choices.md](choices.md).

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
