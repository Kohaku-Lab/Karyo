import type {
  Content,
  Core,
  Decision,
  Input,
  KeptRow,
  Message,
  ToolCall,
  Want,
} from "@kohaku-lab/karyo";

export type Yours = {
  model(
    messages: Message[],
    stopped: AbortSignal,
  ): AsyncIterable<string | ToolCall>;
  tools?: Record<
    string,
    (args: any, stopped: AbortSignal) => Promise<Content>
  >;
  /** May this call run? Without this every call may. */
  may?(call: ToolCall): Decision;
  /** Keeps the rows of a session; what it throws ends the program. */
  keep?(rows: KeptRow[]): void;
  /** Sees every want, to show what goes on. */
  see?(want: Want): void;
};

/** Carries out what a core wants, with a model, tools and rules of yours. */
export class Host {
  readonly core: Core;
  readonly #yours: Yours;
  readonly #todo: Want[] = [];
  readonly #running = new Map<string, AbortController>();
  #waiting: (() => void)[] = [];

  constructor(core: Core, yours: Yours) {
    this.core = core;
    this.#yours = yours;
    this.#carry(core.start());
  }

  put(content: Content) {
    this.happened({ type: "event", content });
  }

  /** What happened goes in, and what comes out is carried out in its order. */
  happened(...inputs: Input[]) {
    this.#carry(this.core.step(...inputs));
  }

  /** Waits until nothing runs and nothing is left to answer. */
  allDone(): Promise<void> {
    return new Promise((done) => {
      this.#waiting.push(done);
      this.#carry([]);
    });
  }

  #carry(wants: Want[]) {
    const busy = this.#todo.length > 0;
    this.#todo.push(...wants);
    if (busy) return;
    for (; this.#todo.length > 0; this.#todo.shift())
      this.#do(this.#todo[0]!);
    const { in_turn, waiting_events } = this.core.look();
    if (in_turn || waiting_events.length > 0 || this.#running.size > 0)
      return;
    for (const done of this.#waiting.splice(0)) done();
  }

  #do(want: Want) {
    this.#yours.see?.(want);
    switch (want.type) {
      case "ask_model":
        this.#ask(want.request, want.messages);
        break;
      case "may_call": {
        const { question, tool_call } = want;
        const decision = this.#yours.may?.(tool_call) ?? { run: {} };
        this.happened({ type: "call_decided", question, decision });
        break;
      }
      case "call_tool":
        this.#call(want.call, want.run.name, want.run.args);
        break;
      case "commit_rows":
        this.#yours.keep?.(want.rows);
        this.happened({ type: "rows_committed", up_to: want.up_to });
        break;
      case "cancel":
        this.#running.get(`ask ${want.request}`)?.abort();
        this.#running.get(`call ${want.call}`)?.abort();
    }
  }

  async #ask(request: number, messages: Message[]) {
    const stop = new AbortController();
    this.#running.set(`ask ${request}`, stop);
    let end: Input = { type: "model_done", request };
    try {
      for await (const piece of this.#yours.model(messages, stop.signal)) {
        if (stop.signal.aborted) break;
        this.happened(
          typeof piece === "string"
            ? { type: "model_said", request, content: piece }
            : { type: "model_called", request, tool_call: piece },
        );
      }
    } catch {
      end = { type: "model_failed", request };
    }
    this.#running.delete(`ask ${request}`);
    stop.signal.aborted ? this.#carry([]) : this.happened(end);
  }

  async #call(call: number, name: string, args: Content) {
    const stop = new AbortController();
    this.#running.set(`call ${call}`, stop);
    let end: Input;
    try {
      const tool = this.#yours.tools?.[name];
      if (!tool) throw new Error(`there is no tool ${name}`);
      const content = await tool(args, stop.signal);
      end = { type: "tool_result", call, content };
    } catch (why) {
      end = stop.signal.aborted
        ? { type: "tool_result", call, content: "[stopped]", how: "stopped" }
        : { type: "tool_result", call, content: `${why}`, how: "error" };
    }
    this.#running.delete(`call ${call}`);
    this.happened(end);
  }
}
