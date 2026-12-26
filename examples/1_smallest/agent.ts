/** The smallest agent: a model, one message, an answer. */
import { Kernel, type Message } from "@kohaku-lab/karyo";

async function* model(messages: Message[]) {
  yield "Hello! ";
  yield "What shall we grow?";
}

const kernel = await Kernel.open();
kernel.put("Hi.");
loop: for await (const want of kernel) {
  switch (want.type) {
    case "ask_model":
      want.start(() => model(want.messages));
      break;
    case "turn_over":
      break loop;
  }
}
console.log(kernel.line.at(-1)?.content);
