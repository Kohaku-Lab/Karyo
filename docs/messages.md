# A message while a tool runs

A call begins as soon as the model has written it, while the sentence round it goes on. A second message does not wait for the tool: the call moves beside the talk, the model answers, and the result is told when it is there. While the model itself is speaking, a message waits until it has finished.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="../pictures/turn-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="../pictures/turn-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/turn-dark.svg">
  <img src="../pictures/turn-light.svg" width="100%" alt="A turn as time goes on. You: Water the fern. The model begins to answer and calls the tool in mid-sentence. While the tool runs you ask: Are you there? The model answers at once. The tool ends, and the model tells its result.">
</picture>
</p>

```python
kernel.put("Water the fern.")
kernel.put("Are you there?")     # at any time, also from a timer or another agent
await kernel.all_done()
```

While a call waits for your permission a message waits too: [rules.md](rules.md) has the way around.

When a message is heard is yours to decide: [choices.md](choices.md).
