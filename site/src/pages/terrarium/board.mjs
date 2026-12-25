/** The graph as a picture: a wide one and one for a phone, from the same creatures and lines. */
import { plain } from '../../words/index.mjs'

const NODE = [156, 58]
const CHANNEL = [104, 30]

/** Where everything stands. `size` is the glass; a line is a path from port to port. */
const WIDE = {
  view: [780, 396],
  glass: [6, 24, 768, 366],
  at: { writer: [28, 178], drafts: [230, 192], editor: [386, 74], checker: [386, 292], printer: [598, 74], helper: [598, 178] },
  lines: {
    'writer-drafts': 'M184 207H230',
    'drafts-editor': 'M334 207H360V103H386',
    'drafts-checker': 'M334 207H360V321H386',
    'editor-printer': 'M542 103H598',
    'editor-helper': 'M464 132V207H598',
  },
}
const TALL = {
  view: [360, 408],
  glass: [6, 24, 348, 378],
  at: { writer: [102, 56], drafts: [128, 146], editor: [18, 212], checker: [186, 212], printer: [18, 316], helper: [186, 316] },
  lines: {
    'writer-drafts': 'M180 114V146',
    'drafts-editor': 'M180 176V194H96V212',
    'drafts-checker': 'M180 176V194H264V212',
    'editor-printer': 'M96 270V316',
    'editor-helper': 'M140 270V293H264V316',
  },
}

/** In which moments a thing is there, and in which it is what has just changed. */
const SEEN = {
  writer: ['talk join wire helper leave', 'talk'],
  editor: ['talk join wire helper leave', 'talk'],
  drafts: ['talk join wire helper leave', 'talk'],
  checker: ['join wire helper', 'join'],
  printer: ['wire helper leave', 'wire'],
  helper: ['helper leave', 'helper'],
}
const LINES = {
  'writer-drafts': ['talk join wire helper leave', 'talk join'],
  'drafts-editor': ['talk join wire helper leave', 'talk'],
  'drafts-checker': ['join wire helper', 'join'],
  'editor-printer': ['wire helper leave', 'wire'],
  'editor-helper': ['helper leave', 'helper'],
}
const KIND = { 'editor-printer': 'wire', 'editor-helper': 'spawned' }

const tip = (path) => {
  const steps = [...path.matchAll(/([MHV])([\d. ]+)/g)]
  let [x, y] = steps[0][2].split(' ').map(Number)
  let way = 0
  for (const [, letter, value] of steps.slice(1)) {
    if (letter === 'H') [x, way] = [Number(value), 0]
    else [y, way] = [Number(value), 90]
  }
  return `<path class="tip" transform="translate(${x} ${y}) rotate(${way})" d="M0 0l-9-5v10z"/>`
}

const lines = (all) =>
  Object.entries(all)
    .map(([name, path]) => {
      const [seen, fresh] = LINES[name] ?? ['', '']
      return `<g class="way ${KIND[name] ?? ''}" data-in="${seen}" data-new="${fresh}"${name.startsWith('drafts-') ? ' data-late' : ''}><path d="${path}"/>${tip(path)}<circle class="drop" r="5" style="offset-path:path('${path}')"/></g>`
    })
    .join('')

const creature = (name, words, [x, y], state = 'idle', [seen, fresh] = SEEN[name] ?? ['', '']) =>
  `<g class="creature" data-in="${seen}" data-new="${fresh}" transform="translate(${x} ${y})"><rect width="${NODE[0]}" height="${NODE[1]}" rx="12"/><circle class="${state}" cx="18" cy="21" r="4.5"/><text class="name" x="31" y="25.5">${name}</text><text class="does" x="31" y="43">${words}</text></g>`

const channel = (name, [x, y], [seen, fresh] = SEEN[name] ?? ['', '']) =>
  `<g class="channel" data-in="${seen}" data-new="${fresh}" transform="translate(${x} ${y})"><rect width="${CHANNEL[0]}" height="${CHANNEL[1]}" rx="15"/><text x="${CHANNEL[0] / 2}" y="20" text-anchor="middle"># ${name}</text></g>`

/** The glass: narrow corners above, wide ones below. */
function glass([x, y, width, height]) {
  const [small, large] = [12, 34]
  return `<path class="glass" d="M${x + small} ${y}H${x + width - small}q${small} 0 ${small} ${small}V${y + height - large}q0 ${large} -${large} ${large}H${x + large}q-${large} 0 -${large} -${large}V${y + small}q0 -${small} ${small} -${small}z"/>`
}

/** Its name, over the lines that go through it. */
function lid(words, [x, y, width]) {
  const wide = Math.max(110, [...words].reduce((sum, letter) => sum + (letter > '⺀' ? 13 : 7), 34))
  return `<g class="lid"><rect x="${x + width / 2 - wide / 2}" y="${y - 13}" width="${wide}" height="26" rx="8"/><text x="${x + width / 2}" y="${y + 4.5}" text-anchor="middle">${words}</text></g>`
}

const words = (t, key) => plain(t(key)).replace(/&/g, '&amp;')

function drawn(t, { view, glass: jar, at, lines: all }, cls) {
  const { drafts, ...creatures } = at
  return `<svg class="${cls}" viewBox="0 0 ${view.join(' ')}" role="img" aria-label="${plain(t('graph.alt'))}">${glass(jar)}${lines(all)}${lid(words(t, 'node.jar'), jar)}${channel('drafts', drafts)}${Object.entries(creatures).map(([name, place]) => creature(name, words(t, `node.${name}`), place)).join('')}</svg>`
}

export const board = (t) => `<div class="jar">${drawn(t, WIDE, 'wide')}${drawn(t, TALL, 'tall')}</div>`

/** Two computers with one graph across them: side by side, and for a phone one above the other. */
const APART = {
  wide: { view: [560, 210], one: [6, 24, 196, 180], two: [358, 24, 196, 180], planner: [26, 80], trainer: [378, 80], runs: [228, 94], lines: { a: 'M182 109H228', b: 'M332 109H378' } },
  tall: { view: [300, 378], one: [36, 24, 228, 120], two: [36, 250, 228, 120], planner: [72, 58], trainer: [72, 286], runs: [98, 176], lines: { a: 'M150 116V176', b: 'M150 206V286' } },
}

export function computers(t) {
  const none = ['', '']
  const draw = ([cls, at]) =>
    `<svg class="${cls}" viewBox="0 0 ${at.view.join(' ')}" role="img" aria-label="${plain(t('lab.alt'))}">${glass(at.one)}${glass(at.two)}${lines(at.lines)}${lid(words(t, 'lab.one'), at.one)}${lid(words(t, 'lab.two'), at.two)}${channel('runs', at.runs, none)}${creature('planner', words(t, 'lab.lead'), at.planner, 'idle', none)}${creature('trainer', words(t, 'lab.train'), at.trainer, 'idle', none)}</svg>`
  return `<div class="jar still">${Object.entries(APART).map(draw).join('')}</div>`
}
