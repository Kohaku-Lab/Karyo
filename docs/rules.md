# Rules and plugins

Karyo knows no plugins. Whatever wants a say is plain code between a want and its answer:

```python
case AskModel() if money <= 0:
    want.refuse()                                    # the turn ends here
case AskModel(messages):
    messages.append(Message("user", today()))        # changes what is sent, not what is kept
    want.start(want.answer_all(model(messages)))
case MayCall("bash", args):
    want.start(ask_the_user(want))                   # only this call waits, not the program
case MayCall("search", args):
    want.run(args={**args, "limit": 5})              # runs, but as you want it
```

## While somebody is asked

Until a call is decided the answer of the model is not over. The program goes on, but what the model wrote behind the call waits, and so does a new message: the model
reads it after the decision. When people should be able to talk on while one of them thinks, let the call run at once and ask inside the tool:

```python
async def delete(it):
    if not await the_user_agrees(f"delete {it}?"):
        return "The user does not want that."
    ...

case MayCall():
    want.run()                                       # the asking is part of the work
case CallTool():
    want.start({"delete": delete})
```

Then the call goes on in the background when somebody speaks, as every running call does. After a restart it counts as lost, unless `rerun` says that it may be called again.

When the turn is stopped before you have decided, the call stays in the conversation, with `stopped_text` for an answer.

## An agent in an agent

A sub-agent is a second `Kernel` in the same session, under a name of its own. So is an agent inside a plugin.
