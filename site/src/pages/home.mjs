/** The front page: Karyo. What is not true yet comes through `when`. */
import { isThere, when } from '../there.mjs'
import { plain, wordsFor } from '../words/index.mjs'
import DOORS from '../snippets/karyo/languages.mjs'
import { marked } from '../snippets/shown.mjs'
import { by, code, coloured, doors, drawing, each, escape, file, foot, install, json, LINKS, NAMES, parts, picture, places, section } from './bits.mjs'

const CASES = ['power', 'back', 'order', 'say', 'stop']
/** The line of the home-made loop at which each case breaks, in every language. */
const AT = { power: /\bturn\(/, back: /\.(append|push)\(answer/, order: /\bfor\b.*\bcall\b/, say: /\b(result|content) = /, stop: /\.(append|push)\((\{|Said)/ }
const NAMED = /(<text[^>]*>)(put|TurnOver|AskModel|MayCall|CallTool|[^<]*Python[^<]*)<\/text>/g
const board = (t, lang) => picture('board', lang).replace(NAMED, (_, before, name) => `${before}${each((door) => DOORS[door].picture[name] ?? (name.includes('Python') && t.has(`picture.rules.${door}`) ? t(`picture.rules.${door}`) : name), 'tspan')}</text>`)
const source = (door, name, part) => marked(file(`snippets/karyo/${DOORS[door].file(name)}`), part).text
const within = (door) => (DOORS[door].host ? file(`snippets/karyo/${DOORS[door].host}`) : '')
const docs = (lang, door) => `/${lang}/docs${door === 'python' ? '' : `/${door}`}`
const KNOWN = { pi: 'pi', claude_code: 'Claude Code', agy: 'agy' }
const EXAMPLES = ['2_tools', '3_plugin', '4_again', '6_two_agents', '7_all_your_own', '8_streaming', 'with_a_real_model']
const ROWS = ['turn', 'model', 'tools', 'long', 'many', 'screen']
/** Before anything is drawn: the language that was chosen on an earlier visit. */
const CHOSEN = `<script>try{const d=localStorage.getItem('door');if(${JSON.stringify(NAMES)}.includes(d))document.documentElement.dataset.door=d}catch{}</script>`
const PLACE = { python: ['PyPI', LINKS.pypi], rust: ['crates.io', LINKS.crates], typescript: ['npm', LINKS.npm] }
const count = (text) => text.split('\n').filter((line) => line.trim()).length

const hero = (t, lang, version) => `<header class="opening"><div><h1>${t('home.h')}</h1><p>${t('home.lead')}</p><p>${t('home.what')}</p><p>${t('home.doors')}</p></div>
<div class="get">${doors(t)}<div class="row">${when('pypi', each((door) => install(t, DOORS[door].get)))}<a class="kg-btn" href="#first">${t('home.try')}</a></div>
${each((door) => `${places(t, [['github', 'GitHub', LINKS.github], ['pypi', ...PLACE[door]], ['', t('home.start'), docs(lang, door)], ['', t('nav.reference'), door === 'rust' ? LINKS.rustdoc : `/${lang}/docs/${door === 'python' ? 'reference' : 'format'}`]])}${parts(t(`home.facts.${door}`, { version }))}`)}</div></header>`

/** The file that the examples of a language need besides, folded. */
function host(t, door) {
  const text = within(door)
  if (!text) return ''
  const name = `host.${DOORS[door].end}`
  return `<p class="hint">${t('host.ready')}</p><details class="host"><summary>${t('host.h', { name, n: count(text) })}</summary><p>${t(`host.${door}`)}</p>${code(t, text, { name, language: door })}</details>`
}

/** The words of each step, from the run that was recorded, and the line of the code that does it. */
function steps(t, hero, at) {
  let said = 0
  return hero.map(([way, value]) => ({ way, line: at[way], text: plain(t(way === 'said' ? `step.said.${++said}` : `step.${way}`, { n: value })) }))
}

/** The code of the first screen beside the board, and the turn that was recorded. */
function player(t, lang, ran) {
  const pieces = Object.fromEntries(NAMES.map((door) => [door, marked(file(`snippets/karyo/${DOORS[door].file('hero')}`))]))
  const all = Object.fromEntries(NAMES.map((door) => [door, steps(t, ran[door].hero, pieces[door].at)]))
  const garden = each((door) => `<div class="part">${code(t, pieces[door].text, { name: `garden.${DOORS[door].end}`, language: door })}${host(t, door)}</div>`)
  return `<div class="player" data-steps="${escape(JSON.stringify(all))}">${garden}<div class="stage">${board(t, lang)}<div class="deck" role="group" aria-label="${plain(t('play.h'))}"><button type="button" class="kg-btn icon small quiet" data-do="back" aria-label="${plain(t('play.back'))}"><i class="kg-i kg-i-chevron-left"></i></button><button type="button" class="kg-btn small" data-do="play" data-pause="${plain(t('play.pause'))}">${plain(t('play.play'))}</button><button type="button" class="kg-btn icon small quiet" data-do="next" aria-label="${plain(t('play.next'))}"><i class="kg-i kg-i-chevron-right"></i></button><p>${t('play.h')}</p></div></div></div>`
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
  const loop = (door) => {
    const text = source(door, 'homemade')
    const lines = coloured(text, door).split(/(?=<span class="ln")/)
    for (const [at, name] of CASES.entries()) {
      const line = text.split('\n').findIndex((one) => AT[name].test(one))
      lines[line] = lines[line].replace(/<\/span>$/, `<button type="button" class="spot" data-case="${name}" aria-label="${plain(t(`${name}.h`))}">${at + 1}</button></span>`)
    }
    return `<div class="kg-pre"><pre tabindex="0"><code>${lines.join('')}</code></pre></div>`
  }
  const karyoLine = (door, name) => `<pre class="one" tabindex="0"><code>${coloured(ran[door].lines?.[name] ?? source(door, 'cases', name), door)}</code></pre>`
  const tabs = CASES.map((name, at) => `<button type="button" data-case="${name}" aria-pressed="${at === 0}"><b>${at + 1}</b>${t(`${name}.h`)}</button>`)
  const sheets = CASES.map((name, at) => {
    const [home, karyo] = came(t, lang, name, ran)
    return `<article data-case="${name}"${at ? '' : ' class="on"'}><h3>${t(`${name}.h`)}</h3><div class="two"><div><h4>${t('break.home')}</h4><p>${t(`${name}.home`)}</p>${home}</div><div class="karyo"><h4>Karyo</h4><p>${t(`${name}.karyo`)}</p>${each((door) => karyoLine(door, name))}${karyo}</div></div></article>`
  })
  return section('break', t, 'break', `<div class="cases"><div class="left">${each(loop)}<div class="moments" role="group" aria-label="${plain(t('break.pick'))}">${tabs.join('')}</div></div><div class="sheets">${sheets.join('')}</div></div>`, { more: doors(t) })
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
  const rows = ['message', 'calls', 'end', 'stop', 'told'].map((name) => `<tr><th scope="row">${t(`yours.${name}`)}</th><td>${by(t, `yours.${name}.you`)}</td><td data-head="${plain(t('yours.else'))}">${by(t, `yours.${name}.else`)}</td></tr>`)
  const known = Object.entries(KNOWN).map(([name, called]) => `<li><a href="/${lang}/docs/examples/in_the_way_of_${name}">${called}</a><span>${t(`known.${name}`)}</span></li>`)
  return section(
    'yours',
    t,
    'yours',
    `<div class="deciding"><div><div class="kg-table-wrap plain" data-answers="${plain(t('yours.h'))}"><table class="kg-table holds"><thead><tr><th></th><th>${t('yours.you')}</th><th>${t('yours.else')}</th></tr></thead><tbody>${rows.join('')}</tbody></table></div><p class="go">${t('yours.go')}</p></div>
<div class="known"><h3>${t('known.h')}</h3><p>${t('known.p')}</p><p>${t('known.in')}</p><ul>${known.join('')}</ul></div></div>`,
    { more: doors(t) },
  )
}

function pieces(t, ran) {
  const alone = (door, name) => code(t, file(`snippets/karyo/${DOORS[door].part(name)}`), { name: DOORS[door].parts[name], language: door, printed: ran[door].parts[name] })
  const word = (door, key) => t(t.has(`${key}.${door}`) ? `${key}.${door}` : key)
  const tiles = (door) => Object.keys(DOORS[door].parts).map((name) => `<article><h3>${word(door, `part.${name}`)}</h3><p>${word(door, `part.${name}.p`)}</p>${alone(door, name)}</article>`).join('')
  const rest = each((door) => (t.has(`part.rest.${door}`) ? `<p class="rest">${t(`part.rest.${door}`)}</p>` : ''))
  return section('parts', t, 'parts', `<div class="tiles">${each(tiles)}</div>${rest}`, { more: doors(t), words: (key) => by(t, key) })
}

function size(t) {
  const kt = file('snippets/terrarium/tool.py')
  const rows = ROWS.map((name) => `<tr><th scope="row">${t(`row.${name}`)}</th><td>${t(`row.${name}.k`)}</td><td>${t(`row.${name}.t`)}</td></tr>`)
  const lines = (text) => t('lines', { n: count(text) })
  return section(
    'size',
    t,
    'size',
    `<div class="sizes"><article><h3>${t('size.karyo.h')}</h3><p>${t('size.karyo.p')}</p>${each((door) => {
      const karyo = source(door, 'clerk')
      return `<div class="fold">${code(t, karyo, { name: `clerk.${DOORS[door].end} <small>${lines(karyo)}</small>`, language: door })}<button type="button" class="kg-btn small" data-fold="${plain(t('size.less'))}">${t('size.more', { n: count(karyo) })}</button></div>${within(door) ? `<p class="hint">${t('size.host', { name: `host.${DOORS[door].end}` })}</p>` : ''}`
    })}</article>
<article><h3>${t('size.kt.h')}</h3><p>${t('size.kt.p')}</p>${code(t, kt, { name: `clerk.py <small>${lines(kt)}</small>` })}<p class="hint">${t('size.folder')}</p>${code(t, file('snippets/terrarium/creatures/clerk/config.yaml'), { name: 'creatures/clerk/config.yaml', language: 'yaml' })}${code(t, file('snippets/terrarium/creatures/clerk/prompts/system.md'), { name: 'prompts/system.md', language: 'text', cls: 'wrap' })}
<p class="go">${when('kt', `${t('size.true')} `)}${t('size.go')}</p></article></div>
<div class="kg-table-wrap plain who" data-answers="${plain(t('size.table'))}"><table class="kg-table holds"><caption>${t('size.table')}</caption><thead><tr><th></th><th>Karyo</th><th>KT</th></tr></thead><tbody>${rows.join('')}</tbody></table></div>`,
    { more: doors(t) },
  )
}

/** Where each language runs, what is there, and what goes in and out. */
function languages(t, lang) {
  const to = (what, words, address) => when(what, `<a href="${address}">${words}</a>`)
  const kinds = {
    python: [DOORS.python.get, to('pypi', 'PyPI', LINKS.pypi), `<a href="${docs(lang, 'python')}">${t('nav.docs')}</a>`],
    rust: [DOORS.rust.get, to('pypi', 'crates.io', LINKS.crates), to('pypi', 'docs.rs', LINKS.rustdoc), `<a href="${docs(lang, 'rust')}">${t('nav.docs')}</a>`],
    typescript: [DOORS.typescript.get, to('pypi', 'npm', LINKS.npm), `<a href="${docs(lang, 'typescript')}">${t('nav.docs')}</a>`],
    c: ['', `<a href="${docs(lang, 'c')}">${t('nav.docs')}</a>`],
  }
  const cards = Object.entries(kinds).map(([name, [get, ...links]]) => {
    const rows = ['has', 'runs', 'pass'].map((key) => `<dt>${t(`lang.${key}`)}</dt><dd>${t(`lang.${name}.${key}`)}</dd>`)
    return `<article><h3>${t(`lang.${name}`)}</h3>${get ? when('pypi', install(t, get)) : when('github', `<a class="kg-btn" href="${LINKS.releases}">${t('lang.c.files')}</a>`)}<dl>${rows.join('')}</dl><p class="places">${links.join('')}</p></article>`
  })
  return section('which', t, 'lang', `<div class="langs">${cards.join('')}</div>`)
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
<div class="docs">${['reference', 'rust', 'typescript', 'c', 'host'].map((name) => `<a href="/${lang}/docs/${name}"><b>${t(`more.${name}`)}</b><span>${t(`more.${name}.p`)}</span></a>`).join('')}</div></div>`,
  )

export function home({ code: lang }) {
  const t = wordsFor(lang)
  const ran = json('data/ran.json')
  const { version, costs } = json('data/library.json')
  const start = section('first', t, 'first', `<div class="begin">${each((door) => code(t, ran[door].first.code, { name: `smallest.${DOORS[door].end}`, language: door, printed: ran[door].first.printed }))}</div>`, { cls: 'split', more: `<p>${by(t, 'first.how')}</p><p>${by(t, 'first.go')}</p>${doors(t)}` })
  const turn = section('turn', t, 'turn', `<div class="mid">${picture('turn', lang)}</div>`)
  const soon = isThere('pypi') ? '' : `<p class="soon">${t('home.soon')}</p>`
  const html = `${CHOSEN}<div class="site front">${soon}<div class="sec begins">${hero(t, lang, version)}${player(t, lang, ran)}</div>${languages(t, lang)}${stand(t, lang)}${breaks(t, lang, ran)}${yours(t, lang)}${start}${turn}${pieces(t, ran)}${size(t)}${cost(t, costs)}${more(t, lang)}${foot(t)}</div>`
  return { route: '', title: `Karyo${lang === 'en' ? ': ' : '：'}${plain(t('home.h')).replace(/[.。]$/, '')}`, description: plain(t('home.description')), html }
}
