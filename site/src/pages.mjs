/** Every page around the docs, in every language. */
import { home } from './pages/home.mjs'
import { missing } from './pages/missing.mjs'
import { terrarium } from './pages/terrarium.mjs'

export default ({ locales }) => locales.flatMap(({ code }) => [home, terrarium, missing].map((page) => ({ locale: code, script: './client/site.js', ...page({ code }) })))
