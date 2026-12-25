/** A creature as a structure: what goes in, the body, what comes out. One part at a time shows how it is written. */
import { file, code, LINKS } from '../bits.mjs'

/** Where the docs of KT describe each part. */
const DOCS = {
  prompt: 'guides/creatures',
  controller: 'guides/configuration',
  plugins: 'guides/plugins',
  tools: 'tutorials/first-custom-tool',
  subagents: 'guides/sub-agents',
  memory: 'guides/sessions',
  session: 'guides/sessions',
  input: 'guides/custom-modules',
  triggers: 'guides/custom-modules',
  output: 'guides/custom-modules',
}
const BODY = ['prompt', 'controller', 'plugins', 'tools', 'subagents', 'memory', 'session']
const SESSION = 'await engine.add_creature("creatures/clerk", session="clerk.kohakutr")'

/** The lines of each part in the config: they begin at `#: part`. */
function lines() {
  const of = {}
  let part = ''
  for (const line of file('snippets/terrarium/creatures/whole/config.yaml').split('\n')) {
    if (line.startsWith('#: ')) of[(part = line.slice(3))] = []
    else if (part) of[part].push(line)
  }
  return of
}

export function anatomy(t, lang) {
  const of = lines()
  const part = (name) => `<button type="button" class="part p-${name}" data-part="${name}" aria-pressed="false">${t(`body.${name}`)}</button>`
  const cell = `<div class="cell" role="group" aria-label="${t('body.pick')}"><div class="ins">${part('input')}${part('triggers')}</div><div class="body">${BODY.map(part).join('')}</div><div class="outs">${part('output')}</div></div>`
  const cards = Object.keys(DOCS).map((name) => {
    const written = name === 'session' ? code(t, SESSION, { name: 'Python', cls: 'wrap' }) : code(t, of[name].join('\n'), { name: 'config.yaml', language: 'yaml' })
    return `<article data-part="${name}"><h3>${t(`body.${name}`)}</h3><p>${t(`body.${name}.p`)}</p>${written}<p class="go"><a href="${LINKS.app}/${lang}/docs/${DOCS[name]}">${t('body.go')}</a></p></article>`
  })
  return `<div class="anatomy">${cell}<div class="cards">${cards.join('')}</div></div>`
}
