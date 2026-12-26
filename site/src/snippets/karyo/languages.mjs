/**
 * The languages Karyo is used from, and where the code of each is. The page asks only here: another example is
 * another file, or another line in this one.
 *
 * `get`: how it is installed. `file(name)`: the piece `hero`, `homemade`, `cases` or `clerk`. `host`: the file that
 * its examples need besides, if any. `parts`: what can be used alone, and how it is called. `picture`: what the
 * picture of the first screen calls things, where that is not what Python calls them.
 * `subject(name)`: the piece that a page of the docs on one subject shows, or none; behind `#` a part of a file.
 *
 * In `hero`, `#= WAY` or `//= WAY` behind a line, or alone above it, says which step of the picture it does.
 */
const PYTHON = { say: 'docs/talk.py', order: 'docs/tools.py', stop: 'docs/stop.py', back: 'docs/lines.py', power: 'docs/keep.py', rules: 'docs/rules.py', queue: 'parts/queue.py' }

export default {
  python: {
    called: 'Python',
    get: 'pip install karyo',
    end: 'py',
    first: 'smallest.py',
    file: (name) => `${name === 'clerk' ? 'size' : name}.py`,
    part: (name) => `parts/${name}.py`,
    subject: (name) => PYTHON[name],
    parts: { queue: 'Queue', calls: 'Calls', line: 'Line', session: 'Session', storage: 'Storage', core: 'core.Core' },
    picture: {},
  },
  rust: {
    called: 'Rust',
    get: 'cargo add karyo',
    end: 'rs',
    first: 'smallest.rs',
    file: (name) => `rust/src/${name === 'homemade' ? '' : 'bin/'}${name}.rs`,
    host: 'rust/src/host.rs',
    part: (name) => `rust/src/bin/part_${name}.rs`,
    subject: (name) => ({ rules: 'rust/src/bin/rules.rs', queue: 'rust/src/bin/part_queue.rs' })[name] ?? `rust/src/bin/cases.rs#${name}`,
    parts: { queue: 'Queue', calls: 'Calls', line: 'Line', session: 'Session', storage: 'Storage', core: 'Core' },
    picture: { put: 'Event' },
  },
  typescript: {
    called: 'TypeScript / JS',
    get: 'npm install @kohaku-lab/karyo',
    end: 'mts',
    first: 'smallest.mts',
    file: (name) => `typescript/${name}.mts`,
    host: 'typescript/host.mts',
    part: (name) => `typescript/parts/${name}.mts`,
    subject: (name) => ({ rules: 'typescript/rules.mts', queue: '' })[name] ?? `typescript/cases.mts#${name}`,
    parts: { line: 'switch_line', storage: 'commit_rows', core: 'open()' },
    picture: { put: 'event', TurnOver: 'turn_over', AskModel: 'ask_model', MayCall: 'may_call', CallTool: 'call_tool' },
  },
}
