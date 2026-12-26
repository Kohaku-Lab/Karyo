---
title: "Stop"
summary: "What becomes of the calls that run."
---

<!-- pieces: stop -->

A tool that is told to stop has five seconds to end with `Kernel`. After that the conversation goes on without it, and no call is left without an answer, which a model service would refuse.

The core has no clock. In Rust, TypeScript and C a stop gives a `Cancel` for each call, and your program says how it ended: [The duties of a host](host.md).
