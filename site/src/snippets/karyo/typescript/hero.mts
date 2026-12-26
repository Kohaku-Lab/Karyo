/** The agent of the first screen as it runs. Prints each step: which part of the picture, and what is said. */
import * as karyo from "@kohaku-lab/karyo";
import type { KernelOptions } from "@kohaku-lab/karyo";
import { FileStorage } from "@kohaku-lab/karyo/node";

const steps: [string, number | string][] = [];
const named = ({ name, args }: { name: string; args: any }) =>
  `${name}(${args.it})`;

/** The same kernel, which writes down what goes in and what it wants. */
const Kernel = {
  async open(options: KernelOptions) {
    const kernel = await karyo.Kernel.open(options);
    const put = kernel.put.bind(kernel);
    kernel.put = (content, how) => {
      steps.push(["put", `${content}`]);
      return put(content, how);
    };
    const wants = { [Symbol.asyncIterator]: () => own.call(kernel) };
    const own = kernel[Symbol.asyncIterator];
    kernel[Symbol.asyncIterator] = async function* () {
      for await (const want of wants) {
        if (want.type === "turn_over") steps.push(["over", want.how]);
        if (want.type === "may_call") {
          steps.push(["may", named(want)]);
          const run = want.run.bind(want);
          want.run = (how) => {
            steps.push(["decide", "run"]);
            run(how);
          };
        }
        yield want;
      }
    };
    return kernel;
  },
};

const fern = new karyo.ToolCall("a", "water", { it: "fern" });
const answers = [
  ["I water it right now.", fern],
  ["The fern has its water."],
];
async function* model(messages: karyo.Message[]) {
  steps.push(["ask", messages.length]);
  for (const piece of answers.shift()!) {
    steps.push(["said", typeof piece === "string" ? piece : named(piece)]);
    yield piece;
  }
}
const tools = {
  async water({ it }: { it: string }) {
    // What was in the file before this began: the rows up to that of the call.
    const rows = await new FileStorage("garden").rows();
    const isCall = ({ bytes }: karyo.KeptRow) =>
      (karyo.unpack(bytes) as { type?: string }).type === "call";
    steps.push(["rows", rows.find(isCall)!.no]);
    steps.push(["call", `water(${it})`]);
    steps.push(["result", `The ${it} has a litre.`]);
    return `The ${it} has a litre.`;
  },
};

//: show
const storage = new FileStorage("garden");
const kernel = await Kernel.open({ storage }); //= rows
kernel.put("Water the fern."); //= put

for await (const want of kernel) {
  //= ask
  if (want.type === "ask_model") {
    want.start(() => model(want.messages)); //= said
  }
  //= may
  if (want.type === "may_call") {
    if (want.name === "delete") want.refuse("The user does not want that.");
    else want.run(); //= decide
  }
  if (want.type === "call_tool") want.start(tools); //= call result
  if (want.type === "turn_over") break; //= over
}
//: end
await kernel.close();
console.log(JSON.stringify(steps));
