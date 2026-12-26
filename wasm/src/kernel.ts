/** The kernel with its loop: `for await (const want of kernel)` gives what it wants, one after the other. */
import { load, Misuse } from "./index.ts";
import type { Core, Karyo } from "./index.ts";
import { ToolCall } from "./protocol.ts";
import type { Content } from "./pack.ts";
import type { Act, EventKind, Input, Message, Options, Piece, Run, Said, State, TurnEnd, TurnEvent, WaitingEvent } from "./protocol.ts";
import { Shared } from "./storage.ts";
import type { Storage } from "./storage.ts";

type Of<T extends Act["type"]> = Extract<Act, { type: T }>;

/** How the turn of something that was put ends: `dropped` when it was taken back before, `suspended` when the kernel was closed before. */
export type Turn = Promise<TurnEnd | "dropped">;

/**
 * Throw it when the model does not answer and waiting may help. Without it the kernel sees that
 * for itself: a line that `fetch` has lost, a time that ran out, and whatever has a `status` of
 * 408, 409, 425, 429 or 500 and more. So `if (!answer.ok) throw answer;` is all that a request needs.
 */
export class Temporary extends Error {
  override name = "Temporary";
}

/** What `fetch` says in Node, Chrome, Firefox, Safari and Deno when the line is down. */
const LOST_LINE = /^(fetch failed|failed to fetch|network ?error|load failed|terminated|error sending request|the network connection was lost|connection (error|closed|reset))/i;

function isTemporary(fault: unknown, depth = 0): boolean {
  if (typeof fault !== "object" || fault === null || depth > 4) return false;
  if (fault instanceof Temporary) return true;
  const { status, name, message, code, cause } = fault as { [field: string]: unknown };
  if (typeof status === "number" && status > 0) return status >= 500 || [408, 409, 425, 429].includes(status);
  if (name === "TimeoutError" || (typeof message === "string" && LOST_LINE.test(message))) return true;
  if (typeof code === "string" && /^(ECONN|ETIMEDOUT|EPIPE|ENOTFOUND|EAI_AGAIN|ENETUNREACH|EHOSTUNREACH|UND_ERR_)/.test(code)) return true;
  return isTemporary(cause, depth + 1);
}

/** A fault in words, a `Response` too. */
function told(fault: unknown): string {
  const { status, statusText, url } = (fault ?? {}) as { [field: string]: unknown };
  if (typeof status === "number" && typeof url === "string") return `${url} answers ${status} ${statusText ?? ""}`.trim();
  return String(fault);
}

/** What a want has to be done with. `signal` is aborted when nobody needs it any more. */
abstract class Work {
  /** @internal */
  readonly _kernel: Kernel;
  readonly #want: number;
  #abort: AbortController | undefined;
  #isCancelled = false;
  /** Whether nobody has answered it. */
  #isOpen = true;

  /** @internal */
  constructor(kernel: Kernel, want: number) {
    this._kernel = kernel;
    this.#want = want;
  }

  get signal(): AbortSignal {
    if (this.#abort === undefined) {
      this.#abort = new AbortController();
      if (this.#isCancelled) this.#abort.abort();
    }
    return this.#abort.signal;
  }

  /**
   * Have `work` do it. A fault of it is reported. `patience`: so many milliseconds after it was
   * aborted the kernel goes on without work that does not end.
   */
  start(work: (signal: AbortSignal) => unknown, { patience = 5000 }: { patience?: number } = {}): void {
    this._kernel._say({ type: "started", want: this.#want, patience: Math.min(Math.max(0, Math.round(patience)), 2 ** 31 - 1) });
    void (async () => this._take(await work(this.signal)))().then(
      (result) => this.#ends("ok", result),
      (fault) => this.#ends(this.#isCancelled ? "stopped" : "error", fault),
    );
  }

  #ends(how: "ok" | "error" | "stopped", brought: unknown): void {
    const wasOpen = this.#isOpen && !this._kernel.isOver;
    this.#isOpen = false;
    const end = { type: "ended", want: this.#want, how } as const;
    if (how === "ok") kept(brought as Content, (content) => this._kernel._say({ ...end, content }));
    else this._kernel._say({ ...end, content: told(brought), temporary: isTemporary(brought) });
    if (wasOpen && how !== "ok") this._failed(brought);
  }

  /** What becomes of the result of the work before it counts. */
  protected async _take(_result: unknown): Promise<unknown> {
    return undefined;
  }

  protected _failed(_fault: unknown): void {}

  /** Whether the kernel still waited for an answer. */
  protected _answer(input: Input): boolean {
    const wasOpen = this.#isOpen && !this._kernel.isOver;
    this._kernel._say({ type: "answer", want: this.#want, input });
    this.#isOpen = false;
    return wasOpen;
  }

  /** @internal */
  _cancel(): void {
    this.#isCancelled = true;
    this.#abort?.abort();
  }

  /** @internal */
  get _isCancelled(): boolean {
    return this.#isCancelled;
  }
}

/** A value that cannot be packed is told by its text. */
function kept(content: Content | undefined, say: (content: Content | undefined) => void): void {
  try {
    say(content);
  } catch (fault) {
    if (fault instanceof Misuse || !(fault instanceof TypeError || fault instanceof RangeError)) throw fault;
    say(String(content));
  }
}

/**
 * Ask the model for the next answer. `new_input`: something was said since the last request.
 * `half_answer`: the last message is half an answer that is to go on.
 */
export class AskModel extends Work {
  readonly type = "ask_model";
  readonly messages: Message[];
  readonly new_input: boolean;
  readonly half_answer: boolean;
  readonly #request: number;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"ask_model">) {
    super(kernel, one.want!);
    this.messages = one.messages;
    this.new_input = one.new_input;
    this.half_answer = one.half_answer;
    this.#request = one.request;
  }

  /** The next piece: a text, or a `ToolCall`, about which `may_call` asks then. */
  answer(piece: Content | ToolCall): void {
    const request = this.#request;
    if (piece instanceof ToolCall) this._kernel.step({ type: "model_called", request, tool_call: { ...piece } });
    else this._kernel.step({ type: "model_said", request, content: piece });
  }

  /** Take every piece. What `start` gets back from its work it takes by itself, and then the end. */
  async answerAll(pieces: AsyncIterable<Content | ToolCall> | Iterable<Content | ToolCall>): Promise<void> {
    for await (const piece of pieces) {
      if (this._isCancelled) return;
      this.answer(piece);
    }
  }

  protected override async _take(result: unknown): Promise<unknown> {
    if (typeof result === "object" && result !== null && Symbol.asyncIterator in result) await this.answerAll(result as AsyncIterable<Content>);
    return undefined;
  }

  /** The answer is whole. `instead` replaces its text; `ask_again`: ask once more. */
  end({ instead, ask_again }: { instead?: Content; ask_again?: boolean } = {}): void {
    this._answer({ type: "model_done", request: this.#request, instead, ask_again });
  }

  /** The request failed. `temporary`: waiting may help; without it `why` says so. `instead` replaces its words. */
  fail(why: unknown, { temporary = isTemporary(why), instead }: { temporary?: boolean; instead?: Content } = {}): void {
    if (this._answer({ type: "model_failed", request: this.#request, temporary, instead })) this._failed(why);
  }

  /** The model is not asked and the turn ends. `suspend`: it goes on in a later one. */
  refuse({ suspend = false } = {}): void {
    this._answer({ type: "model_not_asked", request: this.#request, how: suspend ? "suspended" : "refused" });
  }

  /** The model is not asked, for nothing is left to do: the turn ends as `ok`. */
  skip(): void {
    this._answer({ type: "model_not_asked", request: this.#request, how: "ok" });
  }

  protected override _failed(fault: unknown): void {
    if (!this._isCancelled) console.warn("karyo: the model did not answer:", told(fault));
  }
}

/** The model wants to call `name`: may it, and how? */
export class MayCall extends Work {
  readonly type = "may_call";
  readonly id: string;
  readonly name: string;
  readonly args: any;
  /** What the service of the model wants back with the call. */
  readonly extra: any;
  readonly #question: number;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"may_call">) {
    super(kernel, one.want!);
    ({ id: this.id, name: this.name, args: this.args, extra: this.extra } = one.tool_call);
    this.#question = one.question;
  }

  /**
   * It runs, perhaps as another one. What a run does not say is as the model wrote it.
   * `ordered`: not beside other such calls of the answer. `after`: the ids of earlier calls that
   * it waits for. `background`: the turn goes on without it. `notify`: the model hears of its end then.
   */
  run(run: Partial<Run> = {}): void {
    this._answer({ type: "call_decided", question: this.#question, decision: { run } });
  }

  /** It does not run, and the model reads why. */
  refuse(why: Content): void {
    this._answer({ type: "call_decided", question: this.#question, decision: { refuse: why } });
  }
}

/** Run this. `id` is what the model calls it. */
export class CallTool extends Work {
  readonly type = "call_tool";
  readonly call: number;
  readonly id: string;
  readonly name: string;
  readonly args: any;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"call_tool">) {
    super(kernel, one.want!);
    this.call = one.call;
    this.id = one.id;
    ({ name: this.name, args: this.args } = one.run);
  }

  done(content: Content = null): void {
    this.#report(content, "ok");
  }

  fail(why: Content): void {
    this.#report(why, "error");
  }

  stopped(content: Content = "[stopped]"): void {
    this.#report(content, "stopped");
  }

  #report(result: Content, how: "ok" | "error" | "stopped"): void {
    kept(result, (content = null) => this._answer({ type: "tool_result", call: this.call, content, how }));
  }

  protected override async _take(result: unknown): Promise<unknown> {
    return result;
  }
}

/** With `tag`: what `put` gave back. */
type Tagged<T> = Omit<T, "tag"> & { tag?: Turn };

/**
 * Which of these `events` does the agent take in now? With `choose`. `at`: `idle`, when no turn
 * runs; `running`, when a person has spoken while calls run; `calls`, when those of an answer
 * are over and the model is asked next; `end`, when the turn would end.
 */
export class ChooseEvents extends Work {
  readonly type = "choose_events";
  readonly at: "idle" | "running" | "calls" | "end";
  readonly events: Tagged<WaitingEvent>[];
  readonly #ticket: number;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"choose_events">) {
    super(kernel, one.want!);
    this.at = one.at;
    this.events = one.events.map((event) => kernel._tagged(event));
    this.#ticket = one.ticket;
  }

  /** These, in this order. The others wait on, and have no effect until they are taken. */
  take(...events: { event: number }[]): void {
    this._answer({ type: "events_chosen", ticket: this.#ticket, events: events.map((one) => one.event) });
  }
}

/**
 * Make the messages of these `events`. With `compose`. `now_in_background`: the calls that went
 * there, each of which needs a text. `cut_requests`: what a stop left unfinished. `busy`: the
 * turn had something to do besides.
 */
export class ComposeMessages extends Work {
  readonly type = "compose_messages";
  readonly events: Tagged<TurnEvent>[];
  readonly now_in_background: number[];
  readonly cut_requests: Content[];
  readonly busy: boolean;
  readonly #ticket: number;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"compose_messages">) {
    super(kernel, one.want!);
    this.events = one.events.map((event) => kernel._tagged(event));
    ({ now_in_background: this.now_in_background, cut_requests: this.cut_requests, busy: this.busy } = one);
    this.#ticket = one.ticket;
  }

  /**
   * One message for all events, or one for each. `also`: what `put` gave back for events that
   * still wait, and that stand in the messages too. `drop_events`: they say nothing and get
   * none; then the model is asked only if the conversation owes an answer, or with `ask_anyway`.
   */
  write(messages: Content[], { also = [], ...how }: { background_texts?: Content[]; drop_events?: boolean; also?: Turn[]; ask_anyway?: boolean } = {}): void {
    this._answer({ type: "messages_composed", ticket: this.#ticket, messages, also: this._kernel._tags(also), ...how });
  }
}

/** The turn is about to end so. `background`: its calls that go on. With `wrap_up`. */
export class WrapUpTurn extends Work {
  readonly type = "wrap_up_turn";
  readonly how: TurnEnd;
  readonly background: number[];
  readonly #ticket: number;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"wrap_up_turn">) {
    super(kernel, one.want!);
    ({ how: this.how, background: this.background } = one);
    this.#ticket = one.ticket;
  }

  /** Now it may end. */
  done(): void {
    this._answer({ type: "turn_wrapped_up", ticket: this.#ticket });
  }

  protected override _failed(fault: unknown): void {
    console.warn("karyo: the end of a turn:", told(fault));
  }
}

/** The service of the model does not answer. With `wait`. When the work that it is started with ends, the model is asked again. */
export class WaitForModel extends Work {
  readonly type = "wait_for_model";
  readonly #request: number;

  /** @internal */
  constructor(kernel: Kernel, one: Of<"wait_for_model">) {
    super(kernel, one.want!);
    this.#request = one.request;
  }

  /** Ask the model again, or with `gave_up` end the turn. */
  over(why: "time" | "new_model" | "gave_up" = "time"): void {
    this._answer({ type: "wait_over", request: this.#request, why });
  }

  protected override _failed(fault: unknown): void {
    if (!this._isCancelled) console.warn("karyo: while waiting for the model:", told(fault));
  }
}

/** The turn has ended. */
export type TurnOver = { type: "turn_over"; how: TurnEnd };

export type KernelWant = AskModel | MayCall | CallTool | TurnOver | ChooseEvents | ComposeMessages | WrapUpTurn | WaitForModel;

/** What may be shown besides. */
export type Notice =
  | { type: "turn_began" }
  | { type: "call_waits"; call: number; behind: number }
  | { type: "call_in_background"; call: number; still_blocks: boolean }
  | { type: "line_switched"; line: number }
  | { type: "event_settled"; tag: Turn | undefined; how: TurnEnd | "dropped" }
  /** The disk refuses. No call begins whose row is not kept, and it is tried again. */
  | { type: "rows_not_committed"; up_to: number; why: unknown };

/** With `compose`, `wrap_up`, `wait` or `choose` the wants of these names come too. */
export type KernelOptions = Omit<Options, "rows" | "gaps" | "loop"> & {
  /** Where the conversation is kept; kernels with the same one share a session, each under its own `name`. Without one nothing is kept. */
  storage?: Storage;
  /** Whether a call without a result is called again after a restart, such as a question to the user. The model hears that the others were lost. */
  rerun?: (run: Run) => boolean;
  on_notice?: (one: Notice) => void;
  /** Without it an unfinished turn does not go on by itself. */
  start?: boolean;
  /** The WebAssembly, where it does not lie beside the script. */
  karyo?: Karyo;
};

export type PutOptions = {
  sender?: string;
  kind?: EventKind;
  own_turn?: boolean;
  first?: boolean;
  wakes?: boolean;
  /** Aborted, it takes the message back, or stops the turn that has it. */
  signal?: AbortSignal;
};

let loaded: Promise<Karyo> | undefined;

function loadOnce(): Promise<Karyo> {
  loaded ??= load();
  // Another try may find the file.
  loaded.catch(() => (loaded = undefined));
  return loaded;
}

const ENDED: State = { type: "state", in_turn: false, line: 0, messages: [], open_calls: [], waiting_events: [] };

/** One agent: what happens goes in, and `for await` gives what it wants. */
export class Kernel {
  readonly #core: Core;
  readonly #shared: Shared | undefined;
  readonly #onNotice: (one: Notice) => void;
  /** Those that somebody has to be told of when nobody needs them any more. */
  readonly #open = new Map<number, Work>();
  readonly #turns = new Map<string, { over: Turn; settle: (how: TurnEnd | "dropped") => void }>();
  readonly #tagOf = new WeakMap<Turn, string>();
  readonly #timers = new Set<ReturnType<typeof setTimeout>>();
  #again: ReturnType<typeof setTimeout> | undefined;
  readonly #wants: (Work | TurnOver)[] = [];
  /** What somebody has got since the kernel was last told of anything. */
  #taken: Said[] = [];
  readonly #left: Act[] = [];
  #drains = false;
  #isOver = false;
  #isReleased = false;
  #lastTag = 0;
  #readers: (() => void)[] = [];
  #isQuiet = true;
  #waitForQuiet: (() => void)[] = [];
  #commitError: unknown;
  /** What there was to see since the last step. */
  #seen: State | undefined;

  private constructor(core: Core, shared: Shared | undefined, { rerun, on_notice, start = true }: KernelOptions) {
    this.#core = core;
    this.#shared = shared;
    this.#onNotice = on_notice ?? (() => {});
    const again = core.resumePoint.open_calls.filter((one) => rerun?.(one.run)).map((one) => one.row);
    this.#do(start ? core.start({ rerun: again }) : core.step());
  }

  /** Go on where `name` stands in the storage, or begin. */
  static async open(options: KernelOptions = {}): Promise<Kernel> {
    const { storage, name, rerun, on_notice, start, karyo, ...rest } = options;
    const given = karyo ?? (await loadOnce());
    if (storage === undefined) return new Kernel(given.open({ ...rest, loop: true }), undefined, options);
    const shared = Shared.of(storage);
    const core = await shared.open(given, { ...rest, loop: true, name: name ?? "agent" });
    return new Kernel(core, shared, options);
  }

  // What is there.

  #look(): State {
    if (this.#seen === undefined) this.#seen = this.#isReleased ? ENDED : this.#core.look();
    return this.#seen;
  }

  /** The conversation as it stands now. */
  get line(): readonly Message[] {
    return this.#look().messages;
  }

  /** The number of the line in use, for `switch`. */
  get lineNumber(): number {
    return this.#look().line;
  }

  /** Whether a turn runs. Without one, calls may still run: see `openCalls`. */
  get inTurn(): boolean {
    return this.#look().in_turn;
  }

  /** The calls that run or wait. */
  get openCalls(): readonly { call: number; id: string; name: string }[] {
    return this.#look().open_calls;
  }

  /** What no turn has taken yet, as `put` gave it back. */
  get waitingEvents(): Turn[] {
    return this.#look().waiting_events.flatMap((tag) => this.#turns.get(tag)?.over ?? []);
  }

  /** Why the session is not kept, when the last try failed. */
  get commitError(): unknown {
    return this.#commitError;
  }

  /** Whether it was closed or killed. */
  get isOver(): boolean {
    return this.#isOver;
  }

  // What happens.

  /** Something came in. Resolves with how its turn ended. */
  put(content: Content, { signal, ...how }: PutOptions = {}): Turn {
    const [tag, over] = this.#turn();
    this.step({ type: "event", content, tag, ...how });
    if (signal === undefined) return over;
    const drop = () => this.step({ type: "drop_event", tag, stop_turn: true });
    if (signal.aborted) drop();
    else {
      signal.addEventListener("abort", drop, { once: true });
      void over.then(() => signal.removeEventListener("abort", drop));
    }
    return over;
  }

  /** End the turn, or only this call. */
  stop(call?: number): void {
    this.step(call === undefined ? { type: "stop_turn" } : { type: "stop_call", call });
  }

  /** Take back what `put` gave back, if no turn has it. `stop`: else stop that turn. */
  drop(turn: Turn, { stop = false } = {}): void {
    this.step(...this._tags([turn]).map((tag) => ({ type: "drop_event", tag, stop_turn: stop }) as const));
  }

  /** The turn waits for these calls no longer, by their numbers; without any, for none. */
  toBackground(...calls: number[]): void {
    const all = calls.length > 0 ? calls : this.openCalls.map((one) => one.call);
    this.step(...all.map((call) => ({ type: "move_to_background", call }) as const));
  }

  /**
   * Go on with another line, made of parts of the present one, `[from, to]` or `[from]`, and new
   * messages. With `content` that is said there at once, before everything that waits, and what
   * comes back resolves with how that turn ended. `ask_again`: its end is answered once more.
   * `keep_turn`: the running turn goes on. `line`: the `lineNumber` that is meant; when it was
   * left meanwhile nothing happens.
   */
  switch(pieces: Piece[], how: { content: Content; sender?: string; line?: number; keep_turn?: boolean }): Turn;
  switch(pieces: Piece[], how?: { ask_again?: boolean; line?: number; keep_turn?: boolean }): undefined;
  switch(pieces: Piece[], how: { content?: Content; sender?: string; ask_again?: boolean; line?: number; keep_turn?: boolean } = {}): Turn | undefined {
    const { content, sender, ask_again = false, ...rest } = how;
    const change: Input = { type: "switch_line", pieces, ...rest };
    if (content === undefined) {
      this.step(change, ...(ask_again ? [{ type: "ask_again" } as const] : []));
      return undefined;
    }
    const [tag, over] = this.#turn();
    this.step(change, { type: "event", content, sender, tag, first: true });
    return over;
  }

  /** Put a message behind the line while no turn runs, such as a system prompt. */
  add(role: Message["role"], content: Content): void {
    this.switch([[0], { role, content }]);
  }

  /** Try now to keep what the storage has refused. */
  commitAgain(): void {
    this._say({ type: "commit_again" });
  }

  /** Go on although some rows are not kept. They are with the next commit. */
  skipCommit(): void {
    this._say({ type: "skip_commit" });
  }

  /** Anything else that happened, all of it in one moment. */
  step(...inputs: Input[]): void {
    this._say(...inputs);
  }

  /** Wait until nothing runs any more: no turn, and no call in the background. */
  allDone(): Promise<void> {
    return this.#isQuiet || this.#isOver ? Promise.resolve() : new Promise((resolve) => this.#waitForQuiet.push(resolve));
  }

  /**
   * End everything that runs, write it down, and free the name for another kernel. Rejects when
   * the storage refuses; then call it again to try once more. `patience`: how many milliseconds it waits for work that does not end.
   */
  async close(patience = 5000): Promise<void> {
    this.step({ type: "close", stop: true });
    let timer: ReturnType<typeof setTimeout> | undefined;
    await Promise.race([this.allDone(), new Promise<void>((resolve) => (timer = setTimeout(resolve, patience)))]);
    clearTimeout(timer);
    this.#end();
    if (this.#isReleased) return;
    await this.#shared?.save(this.#core);
    await this.#release();
  }

  /** Leave everything as it is, as the end of the program would. */
  kill(): void {
    this.#end();
    // What is being written goes on.
    void this.#release().catch(() => {});
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }

  #end(): void {
    if (this.#isOver) return;
    this.#isOver = true;
    clearTimeout(this.#again);
    this.#timers.forEach(clearTimeout);
    this.#timers.clear();
    for (const work of this.#open.values()) work._cancel();
    this.#open.clear();
    for (const { settle } of this.#turns.values()) settle("suspended");
    this.#turns.clear();
    this.#waitForQuiet.splice(0).forEach((resolve) => resolve());
    this.#readers.splice(0).forEach((read) => read());
  }

  async #release(): Promise<void> {
    if (this.#isReleased) return;
    try {
      this.#look();
    } catch {
      // It has broken: there is nothing to see any more, and the storage is free all the same.
    }
    this.#isReleased = true;
    if (this.#shared === undefined) this.#core.free();
    else await this.#shared.leave(this.#core);
  }

  // What it wants.

  [Symbol.asyncIterator](): AsyncIterator<KernelWant> {
    return { next: () => this.#next() };
  }

  async #next(): Promise<IteratorResult<KernelWant>> {
    while (!this.#isOver) {
      const want = this.#wants.shift();
      if (want === undefined) await new Promise<void>((resolve) => this.#readers.push(resolve));
      else if (!(want instanceof Work)) return { value: want, done: false };
      else if (!want._isCancelled) {
        this.#taken.push({ type: "taken", want: this.#numbers.get(want)! });
        return { value: want as KernelWant, done: false };
      }
    }
    return { value: undefined, done: true };
  }

  readonly #numbers = new WeakMap<Work, number>();

  // Inside.

  #turn(): [tag: string, over: Turn] {
    const tag = String(++this.#lastTag);
    if (this.#isOver) return [tag, Promise.resolve("suspended")];
    let settle!: (how: TurnEnd | "dropped") => void;
    const over: Turn = new Promise((resolve) => (settle = resolve));
    this.#turns.set(tag, { over, settle });
    this.#tagOf.set(over, tag);
    return [tag, over];
  }

  /** @internal */
  _tags(turns: Turn[]): string[] {
    return turns.flatMap((one) => this.#tagOf.get(one) ?? []);
  }

  /** @internal */
  _tagged<T extends { tag?: string }>({ tag, ...event }: T): Tagged<T> {
    const over = tag === undefined ? undefined : this.#turns.get(tag)?.over;
    return (over === undefined ? event : { ...event, tag: over }) as Tagged<T>;
  }

  /** @internal */
  _say(...said: Said[]): void {
    if (this.#isOver) return;
    const taken = this.#taken;
    this.#taken = [];
    let acts: Act[];
    try {
      acts = this.#core.step(...taken, ...said);
    } catch (fault) {
      if (!(fault instanceof Misuse)) {
        this.#taken = [...taken, ...this.#taken];
        throw fault;
      }
      // What stood before something that does not fit holds.
      this.#do(fault.wants);
      throw new Misuse(fault.message, [], fault.at === undefined ? undefined : fault.at - taken.length);
    }
    this.#do(acts);
  }

  /** What a step wants comes behind what the steps before it wanted. */
  #do(acts: Act[]): void {
    this.#seen = undefined;
    this.#left.push(...acts);
    if (this.#drains) return;
    this.#drains = true;
    try {
      for (let one = this.#left.shift(); one !== undefined && !this.#isOver; one = this.#left.shift()) this.#carry(one);
    } finally {
      this.#drains = false;
    }
  }

  #give(want: Work | TurnOver, number?: number): void {
    if (want instanceof Work) {
      this.#open.set(number!, want);
      this.#numbers.set(want, number!);
    }
    this.#wants.push(want);
    this.#readers.splice(0).forEach((read) => read());
  }

  #carry(one: Act): void {
    switch (one.type) {
      case "ask_model":
        return this.#give(new AskModel(this, one), one.want);
      case "may_call":
        return this.#give(new MayCall(this, one), one.want);
      case "call_tool":
        return this.#give(new CallTool(this, one), one.want);
      case "choose_events":
        return this.#give(new ChooseEvents(this, one), one.want);
      case "compose_messages":
        return this.#give(new ComposeMessages(this, one), one.want);
      case "wrap_up_turn":
        return this.#give(new WrapUpTurn(this, one), one.want);
      case "wait_for_model":
        return this.#give(new WaitForModel(this, one), one.want);
      case "turn_over":
        return this.#give({ type: "turn_over", how: one.how });
      case "cancel":
        this.#open.get(one.want!)?._cancel();
        this.#open.delete(one.want!);
        return;
      case "commit_rows":
        clearTimeout(this.#again);
        return void this.#commit(one);
      case "commit_refused":
        if (one.timer !== undefined) {
          // This one keeps a program alive that has something to write.
          const { timer, after } = one;
          this.#again = setTimeout(() => this._say({ type: "woke", timer }), after);
        }
        return this.#onNotice({ type: "rows_not_committed", up_to: one.up_to, why: this.#commitError });
      case "wake":
        return this.#wake(one.timer, one.after);
      case "quiet":
        this.#isQuiet = one.is_quiet;
        if (one.is_quiet) this.#waitForQuiet.splice(0).forEach((resolve) => resolve());
        return;
      case "event_settled": {
        const turn = this.#turns.get(one.tag);
        this.#turns.delete(one.tag);
        turn?.settle(one.how);
        return this.#onNotice({ type: "event_settled", tag: turn?.over, how: one.how });
      }
      case "turn_began":
      case "call_waits":
      case "call_in_background":
      case "line_switched":
        return this.#onNotice(one);
    }
  }

  #wake(number: number, after: number): void {
    const timer = setTimeout(() => {
      this.#timers.delete(timer);
      this._say({ type: "woke", timer: number });
    }, after);
    (timer as { unref?(): void }).unref?.();
    this.#timers.add(timer);
  }

  async #commit(one: Of<"commit_rows">): Promise<void> {
    await this.#shared!.write(one.rows, (refused) => {
      if (this.#isOver) return;
      if (refused === undefined) {
        this.#commitError = undefined;
        return this._say({ type: "rows_committed", up_to: one.up_to });
      }
      if (this.#commitError === undefined) console.warn("karyo: the session cannot be written:", told(refused.why));
      this.#commitError = refused.why;
      this._say({ type: "rows_not_committed", up_to: one.up_to });
    });
  }
}
