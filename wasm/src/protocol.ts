/**
 * What goes in and what comes out. Every field: https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md
 * What a host has to do: https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md
 */
import type { Content } from "./pack.ts";

export type TurnEnd = "ok" | "stopped" | "failed" | "refused" | "suspended";
export type EventKind = "person" | "drive" | "startup" | "other";

/** A call as the model wrote it. `id` is empty for one that it wrote into its text. */
export class ToolCall {
  id: string;
  name: string;
  args: Content;
  extra?: Content;

  constructor(id: string, name: string, args: Content = null, extra?: Content) {
    this.id = id;
    this.name = name;
    this.args = args;
    if (extra !== undefined) this.extra = extra;
  }
}

/** How a call runs. `after`: the ids of earlier calls of the answer that it waits for. */
export type Run = { name: string; args: Content; ordered?: boolean; background?: boolean; notify?: boolean; after?: string[] };

/** What a run does not say is as the model wrote it: `{ run: {} }` is a plain yes. */
export type Decision = { run: Partial<Run> } | { refuse: Content };

/** How a call ended. */
export type CallEnd = "ok" | "error" | "refused" | "stopped" | "ignored_stop" | "lost";

/**
 * One message. The end of a call in the background comes with the role `user` too, for that is
 * what the services take: it has a `sender`, a `call_id` and `how`, and the user's have none.
 */
export type Message = {
  role: "system" | "user" | "assistant" | "tool";
  content?: Content;
  /** Instead of `content`: each part with the number of calls before it. */
  blocks?: [number, Content][];
  calls?: ToolCall[];
  call_rows?: number[];
  /** With the role `tool`: the call that it answers. */
  tool_call_id?: string;
  source_rows?: number[];
  /** Who says it, when it has the role `user` and is not the user's: the sender of its event, or the name of a call that has ended in the background. */
  sender?: string;
  /** How the call ended that it tells of, as its answer or later from the background. A service that wants to know of a failure hears of it with `one.how === "error"`. */
  how?: CallEnd;
  /** The id of the call that has ended in the background, when it tells of that. */
  call_id?: string;
};

/** A part of the line in use, `[from, to]` or `[from]` up to its end, or a new message. */
export type Piece = [from: number, to?: number | null] | Message;

export type KeptRow = { no: number; name: string; bytes: Uint8Array };

export type Options = {
  /** `compose_messages` comes: you make the messages of the events. Without it each is one, with its sender in front. */
  compose?: boolean;
  /** `wrap_up_turn` comes before a turn ends. */
  wrap_up?: boolean;
  /** `wait_for_model` comes when a request failed that may pass, and you say when the wait is over. Without it, and without `retry`, the turn fails. */
  wait?: boolean;
  /** `choose_events` comes: you say which events a turn takes in, and when. Without it a turn takes all that may join it. */
  choose?: boolean;
  /** True: when a person speaks, the running calls go on in the background and the words are read at once. False: the words wait for the calls. */
  background_on_message?: boolean;
  /** True: when a person speaks, a wait for the model ends and it is asked again. */
  retry_on_message?: boolean;
  /** What the model reads of a call that goes on in the background. */
  background_text?: Content;
  /** What the model reads of a call that was stopped before it began. */
  stopped_text?: Content;
  /** With `loop`: of one that was stopped while it ran and said nothing itself. */
  halfway_text?: Content;
  /** Of one that ran when the program ended. */
  lost_text?: Content;
  /** The rows of a session; an empty list begins one. */
  rows?: KeptRow[];
  name?: string;
  /** Numbers may be missing between the rows, and nothing was lost all the same. */
  gaps?: boolean;
  /** The loop of a program: acts come out instead of wants. See https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md#the-loop */
  loop?: boolean;
  /** With `loop`: after a refused commit go on without. */
  skip_commits?: boolean;
  /** With `loop`: ask the model again when it does not answer and that may pass. */
  retry?: boolean | Retry;
};

/**
 * When the model is asked again, in milliseconds: after `first`, then after twice as long each
 * time, up to `longest`. When it has waited for `in_all` without an answer the turn fails. What
 * is not said is 1 s, 60 s and ten minutes.
 */
export type Retry = { first?: number; longest?: number; in_all?: number };

export type Input =
  | { type: "event"; content: Content; sender?: string; tag?: string; kind?: EventKind; own_turn?: boolean; first?: boolean; wakes?: boolean }
  | { type: "ask_again" }
  | { type: "wake_for" | "dont_wake_for"; tags: string[] }
  | { type: "drop_event"; tag: string; stop_turn?: boolean }
  | { type: "model_said"; request: number; content: Content }
  | { type: "model_called"; request: number; tool_call: ToolCall; decision?: Decision }
  | { type: "model_done"; request: number; instead?: Content; ask_again?: boolean }
  | { type: "model_failed"; request: number; temporary?: boolean; instead?: Content; forget?: boolean }
  | { type: "model_not_asked"; request: number; how?: "ok" | "refused" | "failed" | "suspended" }
  | { type: "call_decided"; question: number; decision: Decision }
  | { type: "tool_result"; call: number; content: Content; how?: "ok" | "error" | "stopped" | "ignored_stop" }
  /** `also`: the tags of events that came meanwhile and that the messages hold too. */
  | { type: "messages_composed"; ticket: number; messages: Content[]; background_texts?: Content[]; also?: string[]; drop_events?: boolean; ask_anyway?: boolean }
  | { type: "events_chosen"; ticket: number; events?: number[] }
  | { type: "turn_wrapped_up"; ticket: number }
  | { type: "rows_committed" | "rows_not_committed"; up_to: number }
  | { type: "commit_again" }
  | { type: "skip_commit" }
  | { type: "wait_over"; request: number; why?: "time" | "person" | "new_model" | "gave_up" }
  | { type: "stop_turn"; for_event?: string; for_waiting?: boolean; not_needed?: boolean }
  | { type: "stop_call" | "move_to_background" | "unblock_behind"; call: number }
  | { type: "stop_all" }
  | { type: "switch_line"; pieces: Piece[]; line?: number; keep_turn?: boolean }
  | { type: "hold_events"; let_waiting_join?: boolean }
  | { type: "release_events" }
  | { type: "pause_turns" }
  | { type: "resume_turns" }
  | { type: "close"; stop?: boolean };

/** An event as a turn takes it. `how`: it is the end of a call, whose name is the sender. */
export type TurnEvent = { content: Content; sender: string; tag?: string; call?: number; how?: CallEnd };
export type WaitingEvent = TurnEvent & { event: number; kind: EventKind; when: "shared" | "own_turn" | "no_wake" };

export type Want =
  | { type: "ask_model"; request: number; new_input: boolean; half_answer: boolean; line: number; messages: Message[] }
  | { type: "may_call"; question: number; tool_call: ToolCall }
  | { type: "call_tool"; call: number; id: string; run: Required<Omit<Run, "after">> & { after?: string[] } }
  | { type: "cancel"; request?: number; call?: number; wait?: number; question?: number }
  | { type: "compose_messages"; ticket: number; events: TurnEvent[]; now_in_background: number[]; cut_requests: Content[]; busy: boolean }
  | { type: "choose_events"; ticket: number; at: "idle" | "running" | "calls" | "end"; events: WaitingEvent[] }
  | { type: "commit_rows"; up_to: number; rows: KeptRow[] }
  | { type: "wrap_up_turn"; ticket: number; how: TurnEnd; background: number[] }
  | { type: "wait_for_model"; request: number }
  | { type: "turn_began" }
  | { type: "call_waits"; call: number; behind: number }
  | { type: "call_in_background"; call: number; still_blocks: boolean }
  | { type: "turn_over"; how: TurnEnd }
  | { type: "event_settled"; tag: string; how: TurnEnd | "dropped" }
  | { type: "line_switched"; line: number }
  /** What the model has said in this request was taken back, as before the request is made again. It stands nowhere any more: a screen that shows it takes it away. */
  | { type: "answer_taken_back"; request: number };

/** What a program with the option `loop` says besides. */
export type Said =
  | Input
  | { type: "answer"; want: number; input: Input; why?: string }
  | { type: "taken"; want: number }
  | { type: "started"; want: number; patience?: number }
  | { type: "ended"; want: number; how?: "ok" | "error" | "stopped"; content?: Content; temporary?: boolean }
  | { type: "woke"; timer: number }
  | { type: "save" };

/** What a core with the option `loop` has a program do. A want that needs an answer has a number, `want`. */
export type Act =
  | (Want & { want?: number })
  | { type: "turn_over"; how: TurnEnd; why?: string }
  /** `timer`: it is asked again after so long. */
  | { type: "request_failed"; why: string; timer?: number; after?: number }
  | { type: "commit_refused"; up_to: number; timer?: number; after?: number }
  | { type: "wake"; timer: number; after: number }
  | { type: "quiet"; is_quiet: boolean };

export type ResumePoint = {
  type: "resume_point";
  in_turn: boolean;
  line: number;
  messages: Message[];
  open_calls: { row: number; name: string; run: Run; background: boolean }[];
  unread_events: { row: number; content: Content; sender: string; kind: EventKind; when: string; how?: string }[];
};

/** `rerun`: the rows of open calls that are to run again. `tags`: names for unread events. */
export type Start = { rerun?: number[]; tags?: [row: number, tag: string][] };

export type State = {
  type: "state";
  in_turn: boolean;
  line: number;
  messages: Message[];
  /** `stops`: it was told to stop and has not ended. */
  open_calls: { call: number; id: string; name: string; stops?: boolean }[];
  waiting_events: string[];
};
