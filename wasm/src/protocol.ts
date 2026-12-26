/** What goes in and what comes out. docs/format.md says it in full, docs/host.md what to do. */
import type { Content } from "./pack.ts";

export type TurnEnd = "ok" | "stopped" | "failed" | "refused" | "suspended";
export type EventKind = "person" | "drive" | "startup" | "other";

/** A call as the model wrote it. `id` is empty for one that it wrote into its text. */
export type ToolCall = { id: string; name: string; args: Content; extra?: Content };

/** How a call runs. `after`: the ids of earlier calls of the answer that it waits for. */
export type Run = { name: string; args: Content; ordered?: boolean; background?: boolean; notify?: boolean; after?: string[] };

/** What a run does not say is as the model wrote it: `{ run: {} }` is a plain yes. */
export type Decision = { run: Partial<Run> } | { refuse: Content };

export type Message = {
  role: "system" | "user" | "assistant" | "tool";
  content?: Content;
  /** Instead of `content`: each part with the number of calls before it. */
  blocks?: [number, Content][];
  calls?: ToolCall[];
  call_rows?: number[];
  tool_call_id?: string;
  source_rows?: number[];
};

/** A part of the line in use, `[from, to]` or `[from]` up to its end, or a new message. */
export type Piece = [from: number, to?: number | null] | Message;

export type KeptRow = { no: number; name: string; bytes: Uint8Array };

export type Options = {
  compose?: boolean;
  wrap_up?: boolean;
  wait?: boolean;
  choose?: boolean;
  background_on_message?: boolean;
  retry_on_message?: boolean;
  background_text?: Content;
  stopped_text?: Content;
  lost_text?: Content;
  /** The rows of a session; an empty list begins one. */
  rows?: KeptRow[];
  name?: string;
};

export type Input =
  | { type: "event"; content: Content; sender?: string; tag?: string; kind?: EventKind; own_turn?: boolean; first?: boolean; wakes?: boolean }
  | { type: "ask_again" }
  | { type: "wake_for" | "dont_wake_for"; tags: string[] }
  | { type: "drop_event"; tag: string; stop_turn?: boolean }
  | { type: "model_said"; request: number; content: Content }
  | { type: "model_called"; request: number; tool_call: ToolCall; decision?: Decision }
  | { type: "model_done"; request: number; instead?: Content; ask_again?: boolean }
  | { type: "model_failed"; request: number; temporary?: boolean; instead?: Content }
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
  | { type: "switch_line"; pieces: Piece[]; line?: number; keep_turn?: boolean }
  | { type: "hold_events"; let_waiting_join?: boolean }
  | { type: "release_events" }
  | { type: "pause_turns" }
  | { type: "resume_turns" }
  | { type: "close"; stop?: boolean };

/** An event as a turn takes it. `how`: it is the end of a call, whose name is the sender. */
export type TurnEvent = { content: Content; sender: string; tag?: string; call?: number; how?: string };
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
  | { type: "line_switched"; line: number };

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
  open_calls: { call: number; id: string; name: string }[];
  waiting_events: string[];
};
