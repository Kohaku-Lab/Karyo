// The whole site: the docs of Karyo, and around them the pages of src/pages.mjs.
// tools/docs.mjs writes the Markdown into .docs/ first.

import { existsSync } from 'node:fs'
import { LINKS } from './src/pages/bits.mjs'
import { isThere } from './src/there.mjs'
import { plain, wordsFor } from './src/words/index.mjs'
import library from './src/data/library.json' with { type: 'json' }

const LANGUAGES = { en: 'English', 'zh-TW': '繁體中文', 'zh-CN': '简体中文' }

/** The same tree in every language, without the pages that have no file in it. */
function sidebar(t, code) {
  const word = (key) => plain(t(key))
  const there = (file) => existsSync(new URL(`./.docs/${code}/${file}`, import.meta.url))
  return [
    { text: word('side.start'), items: ['README.md', 'choices.md'] },
    { text: word('side.subjects'), items: ['messages.md', 'calls.md', 'stop.md', 'lines.md', 'sessions.md', 'rules.md', 'parts.md'] },
    { text: word('side.languages'), items: ['rust.md', 'typescript.md', 'c.md'] },
    { text: word('side.examples'), items: [...library.examples.map(({ name }) => `examples/${name}.md`), 'examples/helpers.md'] },
    { text: word('side.host'), items: ['host.md', 'format.md'].filter(there) },
    { text: word('side.reference'), items: [{ file: 'reference/README.md', text: 'creature' }, { file: 'reference/core.md', text: 'creature.core' }] },
  ]
}

function settings(code) {
  const t = wordsFor(code)
  const nav = [
    { text: 'Karyo', href: '/{locale}' },
    { text: plain(t('nav.kt')), href: '/{locale}/terrarium' },
    { text: plain(t('nav.docs')), href: '/{locale}/docs', current: true },
    ...(isThere('github') ? [{ text: 'GitHub', href: LINKS.github }] : []),
    { text: plain(t('nav.app')), href: LINKS.app },
  ]
  return {
    label: LANGUAGES[code],
    docsSubdir: code,
    homePage: 'README.md',
    ui: code,
    site: {
      title: 'Karyo',
      description: plain(t('home.description')),
      wordmark: [{ text: 'Karyo', tone: 'plain' }],
      logo: './src/pictures/mark-small.svg',
      favicon: './src/pictures/mark-small.svg',
      image: `./src/pictures/card-${code}.png`,
      homeUrl: '/{locale}',
      nav,
    },
    sidebar: sidebar(t, code),
  }
}

export default {
  docsDir: './.docs',
  projectRoot: '.',
  url: 'https://karyo.kohaku-lab.org',
  pages: './src/pages.mjs',
  defaultLocale: 'en',
  missingTranslation: 'fallback',
  markdown: { stripTitleHeading: true },
  locales: Object.fromEntries(Object.keys(LANGUAGES).map((code) => [code, settings(code)])),
}
