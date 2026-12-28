/** KohakuTerrarium as a framework: the graph first, then what it is made of. */
import { isThere, when } from '../there.mjs'
import { plain, wordsFor } from '../words/index.mjs'
import { code, file, foot, install, json, LINKS, parts, places, section } from './bits.mjs'
import { anatomy } from './terrarium/anatomy.mjs'
import { board, computers } from './terrarium/board.mjs'

const DOCS = ['programmatic-usage', 'creatures', 'terrariums', 'composition', 'plugins', 'sessions', 'serving', 'laboratory']
const MOMENTS = ['talk', 'join', 'wire', 'helper', 'leave']
const OPERATORS = [['>>', 'then'], ['&', 'both'], ['|', 'else'], ['* 3', 'again']]
const snippet = (name) => file(`snippets/terrarium/${name}`)

/** Code whose lines end in `#: moment`: the lines without these marks, and which of them belong to a moment. */
function marked(text) {
  const of = {}
  const lines = text.split('\n').map((line, at) => {
    const [, own, name] = line.match(/^(.*?)(?:  #: (\w+))?$/)
    if (name) (of[name] ??= []).push(at + 1)
    return own
  })
  return { text: lines.join('\n'), of }
}

/** The graph beside its code, in five moments. */
function graph(t, printed) {
  const { text, of } = marked(snippet('graph.py'))
  const tabs = MOMENTS.map((name, at) => `<button type="button" data-moment="${name}" data-lines="${of[name].join(' ')}" aria-pressed="false"><b>${at + 1}</b>${t(`graph.${name}`)}</button>`)
  const sheets = MOMENTS.map((name) => `<p data-for="${name}"><b>${t(`graph.${name}`)}</b> ${t(`graph.${name}.p`)}</p>`)
  return `<section class="graph" aria-labelledby="graph-h"><h2 id="graph-h">${t('graph.h')}</h2><div class="picture">${board(t)}<div class="told">${sheets.join('')}</div><div class="moments" role="group" aria-label="${plain(t('graph.pick'))}">${tabs.join('')}</div></div>
<div class="beside">${code(t, text, { name: 'team.py', printed: printed.graph })}<p class="go">${t('graph.go')}</p></div></section>`
}

const opening = (t, lang) => `<header class="opening"><div><h1>${t('kt.h')}</h1><p>${t('kt.lead')}</p></div>
<div class="get"><div class="row">${when('kt', install(t, 'pip install kohakuterrarium'))}</div>
${places(t, [['', 'GitHub', LINKS.kt], ['', 'PyPI', 'https://pypi.org/project/kohakuterrarium/'], ['', t('nav.docs'), `${LINKS.app}/${lang}/docs`]])}${parts(t('kt.facts'))}${when('kt', `<p class="facts">${t('kt.on')}</p>`)}</div></header>`

export function terrarium({ code: lang }) {
  const t = wordsFor(lang)
  const printed = json('data/printed.json').jobs
  const python = (name) => code(t, snippet(`${name}.py`), { name: `${name}.py`, printed: printed[name] })
  const three = ['tool', 'two'].map((name) => `<article><h3>${t(`three.${name}.h`)}</h3><p>${t(`three.${name}.p`)}</p>${python(name)}</article>`)
  const algebra = `<article class="algebra"><div><h3>${t('three.chain.h')}</h3><p>${t('three.chain.p')}</p><dl>${OPERATORS.map(([sign, name]) => `<dt><code>${sign.replace('&', '&amp;').replaceAll('>', '&gt;')}</code></dt><dd>${t(`op.${name}`)}</dd>`).join('')}</dl><p class="go">${t('op.go')}</p></div>${python('chain')}</article>`
  const later = `<div class="halves"><ul class="points">${['branch', 'search', 'kept'].map((name) => `<li>${t(`later.${name}`)}</li>`).join('')}<li>${t('later.go')}</li></ul>${python('later')}</div>`
  const shipped = ['permgate', 'sandbox', 'budget'].map((name) => `<dt><code>${name}</code></dt><dd>${t(`plugin.${name}`)}</dd>`)
  const plugin = `<div class="halves"><div class="points"><h3>${t('plugin.where')}</h3><p>${t('plugin.where.p')}</p><h3>${t('plugin.there')}</h3><dl>${shipped.join('')}</dl><p>${t('plugin.go')}</p></div>${python('plugin')}</div>`
  const serve = `<div class="sizes"><article><h3>${t('serve.service')}</h3>${python('service')}</article><article><h3>${t('serve.http')}</h3><p>${t('serve.http.p')}</p>${code(t, snippet('http.mjs'), { name: 'ask.mjs', language: 'js', printed: printed.http })}</article></div><p class="go">${t('serve.mcp')}</p>`
  const shell = `# ${plain(t('lab.host'))}\nkt host\n\n# ${plain(t('lab.client'))}\nkt lab-client --host ws://192.168.1.10:8100 --name gpu --token=…`
  const lab = `<div class="halves"><div>${computers(t)}</div><div>${code(t, shell, { name: 'shell', language: 'shell' })}<p class="go">${t('lab.note')} ${t('lab.go')}</p></div></div>`
  const soon = isThere('kt') ? '' : `<p class="soon">${t('kt.soon')}</p>`
  const html = `<div class="site terrarium">${soon}<div class="sec begins">${opening(t, lang)}${graph(t, printed)}</div>
${section('three', t, 'three', `<div class="tiles">${three.join('')}${algebra}</div>`)}
${section('body', t, 'body', anatomy(t, lang))}
${section('later', t, 'later', later)}
${section('plugin', t, 'plugin', plugin)}
${section('serve', t, 'serve', serve)}
${section('lab', t, 'lab', lab)}
${section('docs', t, 'docs', `<ul class="shelf">${DOCS.map((name) => `<li><a href="${LINKS.app}/${lang}/docs/guides/${name}">${t(`doc.${name}`)}</a></li>`).join('')}</ul>`)}${foot(t)}</div>`
  return { route: '/terrarium', title: plain(t('kt.title')), description: plain(t('kt.lead')), html }
}
