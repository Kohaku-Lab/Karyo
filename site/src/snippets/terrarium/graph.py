from kohakuterrarium import Terrarium

async with Terrarium(session_dir="sessions") as engine:
    writer = await engine.add_creature("creatures/clerk", name="writer")  #: talk
    editor = await engine.add_creature("creatures/clerk", name="editor")  #: talk
    await engine.connect(writer, editor, channel="drafts")  #: talk
    await writer.run("Write a label for the fern. Send it to #drafts.")  #: talk

    checker = await engine.add_creature("creatures/clerk", name="checker")  #: join
    await engine.connect(writer, checker, channel="drafts")  #: join

    team = editor.graph_id  #: wire
    await engine.add_creature("creatures/clerk", name="printer", graph=team)  #: wire
    await engine.wire_output(editor, "printer")  #: wire

    await editor.run("Let a helper find out how much light it needs.")  #: helper

    await engine.remove_creature(checker)  #: leave
    print(sorted(one.name for one in engine.list_creatures()))  #: leave
