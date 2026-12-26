import { Kernel } from "@kohaku-lab/karyo";

const kernel = await Kernel.open();
kernel.add("user", "Read the contract.");
kernel.add("assistant", "Three thousand lines.");

const before = kernel.line;
kernel.switch([[0, 1], { role: "assistant", content: "(shortened)" }]);
console.log(before.at(-1)?.content, "|", kernel.line.at(-1)?.content);
