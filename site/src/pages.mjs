/** Every page around the docs, in every language. */
import fs from 'node:fs'
import { home } from './pages/home.mjs'
import { missing } from './pages/missing.mjs'
import { terrarium } from './pages/terrarium.mjs'

const drawn = new URL('../drawn/', import.meta.url)

/** Pictures for phones, which the docs name in an attribute that the build does not follow. */
const phones = (asset) => fs.readdirSync(drawn).filter((name) => name.includes('-tall-')).forEach((name) => asset(`../drawn/${name}`))

export default ({ locales, asset }) => (phones(asset), locales.flatMap(({ code }) => [home, terrarium, missing].map((page) => ({ locale: code, script: './client/site.js', ...page({ code }) }))))
