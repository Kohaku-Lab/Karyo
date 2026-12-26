/**
 * Five moments, each with the home-made loop and with Karyo: node cases.mts CASE home|karyo [begin|again]
 *
 * Prints what happened as JSON, the same as cases.py. What stands under `//: CASE` is shown on the page.
 */
import { setTimeout as sleep } from "node:timers/promises";
import { Kernel, ToolCall } from "@kohaku-lab/karyo";
import type { MayCall, Message, Tools } from "@kohaku-lab/karyo";
import { FileStorage } from "@kohaku-lab/karyo/node";
import { turn } from "./homemade.mts";
import type { Model, Said } from "./homemade.mts";

type Answer = (string | ToolCall)[];
type Row = [who: string, text: string];

const log: Row[] = [];
const told = (who: string, text: string) => void log.push([who, text]);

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

/** The loop around a kernel. */
async function carry(
  kernel: Kernel,
  model: ReturnType<typeof says>,
  tools: Tools,
  may = (want: MayCall) => want.run(),
) {
  for await (const want of kernel) {
    if (want.type === "ask_model") want.start(() => model());
    if (want.type === "may_call") may(want);
    if (want.type === "call_tool") want.start(tools);
  }
}

/** A conversation as rows of who and what. */
function rows(messages: readonly (Message | Said)[]): Row[] {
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

const FERN = new ToolCall("a", "water", { it: "fern" });
const DIG = new ToolCall("a", "dig", {});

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
    const kernel = await Kernel.open();
    const model = says(
      [FERN],
      ["Yes, the water still runs."],
      ["The fern has its water."],
    );
    void carry(kernel, model, { water });
    kernel.put("Water the fern.");
    await sleep(150);
    told("you", "Are you there?");
    //: say
    kernel.put("Are you there?");
    //: end
    await kernel.allDone();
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
    const pieces = names.map(
      ([name, it], at) => new ToolCall(String(at), name, { it }),
    );
    if (which === "home") await turn([], homeModel(pieces, ["Done."]), tools);
    else {
      const kernel = await Kernel.open();
      const may = (want: MayCall) => {
        //: order
        want.run({ ordered: want.name === "water" });
        //: end
      };
      void carry(kernel, says(pieces, ["Done."]), tools, may);
      await kernel.put("Look around, then water both.");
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
    const kernel = await Kernel.open();
    void carry(kernel, says([FERN], ["Good."]), { water });
    kernel.put("Water the fern.");
    await sleep(100);
    //: stop
    kernel.stop();
    //: end
    await kernel.put("Leave it, it rains.");
    return rows(kernel.line).slice(0, -1);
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
    const kernel = await Kernel.open();
    void carry(kernel, says(...answers), {});
    await kernel.put("How is the fern?");
    await kernel.put("Dig a hole.");
    const old = kernel.line;
    //: back
    await kernel.switch([[0, 2]], { content: "Water it." });
    //: end
    return { now: rows(kernel.line), before: rows(old).slice(2) };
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
    const storage = new FileStorage("garden");
    const kernel = await Kernel.open({ storage });
    //: end
    const answer = when === "begin" ? DIG : "Shall I dig again?";
    void carry(kernel, says([answer]), { dig });
    if (when === "begin") await kernel.put("Dig a hole.");
    await kernel.allDone();
    return rows(kernel.line);
  },
};

const [name, which, when] = process.argv.slice(2);
console.log(
  JSON.stringify(await CASES[name as keyof typeof CASES](which!, when)),
);
