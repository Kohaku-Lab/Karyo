import { Kernel } from "@kohaku-lab/karyo";
import type { KeptRow, Storage } from "@kohaku-lab/karyo";

class MyStorage implements Storage {
  #kept = new Map<number, KeptRow>(); // or a table

  async rows() {
    return [...this.#kept.values()];
  }

  async write(rows: KeptRow[]) {
    for (const row of rows) this.#kept.set(row.no, row);
  }
}

const storage = new MyStorage();
const kernel = await Kernel.open({ storage });
kernel.add("user", "I moved the fern.");
await kernel.close();

const again = await Kernel.open({ storage });
console.log(again.line[0]?.content);
