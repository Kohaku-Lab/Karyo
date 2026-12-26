/** The front page: Karyo. What is not true yet comes through `when`. */
import { isThere, when } from '../there.mjs'
import { plain, wordsFor } from '../words/index.mjs'
import { code, coloured, copy, drawing, escape, file, foot, install, json, LINKS, parts, picture, places, section } from './bits.mjs'

const CASES = ['power', 'back', 'order', 'say', 'stop']
/** The line of the home-made loop at which each case breaks. */
const AT = { power: 1, back: 4, order: 7, say: 8, stop: 9 }
const PARTS = { queue: 'Queue', calls: 'Calls', line: 'Line', session: 'Session', storage: 'Storage', core: 'core.Core' }
const KNOWN = { pi: 'pi', claude_code: 'Claude Code', agy: 'agy' }
const EXAMPLES = ['2_tools', '3_plugin', '4_again', '6_two_agents', '7_all_your_own', '8_streaming', 'with_a_real_model']
const ROWS = ['turn', 'model', 'tools', 'long', 'many', 'screen']
const count = (text) => text.split('\n').filter((line) => line.trim()).length

const hero = (t, lang, version) => `<header class="opening"><div><h1>${t('home.h')}</h1><p>${t('home.lead')}</p><p>${t('home.what')}</p></div>
<div class="get"><div class="row">${when('pypi', install(t, 'pip install karyo'))}<a class="kg-btn" href="#first">${t('home.try')}</a></div>
${places(t, [['github', 'GitHub', LINKS.github], ['pypi', 'PyPI', LINKS.pypi], ['', t('home.start'), `/${lang}/docs`], ['', t('nav.reference'), `/${lang}/docs/reference`]])}${parts(t('home.facts', { version }))}</div></header>`

/** The words of each step, from the run that was recorded. */
function steps(t, ran) {
  let said = 0
  return ran.hero.map(([way, line, value]) => ({ way, line, text: plain(t(way === 'said' ? `step.said.${++said}` : `step.${way}`, { n: value })) }))
}

/** The code of the first screen beside the board, and the turn that was recorded. */
function player(t, lang, ran) {
  const text = file('snippets/karyo/hero.py').split('\n').slice(2).join('\n')
  const all = steps(t, ran).map((step) => ({ ...step, line: step.line - 2 }))
  const garden = `<div class="kg-pre"><header><span>garden.py</span><span class="kg-end"></span>${copy(t)}</header><pre tabindex="0" aria-label="${plain(t('code'))}"><code>${coloured(text)}</code></pre></div>`
  return `<div class="player" data-steps="${escape(JSON.stringify(all))}">${garden}<div class="stage">${picture('board', lang)}<div class="deck" role="group" aria-label="${plain(t('play.h'))}"><button type="button" class="kg-btn icon small quiet" data-do="back" aria-label="${plain(t('play.back'))}"><i class="kg-i kg-i-chevron-left"></i></button><button type="button" class="kg-btn small" data-do="play" data-pause="${plain(t('play.pause'))}">${plain(t('play.play'))}</button><button type="button" class="kg-btn icon small quiet" data-do="next" aria-label="${plain(t('play.next'))}"><i class="kg-i kg-i-chevron-right"></i></button><p>${t('play.h')}</p></div></div></div>`
}

const said = (t, [who, text]) => `<li class="by-${who}"><span>${t(`who.${who}`)}</span><p>${t(`said.${text}`)}</p></li>`
const talk = (t, rows, end = '') => `<ol class="talk">${rows.map((row) => said(t, row)).join('')}${end && `<li class="by-none"><span></span><p>${end}</p></li>`}</ol>`

/** What came of the home-made loop, and of Karyo: a picture where there is one. */
function came(t, lang, name, ran) {
  const { home, karyo } = ran.cases[name]
  if (name === 'order') {
    const long = Math.max(...home.map(([, , end]) => end))
    const bars = home.map(([call, begin, end]) => `<li class="${call.startsWith('look') ? 'look' : 'water'}" style="--from:${begin / long};--long:${(end - begin) / long}"><code>${call}</code></li>`)
    return [`<ol class="bars">${bars.join('')}</ol>`, drawing('order', lang)]
  }
  if (name === 'back') return [talk(t, home.now, t('back.none')), drawing('lines', lang)]
  if (name === 'power') return [talk(t, home, t('power.none')), drawing('power', lang)]
  if (name === 'stop') {
    const cut = home.findIndex(([, text]) => text.startsWith('[wants')) + 1
    return [`<ol class="talk">${home.slice(0, cut).map((row) => said(t, row)).join('')}<li class="by-none"><span>${t('who.tool')}</span><p>${t('stop.none')}</p></li>${home.slice(cut).map((row) => said(t, row)).join('')}</ol>`, talk(t, karyo)]
  }
  return [talk(t, home), talk(t, karyo)]
}

function breaks(t, lang, ran) {
  const lines = coloured(file('snippets/karyo/homemade.py')).split(/(?=<span class="ln")/)
  for (const [at, name] of CASES.entries()) {
    const line = AT[name] - 1
    lines[line] = lines[line].replace(/<\/span>$/, `<button type="button" class="spot" data-case="${name}" aria-label="${plain(t(`${name}.h`))}">${at + 1}</button></span>`)
  }
  const tabs = CASES.map((name, at) => `<button type="button" data-case="${name}" aria-pressed="${at === 0}"><b>${at + 1}</b>${t(`${name}.h`)}</button>`)
  const sheets = CASES.map((name, at) => {
    const [home, karyo] = came(t, lang, name, ran)
    return `<article data-case="${name}"${at ? '' : ' class="on"'}><h3>${t(`${name}.h`)}</h3><div class="two"><div><h4>${t('break.home')}</h4><p>${t(`${name}.home`)}</p>${home}</div><div class="karyo"><h4>Karyo</h4><p>${t(`${name}.karyo`)}</p><pre class="one" tabindex="0"><code>${coloured(ran.lines[name])}</code></pre>${karyo}</div></div></article>`
  })
  return section('break', t, 'break', `<div class="cases"><div class="left"><div class="kg-pre"><pre tabindex="0"><code>${lines.join('')}</code></pre></div><div class="moments" role="group" aria-label="${plain(t('break.pick'))}">${tabs.join('')}</div></div><div class="sheets">${sheets.join('')}</div></div>`)
}

/** How Karyo and the KT framework stand to each other. */
const stand = (t, lang) =>
  section(
    'stand',
    t,
    'stand',
    `<div class="mid">${picture('ground', lang)}</div><div class="bases">${['karyo', 'kt'].map((name) => `<article class="${name}"><h3>${t(`stand.${name}`)}</h3><b>${t(`stand.${name}.b`)}</b><p>${t(`stand.${name}.p`)}</p><p>${t(`stand.${name}.go`)}</p></article>`).join('')}</div>`,
    { lead: false },
  )

/** What one decides oneself, and three agents that were rebuilt so. */
function yours(t, lang) {
  const rows = ['message', 'calls', 'end', 'stop', 'told'].map((name) => `<tr><th scope="row">${t(`yours.${name}`)}</th><td>${t(`yours.${name}.you`)}</td><td data-head="${plain(t('yours.else'))}">${t(`yours.${name}.else`)}</td></tr>`)
  const known = Object.entries(KNOWN).map(([name, called]) => `<li><a href="/${lang}/docs/examples/in_the_way_of_${name}">${called}</a><span>${t(`known.${name}`)}</span></li>`)
  return section(
    'yours',
    t,
    'yours',
    `<div class="deciding"><div><div class="kg-table-wrap plain" data-answers="${plain(t('yours.h'))}"><table class="kg-table holds"><thead><tr><th></th><th>${t('yours.you')}</th><th>${t('yours.else')}</th></tr></thead><tbody>${rows.join('')}</tbody></table></div><p class="go">${t('yours.go')}</p></div>
<div class="known"><h3>${t('known.h')}</h3><p>${t('known.p')}</p><ul>${known.join('')}</ul></div></div>`,
  )
}

function pieces(t, ran) {
  const tiles = Object.entries(PARTS).map(([name, called]) => {
    const text = file(`snippets/karyo/parts/${name}.py`)
    return `<article><h3>${t(`part.${name}`)}</h3><p>${t(`part.${name}.p`)}</p>${code(t, text, { name: called, printed: ran.parts[name] })}</article>`
  })
  return section('parts', t, 'parts', `<div class="tiles">${tiles.join('')}</div>`)
}

function size(t) {
  const karyo = file('snippets/karyo/size.py')
  const kt = file('snippets/terrarium/tool.py')
  const n = count(karyo)
  const rows = ROWS.map((name) => `<tr><th scope="row">${t(`row.${name}`)}</th><td>${t(`row.${name}.k`)}</td><td>${t(`row.${name}.t`)}</td></tr>`)
  const lines = (text) => t('lines', { n: count(text) })
  return section(
    'size',
    t,
    'size',
    `<div class="sizes"><article><h3>${t('size.karyo.h')}</h3><p>${t('size.karyo.p')}</p><div class="fold">${code(t, karyo, { name: `clerk.py <small>${lines(karyo)}</small>` })}<button type="button" class="kg-btn small" data-fold="${plain(t('size.less'))}">${t('size.more', { n })}</button></div></article>
<article><h3>${t('size.kt.h')}</h3><p>${t('size.kt.p')}</p>${code(t, kt, { name: `clerk.py <small>${lines(kt)}</small>` })}<p class="hint">${t('size.folder')}</p>${code(t, file('snippets/terrarium/creatures/clerk/config.yaml'), { name: 'creatures/clerk/config.yaml', language: 'yaml' })}${code(t, file('snippets/terrarium/creatures/clerk/prompts/system.md'), { name: 'prompts/system.md', language: 'text', cls: 'wrap' })}
<p class="go">${when('kt', `${t('size.true')} `)}${t('size.go')}</p></article></div>
<div class="kg-table-wrap plain who" data-answers="${plain(t('size.table'))}"><table class="kg-table holds"><caption>${t('size.table')}</caption><thead><tr><th></th><th>Karyo</th><th>KT</th></tr></thead><tbody>${rows.join('')}</tbody></table></div>`,
  )
}

/** What Karyo costs, with the numbers of the README. */
function cost(t, costs) {
  const rows = ['step', 'piece', 'turn', 'kept', 'row', 'line'].map((name) => `<tr><td class="name">${t(`cost.${name}`)}</td><td class="num">${costs[wordsFor('en').text(`cost.${name}`)].replace(/ to /, '–')}</td></tr>`)
  return `<section class="sec cost" id="cost" aria-labelledby="cost-h"><header><h2 id="cost-h">${t('cost.h')}</h2><p>${t('cost.p')}</p></header><div class="kg-table-wrap plain" data-answers="${plain(t('cost.h'))}"><table class="kg-table"><tbody>${rows.join('')}</tbody></table></div></section>`
}

const more = (t, lang) =>
  section(
    'more',
    t,
    'more',
    `<div class="ways"><ul>${EXAMPLES.map((name) => `<li><a href="/${lang}/docs/examples/${name}">${t.text(`example.${name}`)[0]}</a><span>${t.text(`example.${name}`)[1]}</span></li>`).join('')}</ul>
<div class="docs">${['reference', 'host'].map((name) => `<a href="/${lang}/docs/${name}"><b>${t(`more.${name}`)}</b><span>${t(`more.${name}.p`)}</span></a>`).join('')}</div></div>`,
  )

export function home({ code: lang }) {
  const t = wordsFor(lang)
  const ran = json('data/ran.json')
  const { version, costs } = json('data/library.json')
  const start = section('first', t, 'first', `<div class="begin">${code(t, file('snippets/karyo/first.py'), { name: 'first.py', printed: ran.first })}</div>`, { cls: 'split', more: `<p>${t('first.go')}</p>` })
  const turn = section('turn', t, 'turn', `<div class="mid">${picture('turn', lang)}</div>`)
  const soon = isThere('pypi') ? '' : `<p class="soon">${t('home.soon')}</p>`
  const html = `<div class="site front">${soon}<div class="sec begins">${hero(t, lang, version)}${player(t, lang, ran)}</div>${stand(t, lang)}${breaks(t, lang, ran)}${yours(t, lang)}${start}${turn}${pieces(t, ran)}${size(t)}${cost(t, costs)}${more(t, lang)}${foot(t)}</div>`
  return { route: '', title: plain(t('home.title')), description: plain(t('home.description')), html }
}
