/**
 * Five moments, each with the home-made loop and with Karyo: node cases.ts CASE home|karyo [begin|again]
 *
 * Prints what happened as JSON, the same as cases.py. What stands under `//: CASE` is shown on the page.
 */
import { setTimeout as sleep } from "node:timers/promises";
import { load } from "@kohaku-lab/karyo";
import type { Message, ToolCall } from "@kohaku-lab/karyo";
import { turn } from "./homemade.mts";
import type { Model, Said } from "./homemade.mts";
import { Host } from "./host.mts";
import { keep, kept } from "./kept.mts";

type Answer = (string | ToolCall)[];
type Row = [who: string, text: string];

const log: Row[] = [];
const told = (who: string, text: string) => void log.push([who, text]);
const karyo = await load();

function homeModel(...answers: Answer[]): Model {
  return async () => {
    const answer = answers.shift()!;
    const content = answer
      .filter((piece) => typeof piece === "string")
      .join("");
    if (content) told("model", content);
    return {
      role: "assistant",
      content,
      calls: answer.filter((piece) => typeof piece !== "string"),
    };
  };
}

/** The model of a case: these answers, one after the other. */
function says(...answers: Answer[]) {
  return async function* () {
    for (const piece of answers.shift()!) {
      if (typeof piece === "string") told("model", piece);
      yield piece;
    }
  };
}

/** A conversation as rows of who and what. */
function rows(messages: (Message | Said)[]): Row[] {
  const who: Record<string, string> = {
    user: "you",
    assistant: "model",
    tool: "tool",
  };
  return messages.map(({ role, content, calls = [] }) => [
    who[role]!,
    [content, ...calls.map((call) => `[wants ${call.name}]`)]
      .filter(Boolean)
      .join(" "),
  ]);
}

const FERN: ToolCall = { id: "a", name: "water", args: { it: "fern" } };
const DIG: ToolCall = { id: "a", name: "dig", args: {} };

const CASES = {
  async say(which: string) {
    async function water({ it }: { it: string }) {
      told("tool", `water(${it}) begins`);
      await sleep(400);
      told("tool", `water(${it}) is done`);
      return `The ${it} has a litre.`;
    }
    told("you", "Water the fern.");
    if (which === "home") {
      const messages: Said[] = [{ role: "user", content: "Water the fern." }];
      const model = homeModel(
        [FERN],
        ["The fern has its water."],
        ["Yes, I am here."],
      );
      const way = turn(messages, model, { water });
      await sleep(150);
      told("you", "Are you there?");
      await way;
      messages.push({ role: "user", content: "Are you there?" });
      await turn(messages, model, { water });
      return log;
    }
    const host = new Host(karyo.open(), {
      model: says(
        [FERN],
        ["Yes, the water still runs."],
        ["The fern has its water."],
      ),
      tools: { water },
    });
    host.put("Water the fern.");
    await sleep(150);
    told("you", "Are you there?");
    //: say
    host.put("Are you there?");
    //: end
    await host.allDone();
    return log;
  },

  async order(which: string) {
    const began = performance.now();
    const bars: [string, number, number][] = [];
    const now = () => Math.round((performance.now() - began) / 200);
    const tool =
      (name: string) =>
      async ({ it }: { it: string }) => {
        const start = now();
        await sleep(200);
        bars.push([`${name}(${it})`, start, now()]);
        return "";
      };
    const tools = { look: tool("look"), water: tool("water") };
    const names = [
      ["look", "shelf"],
      ["look", "door"],
      ["water", "fern"],
      ["water", "moss"],
    ] as const;
    const pieces = names.map(([name, it], at) => ({
      id: String(at),
      name,
      args: { it },
    }));
    if (which === "home") await turn([], homeModel(pieces, ["Done."]), tools);
    else {
      const host = new Host(karyo.open(), {
        model: says(pieces, ["Done."]),
        tools,
        //: order
        may: ({ name }) => ({ run: { ordered: name === "water" } }),
        //: end
      });
      host.put("Look around, then water both.");
      await host.allDone();
    }
    const order = names.map(([name, it]) => `${name}(${it})`);
    return bars.sort(
      (one, other) => order.indexOf(one[0]) - order.indexOf(other[0]),
    );
  },

  async stop(which: string) {
    const water = async (_: unknown, stopped?: AbortSignal) => {
      await sleep(60_000, undefined, { signal: stopped });
      return "";
    };
    if (which === "home") {
      const stop = new AbortController();
      const messages: Said[] = [{ role: "user", content: "Water the fern." }];
      const way = turn(messages, homeModel([FERN]), {
        water: (args) => water(args, stop.signal),
      });
      await sleep(100);
      stop.abort();
      await way.catch(() => {});
      messages.push({ role: "user", content: "Leave it, it rains." });
      return rows(messages);
    }
    const model = says([FERN], ["Good."]);
    const host = new Host(karyo.open(), { model, tools: { water } });
    host.put("Water the fern.");
    await sleep(100);
    //: stop
    host.happened({ type: "stop_turn" });
    //: end
    host.put("Leave it, it rains.");
    await host.allDone();
    return rows(host.core.look().messages).slice(0, -1);
  },

  async back(which: string) {
    const answers = [
      ["It is green."],
      ["The hole is there."],
      ["It has its water."],
    ];
    if (which === "home") {
      const messages: Said[] = [
        { role: "user", content: "How is the fern?" },
      ];
      const model = homeModel(...answers);
      await turn(messages, model, {});
      messages.push({ role: "user", content: "Dig a hole." });
      await turn(messages, model, {});
      messages.length = 2;
      messages.push({ role: "user", content: "Water it." });
      await turn(messages, model, {});
      return { now: rows(messages), before: [] };
    }
    const host = new Host(karyo.open(), { model: says(...answers) });
    for (const words of ["How is the fern?", "Dig a hole."]) {
      host.put(words);
      await host.allDone();
    }
    const old = host.core.look().messages;
    //: back
    host.happened(
      { type: "switch_line", pieces: [[0, 2]] },
      { type: "event", content: "Water it." },
    );
    //: end
    await host.allDone();
    return {
      now: rows(host.core.look().messages),
      before: rows(old).slice(2),
    };
  },

  async power(which: string, when?: string) {
    const dig = async () => process.exit(0); // the process is gone in the middle of the tool
    if (which === "home") {
      const messages: Said[] = [];
      if (when === "begin") {
        messages.push({ role: "user", content: "Dig a hole." });
        await turn(messages, homeModel([DIG]), { dig });
      }
      return rows(messages);
    }
    //: power
    const core = karyo.open({ rows: kept("garden") });
    //: end
    const host = new Host(core, {
      model: says(when === "begin" ? [DIG] : ["Shall I dig again?"]),
      tools: { dig },
      keep: (rows) => keep("garden", rows),
    });
    if (when === "begin") host.put("Dig a hole.");
    await host.allDone();
    return rows(core.look().messages);
  },
};

const [name, which, when] = process.argv.slice(2);
console.log(
  JSON.stringify(await CASES[name as keyof typeof CASES](which!, when)),
);
