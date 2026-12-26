/** The kernel with its loop: `for await (const want of kernel)` gives what it wants, one after the other. */
import { load, Misuse } from "./index.ts";
import type { Core, Karyo } from "./index.ts";
import { ToolCall } from "./protocol.ts";
import type { Content } from "./pack.ts";
import type { Act, EventKind, Input, Message, Options, Piece, Run, Said, Retry, State, TurnEnd, TurnEvent, WaitingEvent } from "./protocol.ts";
import { Shared } from "./storage.ts";
import type { Storage } from "./storage.ts";

type Of<T extends Act["type"]> = Extract<Act, { type: T }>;

/** How the turn of something that was put ends: `dropped` when it was taken back before, `suspended` when the kernel was closed before. */
export type Turn = Promise<TurnEnd | "dropped">;

/**
 * Throw it when the model does not answer and that may pass: with the option `retry` the kernel
 * asks again then. Without it the kernel sees for itself that it may: a line that `fetch` has lost, a time that ran out, and whatever has a `status` of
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

/** A fault in words, with what caused it, a `Response` too. */
function told(fault: unknown, depth = 0): string {
  const { status, statusText, url, cause } = (fault ?? {}) as { [field: string]: unknown };
  if (typeof status === "number" && typeof url === "string") return `${url} answers ${status} ${statusText ?? ""}`.trim();
  return cause === undefined || cause === null || depth > 4 ? String(fault) : `${String(fault)}: ${told(cause, depth + 1)}`;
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
      (fault) => this.#ends(this.#isCancelled && this.#isAbort(fault) ? "stopped" : "error", fault),
    );
  }

  /** Whether it says no more than that it was aborted. */
  #isAbort(fault: unknown): boolean {
    return fault === this.signal.reason || (fault as { name?: unknown } | null | undefined)?.name === "AbortError";
  }

  #ends(how: "ok" | "error" | "stopped", brought: unknown): void {
    const wasOpen = this._isOpen;
    const end = { type: "ended", want: this.#want, how } as const;
    if (how === "error") this._blames(brought);
    if (how === "ok") kept(brought as Content, (content) => this._kernel._say({ ...end, content }));
    else this._kernel._say({ ...end, content: told(brought), temporary: isTemporary(brought) });
    this.#isOpen = false;
    if (wasOpen && how === "error" && this._what !== undefined) this._kernel._workFailed(this._what, brought);
  }

  /** @internal */
  _stops(): void {
    if (this.#isOpen) this.#ends("stopped", undefined);
  }

  /** What becomes of the result of the work before it counts. */
  protected async _take(_result: unknown): Promise<unknown> {
    return undefined;
  }

  /** What it is about, for one who hears that the work for it has failed. Undefined for a request, whose failure is told by itself. */
  protected get _what(): string | undefined {
    return undefined;
  }

  /** What a request failed of, or why it is not made. */
  protected _blames(_fault: unknown): void {}

  /** `why`: what a request failed of, or why it is not made. */
  protected _answer(input: Input, why?: unknown): void {
    if (why !== undefined) this._blames(why);
    this._kernel._say({ type: "answer", want: this.#want, input, why: why === undefined ? undefined : told(why) });
    this.#isOpen = false;
  }

  /** @internal */
  _cancel(): void {
    this.#isCancelled = true;
    this.#abort?.abort();
  }

  /** Whether somebody still waits for its answer. */
  protected get _isOpen(): boolean {
    return this.#isOpen && !this.#isCancelled && !this._kernel.isOver;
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
 * `half_answer`: the last message is half an answer that is to go on. With the option `retry`
 * there is none: half an answer is taken back, and the request made again as it was.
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

  protected override _blames(fault: unknown): void {
    if (this._isOpen) this._kernel._fault = fault;
  }

  /** The next piece: a text, or a `ToolCall`, about which `may_call` asks then. */
  answer(piece: Content | ToolCall): void {
    const request = this.#request;
    if (piece instanceof ToolCall) this._kernel.step({ type: "model_called", request, tool_call: { ...piece } });
    else this._kernel.step({ type: "model_said", request, content: piece });
  }

  /**
   * Take every piece, and then say `end`. What `start` gets back from its work it takes by itself,
   * and the end too. A fault of `pieces` comes out of here for you to catch; one that you let pass
   * within `start` ends the request, and `turn_over` says why.
   */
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

  /** The request failed. `temporary`: it may pass, and with the option `retry` it is made again; without it `why` says so. `instead` replaces its words. */
  fail(why: unknown, { temporary = isTemporary(why), instead }: { temporary?: boolean; instead?: Content } = {}): void {
    this._answer({ type: "model_failed", request: this.#request, temporary, instead }, why);
  }

  /** The model is not asked and the turn ends. `suspend`: it goes on in a later one. */
  refuse({ why, suspend = false }: { why?: unknown; suspend?: boolean } = {}): void {
    this._answer({ type: "model_not_asked", request: this.#request, how: suspend ? "suspended" : "refused" }, why);
  }

  /** The model is not asked, for nothing is left to do: the turn ends as `ok`. */
  skip(): void {
    this._answer({ type: "model_not_asked", request: this.#request, how: "ok" });
  }
}

/**
 * The model wants to call `name`: may it, and how? Until this is decided the answer of the model
 * is not over: what it wrote behind the call waits, and so does whatever is put meanwhile. Whoever
 * wants to talk on while a person thinks lets the call `run()` at once and asks that person inside the tool.
 */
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

  protected override get _what(): string {
    return `the decision about the tool ${this.name}`;
  }
}

/** A function for each name. It gets the arguments that the model wrote, and a `signal` that is aborted when nobody needs it any more. */
export type Tools = { [name: string]: (args: any, signal: AbortSignal) => unknown };

/** Run this: `start(tools)` does, with a function for each name. */
export class CallTool extends Work {
  readonly type = "call_tool";
  /** Its number while this program runs. A program that goes on with it later has another one. */
  readonly call: number;
  /** What the model calls it. This one stays. */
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

  /**
   * Have `work` do it: a function that gets the `signal`, or an object of all tools. Of that the
   * one with this `name` gets `args`. All of it happens inside the work: the model reads of a name
   * that is not there and of whatever the tool throws, and may try once more.
   *
   * What a tool returns or throws after its `signal` was aborted is how far it came, and `how` is
   * `stopped`; an `AbortError` says nothing. `patience` is as for the other wants.
   */
  override start(work: Tools | ((signal: AbortSignal) => unknown), how: { patience?: number } = {}): void {
    super.start(typeof work === "function" ? work : (signal) => this.#from(work, signal), how);
  }

  #from(tools: Tools, signal: AbortSignal): unknown {
    // "constructor" is a name that every object has.
    if (Object.hasOwn(tools, this.name)) return tools[this.name]!(this.args, signal);
    throw new Error(`there is no tool ${JSON.stringify(this.name)}; there are: ${Object.keys(tools).join(", ") || "none"}`);
  }

  done(content: Content = null): void {
    this.#report(content, "ok");
  }

  fail(why: Content): void {
    this.#report(why, "error");
  }

  /** It was stopped, and `content` says how far it came; without one `halfway_text` does. */
  stopped(content?: Content): void {
    if (content === undefined) this._stops();
    else this.#report(content, "stopped");
  }

  #report(result: Content, how: "ok" | "error" | "stopped"): void {
    kept(result, (content = null) => this._answer({ type: "tool_result", call: this.call, content, how }));
  }

  protected override async _take(result: unknown): Promise<unknown> {
    return result;
  }

  protected override get _what(): string {
    return `the tool ${this.name}`;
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

  protected override get _what(): string {
    return "the choice of events";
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

  protected override get _what(): string {
    return "the making of messages";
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

  protected override get _what(): string {
    return "the end of a turn";
  }
}

/** The service of the model does not answer, for a program that waits itself: with `wait`. When the work that it is started with ends, the model is asked again. `retry` does it for you. */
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

  protected override get _what(): string {
    return "the wait for the model";
  }
}

/** The turn has ended. `why`: what it failed of, or why the model was not asked. `fault`: what was thrown, or given as the reason. */
export type TurnOver = { type: "turn_over"; how: TurnEnd; why?: string; fault?: unknown };

/** A call that runs or waits. `call` is its number while this program runs, `id` what the model calls it, which stays. `stops`: it was told to stop and has not ended. */
export type OpenCall = { call: number; id: string; name: string; stops?: boolean };

/** Which call is meant: an `OpenCall`, a `CallTool`, its number, or the id that the model gave it. */
export type WhichCall = number | string | { call: number };

export type KernelWant = AskModel | MayCall | CallTool | TurnOver | ChooseEvents | ComposeMessages | WrapUpTurn | WaitForModel;

/** What may be shown besides. */
export type Notice =
  | { type: "turn_began" }
  | { type: "call_waits"; call: number; behind: number }
  | { type: "call_in_background"; call: number; still_blocks: boolean }
  | { type: "line_switched"; line: number }
  | { type: "event_settled"; tag: Turn | undefined; how: TurnEnd | "dropped" }
  /** The disk refuses. No call begins whose row is not kept, and it is tried again. */
  | { type: "rows_not_committed"; up_to: number; why: unknown }
  /** What the model has said in this request was taken back, as before the request is made again. It stands nowhere any more: a screen that shows it takes it away. */
  | { type: "answer_taken_back"; request: number }
  /**
   * A request to the model has failed, for its service or for a fault of the program: `fault` is what was thrown, or given as the reason.
   * `again`: it is made again after so many milliseconds; without it the turn fails, or `wait_for_model` comes.
   */
  | { type: "request_failed"; why: string; again?: number; fault?: unknown }
  /** The work that another want was started with has thrown `fault`. `what` says which one, such as `the tool look`, whose fault the model reads too. */
  | { type: "work_failed"; what: string; why: string; fault: unknown };

/** With `compose`, `wrap_up`, `wait` or `choose` the wants of these names come too. */
export type KernelOptions = Omit<Options, "rows" | "gaps" | "loop"> & {
  /** Where the conversation is kept; kernels with the same one share a session, each under its own `name`. Without one nothing is kept. */
  storage?: Storage;
  /** Whether a call without a result is called again after a restart, such as a question to the user. The model hears that the others were lost. */
  rerun?: (run: Run) => boolean;
  /** What may be shown besides. Without it what has failed is written to the console: a request, a tool, the storage. */
  on_notice?: (one: Notice) => void;
  /**
   * Ask the model again when it does not answer and that may pass, such as after a dropped
   * connection. `true` waits 1 s, 2 s, 4 s and so on, for ten minutes; a word of the user ends the
   * wait at once, and so does `stop`. Without it the turn fails. `wait` is for a program that
   * waits itself: then `wait_for_model` comes.
   */
  retry?: boolean | Retry;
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

/** Without somebody who listens. */
function warn(one: Notice): void {
  if (one.type === "rows_not_committed") console.warn("karyo: the session cannot be written:", told(one.why));
  if (one.type === "work_failed") console.warn(`karyo: ${one.what} failed:`, one.fault);
  if (one.type !== "request_failed") return;
  const again = one.again === undefined ? "" : `; it is made again in ${one.again / 1000} s`;
  const isPlain = one.fault === undefined || typeof one.fault === "string" || isTemporary(one.fault);
  console.warn(`karyo: the request failed: ${one.why}${again}`, ...(isPlain ? [] : [one.fault]));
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
  /** Until something is written again, or the model asked again. These keep the program alive. */
  readonly #again: { commit?: ReturnType<typeof setTimeout>; model?: ReturnType<typeof setTimeout> } = {};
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
  /** What the last request failed of. @internal */
  _fault: unknown;
  /** What there was to see since the last step. */
  #seen: State | undefined;

  private constructor(core: Core, shared: Shared | undefined, { rerun, on_notice, start = true }: KernelOptions) {
    this.#core = core;
    this.#shared = shared;
    this.#onNotice = on_notice ?? warn;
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

  /** What the model has said last. Undefined when something else stands at the end, such as the user's own message after a failure. Of several parts those that are texts. */
  get lastAnswer(): Content | undefined {
    const last = this.line.at(-1);
    if (last?.role !== "assistant") return undefined;
    if (last.blocks === undefined) return last.content;
    const texts = last.blocks.map(([, content]) => content).filter((one) => typeof one === "string");
    return texts.length > 0 ? texts.join("") : undefined;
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
  get openCalls(): readonly OpenCall[] {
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

  /** Something came in. Resolves with how its turn ended, as soon as it is over, perhaps before the loop has come to its `turn_over`. */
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

  /**
   * End the turn, but not its calls in the background, which `stopAll` ends too; or end only `call`.
   *
   * Every call moves to the background when the user speaks while it runs. Those that go on come
   * back, and each can be given to `stop`. `call` is such an `OpenCall`, a `CallTool`, its number,
   * or the id that the model gave it and that a message has as `call_id`. One that is over needs nothing.
   */
  stop(call?: WhichCall): readonly OpenCall[] {
    this.step(...(call === undefined ? [{ type: "stop_turn" } as const] : this.#meant(call).map((no) => ({ type: "stop_call", call: no }) as const)));
    return this.openCalls.filter((one) => !one.stops);
  }

  /** End the turn and every call. The model reads of their ends with the next message and is not asked because of them. What was put and no turn has taken waits on. */
  stopAll(): void {
    this.step({ type: "stop_all" });
  }

  /** Take back what `put` gave back, if no turn has it. `stop`: else stop that turn. */
  drop(turn: Turn, { stop = false } = {}): void {
    this.step(...this._tags([turn]).map((tag) => ({ type: "drop_event", tag, stop_turn: stop }) as const));
  }

  /** The turn waits for these calls no longer, each as `stop` takes it; without any, for none. */
  toBackground(...calls: WhichCall[]): void {
    const all = (calls.length > 0 ? calls : this.openCalls).flatMap((one) => this.#meant(one));
    this.step(...all.map((call) => ({ type: "move_to_background", call }) as const));
  }

  /** The numbers of the open calls that are meant. */
  #meant(call: WhichCall): number[] {
    const number = typeof call === "object" ? call.call : call;
    return this.openCalls.filter((one) => (typeof number === "string" ? one.id : one.call) === number).map((one) => one.call);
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
    this.#timers.forEach(clearTimeout);
    this.#timers.clear();
    clearTimeout(this.#again.commit);
    clearTimeout(this.#again.model);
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
  _workFailed(what: string, fault: unknown): void {
    if (!this.#isOver) this.#onNotice({ type: "work_failed", what, why: told(fault), fault });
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
        clearTimeout(this.#again.model);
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
        clearTimeout(this.#again.model);
        this.#give("why" in one && this._fault !== undefined ? { ...one, fault: this._fault } : one);
        this._fault = undefined;
        return;
      case "cancel":
        this.#open.get(one.want!)?._cancel();
        this.#open.delete(one.want!);
        return;
      case "commit_rows":
        clearTimeout(this.#again.commit);
        return void this.#commit(one);
      case "commit_refused":
        if (one.timer !== undefined) this.#again.commit = this.#wake(one.timer, one.after!);
        return this.#onNotice({ type: "rows_not_committed", up_to: one.up_to, why: this.#commitError });
      case "request_failed":
        if (one.timer !== undefined) this.#again.model = this.#wake(one.timer, one.after!);
        return this.#onNotice({ type: "request_failed", why: one.why, again: one.after, fault: this._fault });
      case "wake":
        // Only a tool that does not stop: no reason to keep the program.
        (this.#wake(one.timer, one.after) as { unref?(): void }).unref?.();
        return;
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
      case "answer_taken_back":
        return this.#onNotice(one);
    }
  }

  #wake(number: number, after: number): ReturnType<typeof setTimeout> {
    const timer = setTimeout(() => {
      this.#timers.delete(timer);
      this._say({ type: "woke", timer: number });
    }, after);
    this.#timers.add(timer);
    return timer;
  }

  async #commit(one: Of<"commit_rows">): Promise<void> {
    await this.#shared!.write(one.rows, (refused) => {
      if (this.#isOver) return;
      if (refused === undefined) {
        this.#commitError = undefined;
        return this._say({ type: "rows_committed", up_to: one.up_to });
      }
      this.#commitError = refused.why;
      this._say({ type: "rows_not_committed", up_to: one.up_to });
    });
  }
}
