"""Two models: answers written down before, and any service with the API of OpenAI."""

import asyncio
import json
import os
import threading
import urllib.request

from karyo.creature import ToolCall


def scripted(*answers):
    """Each answer is a list of texts and calls."""
    left = iter(answers)

    async def model(line):
        for piece in next(left):
            yield piece

    return model


def service(name, tools=()):
    """A real one: ``MODEL_URL`` and ``MODEL_KEY`` say where. Its text comes as it is written."""
    url = os.environ["MODEL_URL"].rstrip("/") + "/chat/completions"
    head = {
        "Authorization": f"Bearer {os.environ['MODEL_KEY']}",
        "Content-Type": "application/json",
    }

    def read(messages, give, is_over):
        """In a thread: give each piece of the answer as the service sends it."""
        body = {
            "model": name,
            "stream": True,
            "messages": [_plain(one) for one in messages],
        }
        if tools:
            body["tools"] = [{"type": "function", "function": tool} for tool in tools]
        request = urllib.request.Request(url, json.dumps(body).encode(), head)
        try:
            with urllib.request.urlopen(request, timeout=120) as answer:
                for line in answer:
                    if is_over.is_set():
                        return
                    if line.startswith(b"data: {"):
                        for choice in json.loads(line[6:])["choices"]:
                            give(choice["delta"])
            give(None)
        except Exception as fault:  # it is raised where the answer is read
            give(fault)

    async def model(messages):
        loop, pieces, is_over = (
            asyncio.get_running_loop(),
            asyncio.Queue(),
            threading.Event(),
        )

        def give(piece):
            if not is_over.is_set():
                loop.call_soon_threadsafe(pieces.put_nowait, piece)

        threading.Thread(target=read, args=(messages, give, is_over), daemon=True).start()
        call = None
        try:
            while (piece := await pieces.get()) is not None:
                if isinstance(piece, Exception):
                    raise piece
                if piece.get("content"):
                    yield piece["content"]
                for part in piece.get("tool_calls") or ():
                    if call is None or part.get("index", 0) != call["index"]:
                        if call is not None:
                            yield _called(call)  # whole, for the next one begins
                        call = {
                            "index": part.get("index", 0),
                            "id": "",
                            "name": "",
                            "args": "",
                        }
                    wants = part.get("function", {})
                    call["id"] = part.get("id") or call["id"]
                    call["name"] += wants.get("name") or ""
                    call["args"] += wants.get("arguments") or ""
            if call is not None:
                yield _called(call)
        finally:
            is_over.set()

    return model


def _called(call):
    return ToolCall(call["id"], call["name"], json.loads(call["args"] or "{}"))


def _plain(one):
    said = {"role": one.role, "content": one.content}
    if one.tool_call_id:
        said["tool_call_id"] = one.tool_call_id
    if one.calls:
        said["tool_calls"] = [
            {
                "id": call.id,
                "type": "function",
                "function": {"name": call.name, "arguments": json.dumps(call.args)},
            }
            for call in one.calls
        ]
    return said


def show(title, line):
    print(title)
    for one in line:
        print(f"   {one.role:9} {one.content or [call.name for call in one.calls]}")
