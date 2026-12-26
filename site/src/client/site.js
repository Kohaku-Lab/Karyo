import '../styles/gems.css'
import '../styles/site.css'

/** What moves on a page: the board and the graph in step with their code, the five moments, folded code, copying. */
const all = (what, where) => [...where.querySelectorAll(what)]

/** The language whose code the page shows. */
const door = () => document.documentElement.dataset.door ?? 'python'

/** Shows another one on the whole page and remembers it. What was clicked stays where it is. */
function choose(button) {
  const top = button.getBoundingClientRect().top
  document.documentElement.dataset.door = button.dataset.to
  try {
    localStorage.setItem('door', button.dataset.to)
  } catch {
    // A page that may not remember shows Python first the next time.
  }
  pressed()
  document.dispatchEvent(new Event('door'))
  scrollBy({ top: button.getBoundingClientRect().top - top, behavior: 'instant' })
}
const pressed = () => {
  for (const one of all('[data-to]', page)) one.setAttribute('aria-pressed', one.dataset.to === door())
}

/** Plays the recorded turn: a line of the code and a line of the board at a time. */
function play(box) {
  const turns = JSON.parse(box.dataset.steps)
  let steps = turns[door()]
  const button = box.querySelector('[data-do="play"]')
  const words = box.querySelector('.deck p')
  const start = [button.textContent, words.textContent]
  let at = -1
  let timer = 0
  const show = (next) => {
    at = Math.max(-1, Math.min(steps.length, next))
    const step = steps[at]
    box.classList.toggle('live', !!step)
    for (const line of all('.part > .kg-pre .ln', box)) line.classList.toggle('on', +line.dataset.line === step?.line)
    for (const line of all('[data-way]', box)) line.classList.toggle('on', line.dataset.way === step?.way)
    if (step && step.way !== steps[at - 1]?.way) drops(at)
    words.textContent = step ? step.text : start[1]
  }
  // A drop of light for each line in use, in the order in which the picture has them.
  const drops = (at) => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const number = steps.slice(0, at + 1).filter((step, i) => step.way !== steps[i - 1]?.way).length - 1
    for (const picture of all('svg', box)) {
      const beads = all('.bead', picture)
      for (const one of beads) for (const moving of one.getAnimations()) moving.cancel()
      const drop = beads[number]
      drop?.animate([{ opacity: 1 }, { opacity: 1, transform: `translate(${drop.dataset.go})` }], { duration: 1100, easing: 'ease-in-out' })
    }
  }
  const stop = () => {
    clearInterval(timer)
    timer = 0
    button.textContent = start[0]
  }
  const run = () => {
    if (at >= steps.length) at = -1
    show(at + 1)
    button.textContent = button.dataset.pause
    timer = setInterval(() => {
      show(at + 1)
      if (at >= steps.length) stop()
    }, 1700)
  }
  document.addEventListener('door', () => {
    stop()
    steps = turns[door()]
    show(at)
  })
  box.addEventListener('click', (event) => {
    const what = event.target.closest('[data-do]')?.dataset.do
    if (!what) return
    const going = timer
    stop()
    if (what === 'play' && !going) run()
    if (what === 'back') show(at - 1)
    if (what === 'next') show(at >= steps.length ? 0 : at + 1)
  })
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    const seen = new IntersectionObserver(([one]) => {
      if (!one.isIntersecting) return
      seen.disconnect()
      if (at < 0 && !timer) run()
    }, { threshold: 0.6 })
    seen.observe(box.querySelector('.stage'))
  }
}

/** Chooses one of the five moments, by its number in the code or by its name. */
function moments(box) {
  const open = (name) => {
    for (const one of all('button[data-case]', box)) one.setAttribute('aria-pressed', one.dataset.case === name)
    for (const sheet of all('article[data-case]', box)) sheet.classList.toggle('on', sheet.dataset.case === name)
    for (const line of all('.left .ln', box)) line.classList.toggle('on', !!line.querySelector(`[data-case="${name}"]`))
  }
  box.addEventListener('click', (event) => {
    const button = event.target.closest('button[data-case]')
    if (button) open(button.dataset.case)
  })
  open('power')
}

/** The graph in five moments: who is there, what is new, and the lines of code that made it so. */
function graph(box) {
  const tabs = all('[data-moment]', box)
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches
  const within = (list, name) => list.split(' ').includes(name)
  let timer = 0
  const open = (one) => {
    const name = one.dataset.moment
    const lines = one.dataset.lines.split(' ')
    for (const other of tabs) other.setAttribute('aria-pressed', other === one)
    for (const line of all('.ln', box)) line.classList.toggle('on', lines.includes(line.dataset.line))
    for (const words of all('[data-for]', box)) words.classList.toggle('on', words.dataset.for === name)
    for (const thing of all('[data-in]', box)) {
      thing.classList.toggle('here', within(thing.dataset.in, name))
      thing.classList.toggle('fresh', within(thing.dataset.new, name))
      if (still || !thing.matches('.way.here.fresh')) continue
      thing.querySelector('.drop').animate([{ offsetDistance: '0%', opacity: 1 }, { offsetDistance: '100%', opacity: 1 }], { duration: 900, delay: 'late' in thing.dataset ? 1100 : 200, easing: 'ease-in-out' })
    }
  }
  const stop = () => clearInterval(timer)
  box.classList.add('live')
  open(tabs.at(-2))
  box.addEventListener('click', (event) => {
    const one = event.target.closest('[data-moment]')
    if (!one) return
    stop()
    open(one)
  })
  if (still) return
  const seen = new IntersectionObserver(([one]) => {
    if (!one.isIntersecting) return
    seen.disconnect()
    let at = 0
    open(tabs[0])
    timer = setInterval(() => {
      open(tabs[++at])
      if (at === tabs.length - 1) stop()
    }, 3600)
  }, { threshold: 0.6 })
  seen.observe(box.querySelector('.jar'))
}

/** Shows one part of a creature at a time, and how it is written. */
function anatomy(box) {
  const open = (name) => {
    for (const one of all('button[data-part]', box)) one.setAttribute('aria-pressed', one.dataset.part === name)
    for (const card of all('article[data-part]', box)) card.classList.toggle('on', card.dataset.part === name)
  }
  box.classList.add('live')
  box.addEventListener('click', (event) => {
    const one = event.target.closest('button[data-part]')
    if (one) open(one.dataset.part)
  })
  open('tools')
}

function fold(box) {
  const button = box.querySelector('[data-fold]')
  const words = button.textContent
  box.classList.add('shut')
  button.addEventListener('click', () => {
    const shut = box.classList.toggle('shut')
    button.textContent = shut ? words : button.dataset.fold
    if (shut) box.scrollIntoView({ block: 'nearest' })
  })
}

const page = document.querySelector('.site')
document.documentElement.dataset.pointer = matchMedia('(pointer: coarse)').matches ? 'coarse' : 'fine'
all('.player[data-steps]', page).forEach(play)
all('.graph', page).forEach(graph)
all('.cases', page).forEach(moments)
all('.fold', page).forEach(fold)
all('.anatomy', page).forEach(anatomy)
pressed()
page.addEventListener('click', async (event) => {
  const other = event.target.closest('[data-to]')
  if (other) return choose(other)
  const button = event.target.closest('[data-copy-near]')
  if (!button) return
  const near = button.closest('.kg-pre, .kg-install')
  const lines = all('pre code .ln', near)
  await navigator.clipboard.writeText(lines.length ? lines.map((line) => line.textContent.trimEnd()).join('\n') : near.querySelector('span').textContent)
  const icon = button.querySelector('.kg-i')
  icon.classList.replace('kg-i-copy', 'kg-i-checkmark')
  setTimeout(() => icon.classList.replace('kg-i-checkmark', 'kg-i-copy'), 1500)
})
