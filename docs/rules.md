# Rules and plugins

Karyo knows no plugins. Whatever wants a say is plain code between a want and its answer. In Python:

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

A sub-agent is a second `Kernel` in the same session, under a name of its own. So is an agent inside a plugin.
