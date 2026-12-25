/** The page for an address that does not exist. */
import { plain, wordsFor } from '../words/index.mjs'

export function missing({ code }) {
  const t = wordsFor(code)
  const html = `<div class="site"><section class="sec begins lost"><h1>${t('missing.h')}</h1><p>${t('missing.p')}</p></section></div>`
  return { route: '/404', title: plain(t('missing.h')), description: '', noindex: true, html }
}
