# Stop

```python
turn = kernel.put("Look through every file.")
kernel.stop()                    # from anywhere, while it works
print(await turn)                # stopped
```

A tool that is told to stop has five seconds to end with `Kernel`. After that the conversation goes on without it, and no call is left without an answer, which a model service would refuse.

The core has no clock. In Rust, TypeScript and C a stop gives a `Cancel` for each call, and your program says how it ended: [host.md](host.md).
