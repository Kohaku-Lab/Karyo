/** What exists already, from data/there.json: the repository, the package, and KohakuTerrarium 3.0. */
import there from './data/there.json' with { type: 'json' }

/** A draft shows everything, and says what is not there yet. */
export const DRAFT = Boolean(process.env.KARYO_DRAFT)
const WHY = { github: 'repo 公開後才有', pypi: '0.1.0 發布後才有', kt: 'KT 3.0 發布後才成立' }

/** `html` when `what` is there; else nothing, or in a draft the same with a mark. */
export const when = (what, html) => (there[what] ? html : DRAFT ? `${html}<span class="later" data-why="${WHY[what]}"></span>` : '')
/** Whether readers of this build see what belongs to `what`. */
export const shows = (what) => DRAFT || Boolean(there[what])
export const isThere = (what) => Boolean(there[what])
