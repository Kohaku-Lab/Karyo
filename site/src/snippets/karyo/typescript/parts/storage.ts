import { load } from "@kohaku-lab/karyo";
import type { KeptRow, Want } from "@kohaku-lab/karyo";

const karyo = await load();
const mine: KeptRow[] = []; // a file, a table, IndexedDB

const core = karyo.open({ rows: mine });
const wants: Want[] = core.step({
  type: "event",
  content: "I moved the fern.",
});
for (const want of wants) {
  if (want.type !== "commit_rows") continue;
  mine.push(...want.rows);
  wants.push(...core.step({ type: "rows_committed", up_to: want.up_to }));
}

const again = karyo.open({ rows: mine });
console.log(mine.length, "rows:", again.resumePoint.messages[0]?.content);
