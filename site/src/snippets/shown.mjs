/**
 * The part of a piece of code between `#: NAME` and `#: end`, or `//:` in Rust and TypeScript, without its
 * indentation; what stands between `skip` and `end` in it is left out. Without such a part, all of `text`.
 */
export function shown(text, name) {
  return marked(text, name).text
}

/** The same with `at`: the number of the line that each `#= WAY` or `//= WAY` marks, behind it or alone above it. */
export function marked(text, name = 'show') {
  const mark = (line) => line.match(/^\s*(?:#|\/\/): (\w+)$/)?.[1]
  const all = text.split('\n')
  const from = all.findIndex((line) => mark(line) === name)
  const lines = []
  let skips = false
  for (const line of all.slice(from + 1)) {
    const word = from < 0 ? undefined : mark(line)
    if (word === 'end' && !skips) break
    if (word) skips = word === 'skip'
    else if (!skips) lines.push(line)
  }
  const out = []
  const at = {}
  for (const line of lines) {
    const [, code, ways] = line.match(/^(.*?)\s*(?:#|\/\/)= ([\w ]+)$/) ?? [, line, '']
    if (code.trim() || !ways) out.push(code)
    for (const way of ways.split(' ').filter(Boolean)) at[way] = out.length + (code.trim() ? 0 : 1)
  }
  const indent = Math.min(...out.filter((line) => line.trim()).map((line) => line.search(/\S/)))
  return { text: out.map((line) => line.slice(indent)).join('\n').trimEnd(), at }
}
