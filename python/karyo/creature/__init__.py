"""One agent, in parts that can be used alone.

``Kernel`` is the whole: things happen, and ``async for want in kernel`` gives what it wants done.
``Queue``, ``Calls``, ``Line`` and ``Session`` each work without the others, and ``core`` is the
same course of turns without asyncio, one step after the other.
"""

from karyo._native import (
    Calls,
    FileStorage,
    Line,
    MemoryStorage,
    Message,
    Queue,
    Session,
    ToolCall,
    VaultStorage,
)
from karyo.creature import core
from karyo.creature.aio import (
    AskModel,
    CallTool,
    ChooseEvents,
    ComposeMessages,
    Kernel,
    MayCall,
    RequestFailed,
    Retry,
    RunningCall,
    Temporary,
    TurnOver,
    WaitForModel,
    WorkFailed,
    WrapUpTurn,
)

__all__ = [
    "AskModel",
    "CallTool",
    "Calls",
    "ChooseEvents",
    "ComposeMessages",
    "FileStorage",
    "Kernel",
    "Line",
    "MayCall",
    "MemoryStorage",
    "Message",
    "Queue",
    "RequestFailed",
    "Retry",
    "RunningCall",
    "Session",
    "Temporary",
    "ToolCall",
    "TurnOver",
    "VaultStorage",
    "WaitForModel",
    "WorkFailed",
    "WrapUpTurn",
    "core",
]
