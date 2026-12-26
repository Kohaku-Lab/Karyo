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
