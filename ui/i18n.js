// The app's own text in the player's Language. Strings come from the app (ui/locales/<tag>.json,
// English filling any gaps); a page waits for `I18n.ready` before it draws anything.
//   Static text:  <b data-i18n="section.tree"></b>, plus data-i18n-title / -placeholder / -aria-label
//   Built in JS:  t('key', { name: value }); a plural is picked by `count`
// t() gives HTML: a string may hold <b> or <kbd>, so a page escapes the values it passes in.
const I18n = (() => {
  const { invoke } = window.__TAURI__.core
  const { listen } = window.__TAURI__.event
  let info = { lang: 'en', setting: null, system: 'en', languages: [], strings: {} }
  let rules = new Intl.PluralRules('en'), numbers = new Intl.NumberFormat('en')
  const changed = []

  function use(next) {
    info = next
    rules = new Intl.PluralRules(info.lang)
    numbers = new Intl.NumberFormat(info.lang)
    document.documentElement.lang = info.lang
    apply(document)
  }

  function t(key, vars = {}) {
    let s = info.strings[key]
    if (s && typeof s === 'object') s = s[rules.select(Number(vars.count) || 0)] ?? s.other
    if (typeof s !== 'string') return key
    return s.replace(/\{(\w+)\}/g, (m, k) => k in vars ? (typeof vars[k] === 'number' ? numbers.format(vars[k]) : String(vars[k])) : m)
  }

  const ATTRS = ['title', 'placeholder', 'aria-label']
  function apply(root) {
    root.querySelectorAll('[data-i18n]').forEach(el => { el.innerHTML = t(el.dataset.i18n) })
    for (const attr of ATTRS) {
      root.querySelectorAll(`[data-i18n-${attr}]`).forEach(el => el.setAttribute(attr, t(el.getAttribute(`data-i18n-${attr}`))))
    }
  }

  const ready = invoke('i18n').then(use, () => use(info))
  // a new Language in Settings: every window takes it at once and redraws
  listen('language', async () => {
    use(await invoke('i18n'))
    for (const fn of changed) fn()
  })

  return {
    ready, t, apply,
    get lang() { return info.lang },
    get setting() { return info.setting },
    get system() { return info.system },
    get languages() { return info.languages },
    /** Runs after the Language changes, once the new strings are in place. */
    onChange: fn => changed.push(fn),
  }
})()
const t = I18n.t
