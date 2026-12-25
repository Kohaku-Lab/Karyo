/**
 * Puts the built site into one file for reading: node tools/draft.mjs OUT.html, after `KARYO_DRAFT=1 npm run build`.
 * Every page stands in a frame as it was built; a strip above chooses the page, the language and the theme.
 */
import fs from 'node:fs'
import path from 'node:path'

const dist = path.resolve(import.meta.dirname, '../dist')
const read = (address) => fs.readFileSync(path.join(dist, address.replace(/^\//, '')))
const TYPES = { svg: 'image/svg+xml', png: 'image/png', webp: 'image/webp', woff2: 'font/woff2' }
const data = (address) => `data:${TYPES[address.split('.').pop()]};base64,${read(address).toString('base64')}`

/* What the pages share is kept once: their styles, with the fonts in them, and their scripts. */
const shared = {}
function style(address) {
  const here = path.posix.dirname(address)
  shared[address] ??= read(address).toString().replace(/url\((["']?)([^"')]+\.woff2)\1\)/g, (_, quote, font) => `url(${data(font.startsWith('/') ? font : path.posix.join(here, font))})`)
  return address
}
const script = (address) => {
  shared[address] ??= read(address).toString()
  return address
}

const pages = {}
for (const code of ['en', 'zh-TW', 'zh-CN']) {
  for (const file of [`${code}.html`, ...fs.globSync(`${code}/**/*.html`, { cwd: dist })]) {
    const name = `/${file.replaceAll('\\', '/').replace(/\.html$/, '')}`
    if (name.endsWith('/404')) continue
    let html = read(name + '.html').toString()
    const used = { styles: [], scripts: [] }
    html = html
      .replace(/<link rel="stylesheet" href="([^"]+)">\n?/g, (_, to) => (used.styles.push(style(to)), ''))
      .replace(/<script type="module" src="([^"]+)"><\/script>\n?/g, (_, to) => (used.scripts.push(script(to)), ''))
      .replace(/<script type="speculationrules">.*?<\/script>\n?/g, '')
      .replace(/<link rel="(?:icon|canonical|alternate)"[^>]*>\n?/g, '')
      .replace(/<meta property="og:image"[^>]*>\n?/g, '')
      .replace(/<img([^>]*) src="(\/[^"]+)"/g, (_, more, to) => `<img${more} src="${data(to)}"`)
    pages[name] = { html, ...used, title: html.match(/<title>(.*?)<\/title>/)[1] }
  }
}

const seg = (name, choices) => `<div class="kg-seg" data-choose="${name}">${choices.map(([value, words]) => `<button type="button" data-value="${value}">${words}</button>`).join('')}</div>`
const json = (value) => JSON.stringify(value).replaceAll('<', '\\u003c')
const out = `<!DOCTYPE html>
<html lang="zh-TW">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Karyo</title>
<style>:root{color-scheme:light dark}html,body{height:100%;margin:0}body{display:flex;flex-direction:column;background:light-dark(#fbfaf8,#221f1d);color:light-dark(#24211d,#f3efe9);font:14px/1.6 Inter,"PingFang TC","Noto Sans TC","Microsoft JhengHei",system-ui,sans-serif}
.draft{display:flex;flex-wrap:wrap;align-items:center;gap:6px 14px;padding:7px 16px;background:light-dark(#dcd5cb,#262421);font-size:13px}.kg-seg{display:flex;gap:2px}
button{padding:4px 11px;border:0;border-radius:8px;background:none;color:inherit;font:inherit;cursor:pointer}button[aria-pressed="true"]{background:light-dark(#fff,#3a3632);font-weight:600}button:focus-visible{outline:2px solid #9d94f0}
iframe{flex:1;width:100%;border:0}@media(pointer:coarse){button{min-height:40px}}</style></head>
<body data-answers="What is Karyo, and how do I use it?">
<div class="draft"><b>草稿</b>${seg('page', [['', '首頁'], ['/terrarium', 'KT 框架'], ['/docs', '文件']])}${seg('lang', [['zh-TW', '繁中'], ['zh-CN', '简中'], ['en', 'English']])}${seg('theme', [['dark', '深色'], ['light', '淺色']])}</div>
<iframe title="Karyo"></iframe>
<script>
const PAGES = ${json(pages)}
const SHARED = ${json(shared)}
const LATER = '.later::before{content:attr(data-why);display:inline-block;white-space:nowrap;margin-inline-start:6px;padding:2px 8px;border-radius:99px;background:var(--kg-wash-amber);color:var(--kg-ink-amber);font-size:var(--kg-fs-micro)}'
const frame = document.querySelector('iframe')
const now = { path: location.hash.slice(1), theme: matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark' }
if (!PAGES[now.path]) now.path = '/zh-TW'
const parts = () => now.path.match(/^\\/([^/]+)(.*)$/).slice(1)
function show(place = '') {
  const page = PAGES[now.path]
  const [lang, route] = parts()
  document.documentElement.dataset.theme = now.theme
  document.documentElement.style.colorScheme = now.theme
  const styles = page.styles.map((one) => '<style>' + SHARED[one] + '</style>').join('') + '<style>' + LATER + '</style>'
  const scripts = page.scripts.map((one) => '<script type="module">' + SHARED[one].replaceAll('</script', '<\\\\/script') + '<\\/script>').join('')
  frame.srcdoc = page.html.replace('<html ', () => '<html data-theme="' + now.theme + '" ').replace('</head>', () => styles + '</head>').replace('</body>', () => scripts + '</body>')
  frame.onload = () => {
    const inside = frame.contentDocument
    inside.documentElement.dataset.theme = now.theme
    if (place) inside.getElementById(decodeURIComponent(place))?.scrollIntoView()
    inside.addEventListener('click', follow)
  }
  try { history.replaceState(null, '', '#' + now.path) } catch {}
  const chosen = { lang, theme: now.theme, page: route.startsWith('/docs') ? '/docs' : route }
  for (const group of document.querySelectorAll('[data-choose]')) for (const one of group.children) one.setAttribute('aria-pressed', one.dataset.value === chosen[group.dataset.choose])
}
function follow(event) {
  const link = event.target.closest('a[href]')
  if (!link) return
  const to = link.getAttribute('href')
  if (/^https?:/.test(to)) { link.target = '_blank'; return }
  event.preventDefault()
  const [path, place] = to.split('#')
  if (!path) return void frame.contentDocument.getElementById(decodeURIComponent(place))?.scrollIntoView()
  if (PAGES[path]) { now.path = path; show(place) }
}
document.querySelector('.draft').addEventListener('click', (event) => {
  const one = event.target.closest('[data-value]')
  if (!one) return
  const [lang, route] = parts()
  const what = one.parentElement.dataset.choose
  if (what === 'theme') now.theme = one.dataset.value
  if (what === 'page') now.path = '/' + lang + one.dataset.value
  if (what === 'lang') now.path = '/' + one.dataset.value + route
  show()
})
show()
</script>
</body></html>
`
fs.writeFileSync(process.argv[2], out)
console.log(Object.keys(pages).length, 'pages,', Math.round(out.length / 1024), 'KB')
