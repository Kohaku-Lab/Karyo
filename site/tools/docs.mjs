/**
 * Writes the Markdown of the docs into .docs/: the pages of docs/, one page for each example, and the
 * reference from src/data/library.json. In a page of docs/
 *   <!-- code: talk.py -->            becomes that file of src/snippets/karyo/docs, and what it printed
 *   <!-- code: smallest.py -->        the smallest agent of the library, also .rs, .mts and .c
 *   <!-- code: karyo/FILE#NAME -->    becomes one part of a file of src/snippets, see src/snippets/shown.mjs
 *   <!-- pieces: say -->              becomes that piece in every language that has it, and what it printed
 *   <!-- picture: turn -->            becomes that picture, for a wide page and, if there is one, for a phone
 *   <!-- if pypi --> ... <!-- end --> stays when src/data/there.json says that it is there
 */
import fs from 'node:fs'
import path from 'node:path'
import DOORS from '../src/snippets/karyo/languages.mjs'
import { shown } from '../src/snippets/shown.mjs'
import { isThere, shows } from '../src/there.mjs'
import { CODES, textsFor } from '../src/words/index.mjs'

const site = path.resolve(import.meta.dirname, '..')
const out = path.join(site, '.docs')
const read = (file) => fs.readFileSync(path.join(site, file), 'utf8').replaceAll('\r\n', '\n')
const library = JSON.parse(read('src/data/library.json'))
const ran = JSON.parse(read('src/data/ran.json'))

function write(code, file, text) {
  const to = path.join(out, code, file)
  fs.mkdirSync(path.dirname(to), { recursive: true })
  fs.writeFileSync(to, text)
}

const head = (title, summary) => `---\ntitle: ${JSON.stringify(title)}\nsummary: ${JSON.stringify(summary)}\n---\n\n`
const fenced = (language, code, title = '') => `\`\`\`${language}${title && ` title="${title}"`}\n${code.trimEnd()}\n\`\`\`\n`
const python = (code, title) => fenced('python', code, title)
const printed = (text, t) => (text ? `\n${t['docs.prints']}\n\n\`\`\`text\n${text.trimEnd()}\n\`\`\`\n` : '')

/** One piece for a page on a subject, in each language that has it. */
function pieces(name, t) {
  const out = Object.entries(DOORS).flatMap(([door, { subject }]) => {
    const [file, part] = (subject(name) ?? '').split('#')
    if (!file) return []
    const text = shown(read(`src/snippets/karyo/${file}`), part)
    const said = ran[door].docs?.[name] ?? (door === 'python' && ran.docs[path.basename(file)]) ?? ''
    return [fenced(LANGUAGE[path.extname(file)], text) + printed(said || (name in ran[door].parts ? ran[door].parts[name] : ''), t)]
  })
  return out.join('\n') + (name === 'queue' ? '' : `\n${t['docs.host']}\n`)
}

/** A picture for both themes: it follows the theme of the page. */
function picture(name, code) {
  const file = (name) => `src/pictures/${name}-${code}.svg`
  const [, wide, label] = read(file(name)).match(/viewBox="0 0 ([\d.]+)[^>]*?aria-label="([^"]*)"/)
  const tall = fs.existsSync(path.join(site, file(`${name}-tall`)))
  for (const one of [name, ...(tall ? [`${name}-tall`] : [])]) {
    fs.mkdirSync(path.join(site, 'drawn'), { recursive: true })
    fs.writeFileSync(path.join(site, `drawn/${one}-${code}.svg`), read(file(one)).replace('<svg ', '<svg style="color-scheme: light dark" '))
  }
  const image = (one) => `<img src="../../drawn/${one}-${code}.svg" width="${Math.min(wide, 760)}" alt="${label}">`
  return tall ? `<p><picture><source media="(max-width: 640px)" srcset="/_docs_assets/drawn/${name}-tall-${code}.svg">${image(name)}</picture></p>` : `<p>${image(name)}</p>`
}

/** The title and the summary of a page. */
const HEAD = /^(---\n[\s\S]*?\n---\n)/

const LANGUAGE = { '.py': 'python', '.rs': 'rust', '.mts': 'typescript', '.c': 'c' }

/** A piece of code by its name in a page: the text, and what it printed. */
function piece(name) {
  if (name === 'smallest.c') return { text: ran.c.code, title: name, out: ran.c.smallest }
  const [file, part] = name.split('#')
  if (path.parse(file).name === 'smallest') {
    const { code, printed: out } = ran[LANGUAGE[path.extname(file)]].first
    return { text: code, title: DOORS[LANGUAGE[path.extname(file)]].first, out }
  }
  const text = shown(read(`src/snippets/${file.includes('/') ? file : `karyo/docs/${file}`}`), part)
  const base = path.basename(file, path.extname(file))
  const own = ran[LANGUAGE[path.extname(file)]]
  return { text, title: part ? '' : path.basename(file), out: part ? '' : (ran.docs[file] ?? (base === 'clerk' ? own.size : '')) }
}

function page(text, t, code) {
  return text
    .replace(/<!-- if (\w+) -->\n([\s\S]*?)<!-- end -->\n/g, (_, what, inside) => (shows(what) ? inside : ''))
    .replace(/<!-- pieces: (\S+) -->/g, (_, name) => pieces(name, t))
    .replace(/<!-- picture: (\S+) -->/g, (_, name) => picture(name, code))
    .replace(/<!-- code: (\S+) -->/g, (_, name) => {
      const { text: code, title = path.basename(name), out } = piece(name)
      return fenced(LANGUAGE[path.extname(name.split('#')[0])], code, title) + printed(out, t)
    })
}

/** English is what the file itself says. */
function example({ name, doc, code, printed: text }, language, t) {
  const [first, ...rest] = doc.split('\n\n')
  const [title, summary] = t[`example.${name}`]
  const about = language === 'en' ? [first, ...rest].join('\n\n').replaceAll('``', '`') : summary
  return head(title, summary) + about + '\n\n' + python(code, `${name}.py`) + printed(text, t)
}

function helpers(t) {
  return head(t['example.helpers'][0], t['example.helpers'][1]) + library.helpers.map(({ name, code }) => python(code, `${name}.py`)).join('\n')
}

/** A paragraph as reStructuredText marks its code. */
const words = (text) => (text ? `${text.replaceAll('``', '`')}\n\n` : '')

/** What a class has: one line each in a list, and a block for a signature that needs several. */
function member({ signature, doc }) {
  if (signature.includes('\n')) return `${python(signature)}\n${words(doc)}`
  return `- \`${signature}\`: ${words(doc).trimEnd().replaceAll('\n', '\n  ')}\n\n`
}

function named({ name, doc, signature, methods, fields }) {
  const own = methods.filter((one) => one.doc)
  const short = methods.filter((one) => !one.doc)
  const lines = [signature, ...fields.map(([field, type]) => `${field}: ${type}`), ...short.map((one) => one.signature)].filter(Boolean)
  return `### ${name}\n\n${words(doc)}${lines.length ? `${python(lines.join('\n'))}\n` : ''}${own.map(member).join('')}`
}

/** One module of the reference. What stands beside a name is its docstring, in English everywhere. */
const module = ({ name, intro, groups }, t) => head(name.replace(/^karyo\.(?=\w+\.)/, ''), t[`module.${name}`]) + words(t['module.english']) + words(intro) + groups.map(({ title, classes }) => `## ${t[`group.${title}`]}\n\n${classes.map(named).join('')}`).join('')

fs.rmSync(path.join(site, 'drawn'), { recursive: true, force: true })
fs.rmSync(out, { recursive: true, force: true })
for (const code of CODES) {
  const t = textsFor(code)
  const folder = path.join(site, 'docs', code)
  for (const file of fs.readdirSync(path.join(site, 'docs/en'))) {
    const own = fs.existsSync(path.join(folder, file))
    const text = page(read(`docs/${own ? code : 'en'}/${file}`), t, code)
    const soon = file === 'README.md' && !isThere('pypi') ? `\n> ${t['home.soon']}\n` : ''
    write(code, file, own ? text.replace(HEAD, `$1${soon}`) : text.replace(HEAD, `$1${soon}\n${t['docs.english']}\n`))
  }
  for (const one of library.examples) write(code, `examples/${one.name}.md`, example(one, code, t))
  write(code, 'examples/helpers.md', helpers(t))
  for (const [at, file] of ['README.md', 'core.md'].entries()) write(code, `reference/${file}`, module(library.modules[at], t))
}
console.log('docs of Karyo', library.version, library.commit)
