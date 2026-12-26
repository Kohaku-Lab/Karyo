/** The built site as a reader gets it. Builds into dist/ first: npm test. */
import assert from 'node:assert/strict'
import { execSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { before, test } from 'node:test'
import there from '../src/data/there.json' with { type: 'json' }
import DOORS from '../src/snippets/karyo/languages.mjs'
import { CODES, missing } from '../src/words/index.mjs'
import { strangers } from '../src/words/rows.mjs'

const site = path.resolve(import.meta.dirname, '..')
const dist = path.join(site, 'dist')
const pages = {}

before(() => {
  execSync('npm run build', { cwd: site, stdio: 'pipe', env: { ...process.env, KARYO_DRAFT: '' } })
  for (const file of fs.globSync('**/*.html', { cwd: dist })) pages[`/${file.replaceAll('\\', '/').replace(/(index)?\.html$/, '')}`] = fs.readFileSync(path.join(dist, file), 'utf8')
})

test('every word has its three languages, and each language has the same pages', () => {
  assert.deepEqual(missing(), [])
  const [first, ...rest] = CODES.map((code) => Object.keys(pages).filter((name) => name === `/${code}` || name.startsWith(`/${code}/`)).map((name) => name.slice(code.length + 1)).sort())
  for (const other of rest) assert.deepEqual(other, first)
  assert.ok(first.length > 20)
})

test('every row of words has English, zh-TW and zh-CN, in this order', async () => {
  const odd = []
  for (const name of fs.readdirSync(path.join(site, 'src/words')).filter((name) => name.endsWith('.mjs'))) odd.push(...strangers(await import(`../src/words/${name}`), name))
  assert.deepEqual(odd, [])
})

test('no link inside the site leads nowhere, and no id is there twice', () => {
  const wrong = []
  const ids = Object.fromEntries(Object.entries(pages).map(([name, html]) => [name, [...html.matchAll(/ id="([^"]+)"/g)].map((one) => one[1])]))
  for (const [name, html] of Object.entries(pages)) {
    const twice = ids[name].filter((id, at) => ids[name].indexOf(id) !== at)
    if (twice.length) wrong.push(`${name}: twice ${twice}`)
    for (const [, to] of html.matchAll(/ (?:href|src)="((?:\/|#)[^"]*)"/g)) {
      const [address, place] = to.split('#')
      const page = address ? pages[address] && address : name
      const file = address && fs.existsSync(path.join(dist, address)) && fs.statSync(path.join(dist, address)).isFile()
      if (!page && !file) wrong.push(`${name}: ${to}`)
      if (page && place && !to.startsWith('#icon-') && !ids[page].includes(decodeURIComponent(place))) wrong.push(`${name}: ${to}`)
    }
  }
  assert.deepEqual(wrong, [])
})

test('each language of the front page has its own code everywhere, and a first page in the docs', () => {
  const names = Object.keys(DOORS)
  for (const code of CODES) {
    const html = pages[`/${code}`]
    const shown = (name) => [...html.matchAll(new RegExp(`class="door" data-door="${name}"`, 'g'))].length
    for (const name of names) assert.equal(shown(name), shown('python'), `${code} ${name}`)
    if (there.pypi) for (const { get } of Object.values(DOORS)) assert.ok(html.includes(get), get)
    for (const turn of Object.values(JSON.parse(html.match(/data-steps="([^"]+)"/)[1].replaceAll('&quot;', '"').replaceAll('&lt;', '<').replaceAll('&amp;', '&')))) assert.ok(turn.length > 5 && turn.every(({ line }) => line > 0))
    assert.equal([...html.matchAll(/class="spot"/g)].length, 5 * names.length)
    for (const page of ['rust', 'typescript', 'c']) assert.ok(pages[`/${code}/docs/${page}`].includes('<pre'), page)
  }
})

test('a translation was made of the English text as it is now', () => {
  const old = []
  for (const file of fs.globSync('zh-*/*.md', { cwd: path.join(site, 'docs') })) {
    const now = createHash('sha256').update(fs.readFileSync(path.join(site, 'docs/en', path.basename(file)), 'utf8').replaceAll('\r\n', '\n')).digest('hex').slice(0, 10)
    const of = fs.readFileSync(path.join(site, 'docs', file), 'utf8').match(/^of: (\w+)$/m)?.[1]
    if (of !== now) old.push(`docs/${file}: see what changed in the English page, then write "of: ${now}"`)
  }
  assert.deepEqual(old, [])
})

test('what does not exist yet is not on a page', () => {
  const all = Object.values(pages).join('\n')
  assert.ok(!all.includes('class="later"'))
  if (!there.github) assert.ok(!all.includes('github.com/Kohaku-Lab/Karyo'))
  if (!there.pypi) assert.ok(!all.includes('pip install karyo') && !all.includes('pypi.org/project/karyo'))
  if (!there.pypi) for (const code of CODES) assert.ok(pages[`/${code}`].includes('class="soon"'))
  if (!there.kt) for (const code of CODES) assert.ok(!pages[`/${code}/terrarium`].includes('pip install kohakuterrarium') && pages[`/${code}/terrarium`].includes('class="soon"'))
})

test('a page asks nobody else for anything', () => {
  for (const [name, html] of Object.entries(pages)) assert.doesNotMatch(html, /<(?:script|img|iframe|link rel="stylesheet")[^>]+(?:src|href)="https?:/, name)
  for (const file of fs.globSync('**/*.{css,js}', { cwd: dist })) assert.doesNotMatch(fs.readFileSync(path.join(dist, file), 'utf8'), /url\(["']?https?:|@import/, file)
})
