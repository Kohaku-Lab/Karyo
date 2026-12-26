/** Do what the README of the package says, in an empty folder: node scripts/as_a_newcomer.ts PACKED.tgz */
import { execSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const readme = readFileSync(new URL("../README.md", import.meta.url), "utf-8").replaceAll("\r\n", "\n");
const block = (mark: string): string => {
  const found = readme.match(new RegExp(`^<!-- ${mark} -->\n\`\`\`\\w*\n([\\s\\S]*?)^\`\`\`$`, "m"));
  if (!found) throw new Error(`the README has no block after "<!-- ${mark} -->"`);
  return found[1]!;
};

const packed = process.argv[2];
if (!packed) throw new Error("say which packed package to try");
const commands = block("run: typescript").trim().split("\n");
const file = commands.at(-1)!.match(/^node (\S+)$/)?.[1];
if (!file) throw new Error("the last command of the README does not run the program");

const folder = mkdtempSync(join(tmpdir(), "karyo-new-"));
try {
  writeFileSync(join(folder, file), block("code: wasm/examples/smallest.ts"));
  let printed = "";
  for (const command of commands) {
    // The package that is not published yet stands in for its name in the registry.
    const asked = command.replace(/^(npm install ).*$/, `$1"${resolve(packed)}"`);
    printed = execSync(asked, { cwd: folder, encoding: "utf-8", stdio: ["ignore", "pipe", "inherit"] });
  }
  if (printed !== block("prints")) throw new Error(`the program printed\n${printed}and not\n${block("prints")}`);
  console.log(printed.trimEnd());
} finally {
  rmSync(folder, { recursive: true, force: true });
}
