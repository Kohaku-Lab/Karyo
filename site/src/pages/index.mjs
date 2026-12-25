/** Every page of the site, in every language. */
import { CODES } from '../words/index.mjs'
import { home } from './home.mjs'
import { terrarium } from './terrarium.mjs'

export const pages = CODES.flatMap((code) => [home, terrarium].map((page) => ({ code, ...page({ code }) })))
