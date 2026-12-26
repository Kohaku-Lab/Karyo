# Stop

```python
turn = kernel.put("Look through every file.")
kernel.stop()                    # from anywhere, while it works
print(await turn)                # stopped
kernel.stop_all()                # the calls in the background too
```

**A stop ends the turn, not the calls in the background**, and every call goes there when somebody speaks while it runs. `stop()` gives those back. Each can be given to `stop` again,
which then ends only that one: `kernel.stop(one)`. So can a `CallTool`, or the id that the model gave the call and that a message has as `call_id`. `stop_all()` ends everything.

A tool that is told to stop has five seconds to end. After that the conversation goes on without it, and no call is left without an answer, which a model service would refuse. What the tool still returns or raises in that time is read by the model as how far it came: "97 of 200 files".

That is `Kernel`, in Python, TypeScript and Rust (`stop_call` there). The core below it has no clock: who steps it, as from C, gets a `Cancel` for each call and says how it ended: [host.md](host.md).
