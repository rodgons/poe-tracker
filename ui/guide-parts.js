// Draws Leveling guide lines for the Guide panel and the Main window's Guide section.
// Each fragment kind has an icon or a type style as well as a colour, never colour alone.
window.GuideParts = (() => {
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]))
  // drawn icons (icons.js), not font glyphs, which some system fonts lack
  const kinds = { kill: 'kill', quest: 'quest', waypoint: 'waypoint', waypoint_get: 'waypoint', logout: 'logout', portal: 'portal', trial: 'trial', ascend: 'trial', crafting: 'crafting' }
  const icon = kind => kinds[kind] && window.Icons ? `${Icons.icon(kinds[kind])}${kind === 'waypoint_get' ? '<b class="g-new">+</b>' : ''} ` : ''
  // a Level target against the Character's level: behind below its whole level, ahead past
  // it (11.5 counts 11 and 12 as on target). Advice only.
  function target(p, level) {
    const want = Number(p.text), lo = Math.floor(want), hi = Math.ceil(want)
    const label = t('guide.levelTarget', { level: esc(p.text) })
    if (level == null) return `<span class="g-level">${label}</span>`
    const [cls, mark] = level < lo ? ['behind', '▼'] : level > hi ? ['ahead', '▲'] : ['on', '●']
    return `<span class="g-level ${cls}" title="${t(`guide.level.${cls}`, { level })}"><i aria-hidden="true">${mark}</i>${label}</span>`
  }
  function part(p, level) {
    if (p.kind === 'text') return esc(p.text)
    if (p.kind === 'level') return target(p, level)
    // a compass direction in degrees, as exile-leveling writes it: 0 is up (north), 90 right
    if (p.kind === 'dir') return `<span class="g-dir" style="transform:rotate(${Number(p.text) - 90}deg)" role="img" aria-label="${esc(p.text)}°">➜</span>`
    return `<span class="g-${esc(p.kind)}">${icon(p.kind)}${esc(p.text)}</span>`
  }
  // `level`: the Character's, to judge Level targets by (null when unknown)
  const line = (parts, level) => parts.map(p => part(p, level)).join('')
  // the tag before an Optional line, which the pages also dim
  const optional = l => l.optional ? `<span class="g-opt">${t('guide.optional')}</span> ` : ''
  // what a quest hand-in on the line gives the Character: passive points, respec points
  const reward = l => (l.points ? ` <span class="g-reward">${t('guide.points', { count: l.points })}</span>` : '')
    + (l.respec ? ` <span class="g-reward respec">${t('guide.respec')}</span>` : '')
  // the heading of a step spent in town
  const town = s => s.town_visit ? `<div class="g-town">${t('guide.townVisit', { n: s.town_visit })}</div>` : ''
  // the Build's gems at a quest hand-in: ★ take as the reward, $ buy from the NPC.
  // The name copies for the game's search; ✓ when the Character already has it socketed.
  const gem = g => `<span class="g-gem ${g.buy ? 'buy' : 'take'}${g.socketed ? ' have' : ''}"><i aria-hidden="true">${g.buy ? '$' : '★'}</i>${t(g.buy ? 'guide.buy' : 'guide.take', { gem: `<span class="gcopy" role="button" tabindex="0" data-copy="${esc(g.name)}" title="${t('guide.clickToCopy')}">${esc(g.name)}</span>` })} <small>${esc(g.npc)}</small>${g.socketed ? ` <b title="${t('guide.socketed')}">✓</b>` : ''}</span>`
  const gems = list => list.length ? `<div class="g-gems">${list.map(gem).join('')}</div>` : ''
  // searches for the NPC's shop window that find every gem to buy on the line; click to copy
  const shop = l => (l.shop || []).map((q, i, all) => `<div class="g-shop"><span class="gcopy" role="button" tabindex="0" data-copy="${esc(q)}" title="${t('guide.shop.hint')}">${t(all.length > 1 ? 'guide.shop.part' : 'guide.shop', { n: i + 1 })}</span> <code>${esc(q)}</code></div>`).join('')

  // ---- the run's numbers: play time, passive points, resistances ----
  const pad = n => String(n).padStart(2, '0')
  const clock = secs => {
    const s = Math.max(0, Math.floor(secs)), h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60)
    return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`
  }
  // counting on from the last area change while the game runs, up to what counts as a break
  const playedNow = tm => tm ? tm.played + (tm.since ? Math.min(Math.max(0, Date.now() / 1000 - tm.since), tm.break_secs) : 0) : 0
  const timer = v => v.timer ? `<span class="g-timer" title="${t('guide.timer.title', { minutes: Math.round(v.timer.break_secs / 60) })}">${window.Icons ? Icons.icon('clock') : ''} <span class="g-clock">${clock(playedNow(v.timer))}</span></span>` : ''
  // keeps every play-time clock on the page counting, from the view `get` returns
  const runClock = get => setInterval(() => {
    const tm = get()?.timer
    if (tm?.since) document.querySelectorAll('.g-clock').forEach(el => { el.textContent = clock(playedNow(tm)) })
  }, 1000)
  // one act's time against the fastest it ever took
  const actTime = (v, act) => {
    const a = v.timer?.acts.find(([n]) => n === act)
    if (!a) return ''
    const [, took, best] = a
    const mark = best != null && took <= best ? ` <b>${t('guide.timer.best')}</b>` : best != null ? ` · ${t('guide.timer.bestWas', { time: clock(best) })}` : ''
    return `<small class="g-split">${window.Icons ? Icons.icon('clock') : ''} ${clock(took)}${mark}</small>`
  }
  // passive points on the tree against what the level and the quests so far give
  function points(v) {
    const p = v.points
    if (!p) return ''
    const want = p.levels + p.quests
    const cls = p.tree < want ? 'off' : p.tree === want ? 'ok' : ''
    const mark = p.tree < want ? '▼' : p.tree === want ? '●' : ''
    return `<span class="g-pts ${cls}" title="${t('guide.pts.title', { levels: p.levels, quests: p.quests, want, tree: p.tree })}">${mark} ${t('guide.pts', { tree: p.tree, want })}</span>`
  }
  // the worn gear's resistances with Kitava's penalty; elemental ones under 75% marked
  function resists(v) {
    const r = v.resists
    if (!r) return ''
    const names = ['fire', 'cold', 'lightning', 'chaos']
    const cells = r.gear.map((g, i) => {
      const x = g - r.penalty, low = i < 3 && x < 75
      return `<span class="g-res ${names[i]}${low ? ' low' : ''}">${low ? '▼' : ''}${t(`guide.res.${names[i]}`, { value: x })}</span>`
    }).join(' ')
    const key = r.upcoming ? 'guide.res.after' : 'guide.res.now'
    return `<span class="g-resists" title="${t(`${key}.title`, { penalty: r.penalty })}">${t(key, { penalty: r.penalty })} ${cells}</span>`
  }
  const stats = v => {
    const all = [timer(v), points(v), resists(v)].filter(Boolean)
    return all.length ? `<div class="g-stats">${all.join('')}</div>` : ''
  }
  // the Character levels that get full experience in this area (within 3 + level/16 of it),
  // and where the Character's level sits: under it, in it or over it
  function exp(v) {
    if (v.area_level == null || !v.exp_levels) return ''
    const [lo, hi] = v.exp_levels, L = v.level
    const title = t('guide.exp.title', { area: v.area_level, lo, hi })
    if (L == null) return `<span class="g-exp unknown" title="${title}">${t('guide.exp.ok', { lo, hi })}</span>`
    if (L < lo) return `<span class="g-exp off" title="${title}">▼ ${t('guide.exp.under', { count: lo - L, lo })}</span>`
    if (L > hi) return `<span class="g-exp off" title="${title}">▲ ${t('guide.exp.over', { count: L - hi, hi })}</span>`
    return `<span class="g-exp" title="${title}">● ${t('guide.exp.ok', { lo, hi })}</span>`
  }
  // the shared look of the fragments, in each page's own tokens
  const css = `
    .g-kill { color: var(--kill); font-weight: 600; }
    .g-enter { color: var(--alloc); font-weight: 600; }
    .g-quest { color: var(--next); font-weight: 600; }
    .g-waypoint, .g-waypoint_get, .g-logout, .g-portal, .g-trial, .g-ascend, .g-crafting, .g-area { font-weight: 600; }
    .g-npc { font-weight: 600; }
    .g-quest_text, .g-generic, .g-arena { color: var(--item); font-style: italic; }
    .g-dir { display: inline-block; color: var(--alloc); }
    .g-new { font-weight: 700; margin-left: -1px; }
    .g-gems { padding-left: 18px; margin-top: 2px; display: flex; flex-wrap: wrap; gap: 2px 14px; font-size: .92em; }
    .g-gem i { font-style: normal; display: inline-block; width: 14px; text-align: center; font-weight: 700; }
    .g-gem.take, .g-gem.take i { color: var(--alloc); }
    .g-gem.buy i { color: var(--next); }
    .g-gem small { color: var(--plan); }
    .g-gem.have { opacity: .6; }
    .g-gem b { color: var(--ok); }
    .gcopy { cursor: copy; border-radius: 3px; }
    .gcopy:hover { color: var(--alloc); text-decoration: underline dotted; text-underline-offset: 3px; }
    .gcopy:focus-visible { outline: 2px solid var(--alloc); outline-offset: 1px; }
    .g-copied { margin-left: 6px; font: 600 12px var(--body); color: var(--alloc); }
    .g-exp { font: 600 12.5px var(--body); font-variant-numeric: tabular-nums; white-space: nowrap; color: var(--ok); }
    .g-exp.off { color: var(--refund); }
    .g-exp.unknown { color: inherit; opacity: .8; }
    .g-level { font-weight: 600; white-space: nowrap; font-variant-numeric: tabular-nums; }
    .g-level i { font-style: normal; margin-right: 4px; }
    .g-level.on, .g-level.ahead { color: var(--ok); }
    .g-level.behind { color: var(--refund); }
    .g-reward { font: 600 .82em var(--body); white-space: nowrap; color: var(--ok); }
    .g-reward::before { content: '+ '; }
    .g-reward.respec { color: var(--plan); }
    .g-reward.respec::before { content: '↺ '; }
    .g-opt { font: 600 .78em var(--body); letter-spacing: .04em; text-transform: uppercase; color: var(--plan);
      border: 1px solid currentColor; border-radius: 4px; padding: 0 4px; vertical-align: .08em; }
    .g-optional { opacity: .7; }
    .g-shop { padding-left: 18px; font-size: .9em; }
    .g-shop .gcopy { font-weight: 600; color: var(--next); }
    .g-shop code { font: 12px ui-monospace, monospace; opacity: .8; overflow-wrap: anywhere; }
    .g-stats { display: flex; flex-wrap: wrap; gap: 2px 14px; margin: 6px 0 2px; font: 600 12.5px var(--body); font-variant-numeric: tabular-nums; }
    .g-stats i { font-style: normal; }
    .g-pts.ok { color: var(--ok); }
    .g-pts.off, .g-res.low { color: var(--refund); }
    .g-res { white-space: nowrap; }
    .g-split { font: 600 .8em var(--body); color: var(--plan); margin-left: 8px; font-variant-numeric: tabular-nums; letter-spacing: 0; text-transform: none; }
    .g-split b { color: var(--ok); }
    .g-town { font: 700 .78em var(--body); letter-spacing: .06em; text-transform: uppercase; color: var(--alloc); margin-bottom: 1px; }`
  // click (or Enter on) a gem name: copy it through the app, which can write the
  // clipboard when the page has no focus, and say so beside the name for a moment
  function copyOnClick(root) {
    const copy = async el => {
      let ok = true
      try { await window.__TAURI__.core.invoke('copy_text', { text: el.dataset.copy }) } catch { ok = false }
      el.parentElement.querySelector('.g-copied')?.remove()
      el.insertAdjacentHTML('afterend', `<span class="g-copied" role="status">${t(ok ? 'guide.copied' : 'guide.copyFailed')}</span>`)
      const badge = el.nextElementSibling
      setTimeout(() => badge?.remove(), 1400)
    }
    root.addEventListener('click', e => {
      const el = e.target.closest('.gcopy')
      if (el) { e.stopPropagation(); copy(el) }
    }, true)
    root.addEventListener('keydown', e => {
      const el = e.target.closest?.('.gcopy')
      if (el && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); e.stopPropagation(); copy(el) }
    }, true)
  }
  return { esc, line, optional, reward, town, gems, shop, exp, stats, actTime, runClock, css, copyOnClick }
})()
