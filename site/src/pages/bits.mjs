/** Pieces of HTML that the pages share. */
import fs from 'node:fs'
import { when } from '../there.mjs'
import { plain } from '../words/index.mjs'

const folder = new URL('../', import.meta.url)
export const file = (path) => fs.readFileSync(new URL(path, folder), 'utf8').replaceAll('\r\n', '\n').trimEnd()
export const json = (path) => JSON.parse(file(path))
export const escape = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;')

export const LINKS = {
  github: 'https://github.com/Kohaku-Lab/Karyo',
  pypi: 'https://pypi.org/project/karyo/',
  app: 'https://terrarium.kohaku-lab.org',
  kt: 'https://github.com/Kohaku-Lab/KohakuTerrarium',
}

/* In each: text, comment, decorator, keyword. */
const TOKENS = {
  js: /('[^']*'|`[^`]*`)|(\/\/.*)|()\b(const|await|new|if|function|return|import|from)\b/g,
  python: /("""[\s\S]*?"""|f?"(?:[^"\\]|\\.)*")|(#.*)|(@[\w.]+)|\b(async|await|with|as|from|import|def|class|return|for|in|if|raise|match|case|break|yield|while|not)\b/g,
  yaml: /("[^"]*")|(#.*)|()(^[ -]*[\w]+(?=:))/gm,
  shell: /()(#.*)|()(^kt)\b/gm,
  text: /(?!)/g,
}
const KINDS = ['', 's', 'c', 'n', 'k']

/** Coloured code, each line in an element of its own with its number. */
export function coloured(text, language = 'python') {
  let out = ''
  let last = 0
  for (const match of text.matchAll(TOKENS[language])) {
    const kind = KINDS[[1, 2, 3, 4].find((i) => match[i])]
    out += escape(text.slice(last, match.index)) + match[0].split('\n').map((part) => `<span class="${kind}">${escape(part)}</span>`).join('\n')
    last = match.index + match[0].length
  }
  out += escape(text.slice(last))
  return out.split('\n').map((line, at) => `<span class="ln" data-line="${at + 1}">${line || ' '}</span>`).join('')
}

export const copy = (t) => `<button type="button" class="kg-btn icon small quiet" data-copy-near aria-label="${plain(t('copy'))}"><i class="kg-i kg-i-copy"></i></button>`

/** A piece of code with its name and, if given, what it printed. */
export function code(t, text, { name = '', language = 'python', printed = '', cls = '' } = {}) {
  const out = printed ? `<div class="printed"><b>${t('prints')}</b><pre tabindex="0">${escape(printed.trimEnd())}</pre></div>` : ''
  return `<div class="kg-pre ${cls}"><header><span>${name}</span><span class="kg-end"></span>${copy(t)}</header><pre tabindex="0" aria-label="${plain(t('code'))}"><code>${coloured(text, language)}</code></pre>${out}</div>`
}

export const install = (t, command) => `<div class="kg-install"><span>${command}</span>${copy(t)}</div>`
export const parts = (words) => `<p class="kg-parts facts">${words.split('|').map((one) => `<span>${one}</span>`).join('')}</p>`

/** A picture for a wide page and one for a phone. */
export const picture = (name, lang, tall = `${name}-tall`) => `<div class="pic wide">${file(`pictures/${name}-${lang}.svg`)}</div><div class="pic tall">${file(`pictures/${tall}-${lang}.svg`)}</div>`
export const drawing = (name, lang) => `<div class="pic">${file(`pictures/${name}-${lang}.svg`)}</div>`

export const section = (id, t, key, html, { cls = '', lead = true, more = '' } = {}) =>
  `<section class="sec ${cls}" id="${id}" aria-labelledby="${id}-h"><header><h2 id="${id}-h">${t(`${key}.h`)}</h2>${lead ? `<p>${t(`${key}.p`)}</p>` : ''}${more}</header>${html}</section>`

export const foot = (t) => `<footer class="sec foot"><p>${t('foot.app')}</p><p>${t('code.note')}</p><p>${t('foot.lic')}</p></footer>`

/** Links to where a program is kept, those that are there. */
export const places = (t, links) => `<p class="places">${links.map(([what, words, to]) => (what ? when(what, `<a href="${to}">${words}</a>`) : `<a href="${to}">${words}</a>`)).join('')}</p>`
