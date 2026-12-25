/** dist/: the kernel as WebAssembly, and the face as JavaScript with its types. */
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(dirname(fileURLToPath(import.meta.url)));
const root = dirname(here);
const target = "wasm32-unknown-unknown";

function run(program: string, args: string[], folder: string): void {
  execFileSync(program, args, { cwd: folder, stdio: "inherit", env: { ...process.env, CARGO_PROFILE_RELEASE_OPT_LEVEL: "s" } });
}

run("cargo", ["build", "--release", "-p", "karyo-c", "--target", target, ...process.argv.slice(2)], root);
mkdirSync(join(here, "dist"), { recursive: true });
const built = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), target, "release", "karyo_c.wasm");
copyFileSync(built, join(here, "dist", "karyo.wasm"));
const tsc = join(here, "node_modules", "typescript", "bin", "tsc");
run(process.execPath, [tsc, "--declaration", "--noEmit", "false", "--outDir", "dist", "--rootDir", "src", "-p", "tsconfig.build.json"], here);
