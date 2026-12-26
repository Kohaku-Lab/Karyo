# Edit, branch, summarize

A conversation never changes. What is different is a new line, and both share the messages they have in common. To edit, to branch and to put a summary in the place of what was said are the same operation.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/lines-dark.svg">
  <img src="../pictures/lines-light.svg" width="460" alt="A conversation of three messages. From the second one a new line goes on with: Water it. The old line is still there.">
</picture>
</p>

```python
# A branch behind the second message.
await kernel.switch(kernel.line.grow(slice(0, 2)), "Water it.")

# A summary in the place of the first two.
summary = Message("user", "[Before: the fern is green.]")
kernel.switch(kernel.line.grow(summary, slice(2, None)))
```

In TypeScript that is `kernel.switch([[0, 2]], { content: "Water it." })`, and in C the input `switch_line`: [format.md](format.md).
