import cases from './cases.mjs'
import docs from './docs.mjs'
import home from './home.mjs'
import languages from './languages.mjs'
import readme from './readme.json' with { type: 'json' }
import shared from './shared.mjs'
import terrarium from './terrarium.mjs'
import yours from './yours.mjs'

export const CODES = ['en', 'zh-TW', 'zh-CN']
const all = { ...cases, ...docs, ...home, ...languages, ...readme, ...shared, ...terrarium, ...yours }
const escape = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;')

/** `code`, **bold** and [text](address) become HTML; an address that starts with `/` gets the language in front. */
const markup = (text, code) =>
  escape(text)
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_, words, to) => `<a href="${to.startsWith('/') ? `/${code}${to.replace(/^\/(?=$|#)/, '')}` : to}">${words}</a>`)

/** The words of one language: `t(key, values)` gives HTML, with `{name}` replaced by a value; `t.text(key)` gives them as they are written. */
export function wordsFor(code) {
  const at = CODES.indexOf(code)
  const text = (key) => {
    if (!all[key]?.[at]) throw new Error(`no words for "${key}" in ${code}`)
    return all[key][at]
  }
  const t = (key, values = {}) => markup(text(key), code).replace(/\{(\w+)\}/g, (_, name) => values[name])
  return Object.assign(t, { text, has: (key) => key in all })
}

/** The same words as they are written, for a page of Markdown. */
export const textsFor = (code) => Object.fromEntries(Object.entries(all).map(([key, words]) => [key, words[CODES.indexOf(code)]]))

/** Every key that lacks one of the languages. */
export const missing = () => Object.keys(all).filter((key) => all[key].length !== CODES.length || all[key].some((one) => !one.length))

export const plain = (html) => html.replace(/<[^>]+>/g, '').replace(/&lt;/g, '<').replace(/&amp;/g, '&')
