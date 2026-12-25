"""What a host chooses through the wants of ``Kernel``."""

import asyncio
import unittest

from karyo.creature import (
    AskModel,
    CallTool,
    ChooseEvents,
    ComposeMessages,
    Kernel,
    MayCall,
    ToolCall,
    TurnOver,
    WaitForModel,
    WrapUpTurn,
)
from karyo.creature.core import Misuse


class Choices(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.ends = asyncio.Event()

    async def tool(self, name):
        await self.ends.wait()
        return f"{name} done"

    def said(self, kernel):
        return [one.content for one in kernel.line if one.content]

    async def test_what_is_left_out_waits_and_moves_no_calls(self):
        for takes in (False, True):
            kernel, asked, later = Kernel(choose=True), [], None
            self.ends.clear()
            kernel.put("All of it.")
            async for want in kernel:
                match want:
                    case ChooseEvents("running", events):
                        asked.append(("running", [one.content for one in events]))
                        want.take(*events if takes else ())
                        self.ends.set()
                    case ChooseEvents(at, events):
                        asked.append((at, [one.content for one in events]))
                        want.take(*(one for one in events if one.tag is not later))
                    case AskModel() if len(kernel.line) == 1:
                        want.answer(ToolCall("a", "one", {}))
                        want.answer(ToolCall("b", "two", {}))
                        want.end()
                    case AskModel(messages):
                        read = [one.content for one in messages if one.content]
                        want.end()
                    case MayCall(name):
                        want.run()
                        if name == "two":
                            later = kernel.put("Later.")
                    case CallTool(name):
                        want.start(self.tool(name))
                    case TurnOver():
                        break
            with self.subTest(takes=takes):
                self.assertEqual(asked[:2], [("idle", ["All of it."]), ("running", ["Later."])])
                if takes:
                    aside = "[it goes on, and its end is told later]"
                    self.assertEqual(read, ["All of it.", aside, aside, "Later."])
                else:
                    self.assertEqual(read, ["All of it.", "one done", "two done"])
                    self.assertIs(kernel.waiting_events[0], later)
            kernel.kill()

    async def test_a_choice_that_is_overtaken_holds_nothing_up(self):
        kernel = Kernel(choose=True)
        left = kernel.put("Never read.")
        choice = await anext(kernel)
        kernel.drop(left)
        self.assertEqual(await left, "dropped")
        await kernel.close()
        choice.take(*choice.events)
        self.assertTrue(choice.cancelled.is_set())
        self.assertEqual(len(kernel.line), 0)

    async def test_the_other_questions_have_their_answers_on_them(self):
        kernel, order = Kernel(compose=True, wrap_up=True, wait=True), []

        async def last():
            order.append("last things")

        over = kernel.put("Look.", "ann")
        async for want in kernel:
            match want:
                case ComposeMessages(events):
                    with self.assertRaises(Misuse):
                        want.write()
                    want.write(*(f"{one.sender} says: {one.content}" for one in events))
                case AskModel() if not order:
                    order.append("fails")
                    want.fail("away", temporary=True)
                case WaitForModel():
                    order.append("waits")
                    want.start(asyncio.sleep(0))
                case AskModel():
                    order.append("answers")
                    want.answer("Green.")
                    want.end()
                case WrapUpTurn("ok"):
                    want.start(last())
                case TurnOver():
                    break
        self.assertEqual(order, ["fails", "waits", "answers", "last things"])
        self.assertEqual((await over, self.said(kernel)), ("ok", ["ann says: Look.", "Green."]))
        await kernel.close()

    async def test_a_stop_ends_the_wait_for_the_model(self):
        kernel = Kernel(wait=True)
        over = kernel.put("Look.")
        (await anext(kernel)).fail("away", temporary=True)
        want = await anext(kernel)
        want.start(asyncio.sleep(3600))
        kernel.stop()
        self.assertEqual(await over, "stopped")
        await asyncio.wait_for(kernel.all_done(), 1)
        self.assertTrue(want.cancelled.is_set())

    async def test_calls_go_to_the_background_when_the_host_says_so(self):
        kernel = Kernel()
        kernel.put("Dig.")
        async for want in kernel:
            match want:
                case AskModel() if len(kernel.line) == 1:
                    want.answer(ToolCall("a", "dig", {}))
                    want.end()
                case AskModel():
                    want.end()
                case MayCall():
                    want.run()
                case CallTool(name):
                    want.start(self.tool(name))
                    kernel.to_background()
                case TurnOver():
                    break
        self.assertEqual(len(kernel.open_calls), 1)
        self.assertIn("goes on", self.said(kernel)[-1])
        kernel.kill()


if __name__ == "__main__":
    unittest.main()
