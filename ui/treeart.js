// The passive tree in GGG's own art, for the Main window's Tree section only: a canvas under the
// Mini-tree's SVG, which keeps the badges, Refund crosses, names and the mouse. Where things go comes
// from tree-art.json (scripts/extract_tree_art.py); the sprite sheets load from GGG's image server
// and are never bundled (PRODUCT.md). Until they load, or when they can't, the page draws the plain
// Mini-tree instead.
const TreeArt = (() => {
  let art = null
  const sheets = {}
  let loading = null
  let parsed = null

  /** The layout file alone, once (null when it can't load): the build banner reads its portraits. */
  function layout() {
    parsed ??= fetch('tree-art.json')
      .then(r => r.ok ? r.json() : Promise.reject(new Error(r.status)))
      .catch(() => null)
    return parsed
  }

  /** Loads the layout and every sheet once; resolves true when the art can be drawn. */
  function load() {
    loading ??= layout()
      .then(a => a ? a : Promise.reject(new Error('no layout')))
      .then(a => Promise.all(Object.entries(a.sheets).map(([key, url]) => new Promise((ok, fail) => {
        const img = new Image()
        img.onload = () => { sheets[key] = img; ok() }
        img.onerror = fail
        img.src = url
      }))).then(() => { art = a; return true }))
      .catch(() => false)
    return loading
  }
  const ready = () => art !== null

  // which frame a node wears: GGG's three, unallocated, can allocate, allocated
  const FRAMES = {
    s: ['PSSkillFrame', 'PSSkillFrameHighlighted', 'PSSkillFrameActive'],
    n: ['NotableFrameUnallocated', 'NotableFrameCanAllocate', 'NotableFrameAllocated'],
    k: ['KeystoneFrameUnallocated', 'KeystoneFrameCanAllocate', 'KeystoneFrameAllocated'],
    j: ['JewelFrameUnallocated', 'JewelFrameCanAllocate', 'JewelFrameAllocated'],
  }
  // a Mini-tree state as the game would show it: lit icon or not, and which frame
  const LOOK = {
    alloc: { lit: true, frame: 2 },
    refund: { lit: true, frame: 2 },
    next: { lit: true, frame: 1 },
    plan: { lit: false, frame: 1 },
    other: { lit: false, frame: 0 },
  }
  const taken = s => s === 'alloc' || s === 'refund'

  function sprite(ctx, r, cx, cy, flip = false) {
    const [key, sx, sy, sw, sh] = art.rects[r]
    const w = sw / art.zoom, h = sh / art.zoom
    if (!flip) return ctx.drawImage(sheets[key], sx, sy, sw, sh, cx - w / 2, cy - h / 2, w, h)
    ctx.save(); ctx.translate(cx, cy); ctx.scale(1, -1)
    ctx.drawImage(sheets[key], sx, sy, sw, sh, -w / 2, -h / 2, w, h)
    ctx.restore()
  }

  /** Draws the tree into `canvas` for the Mini-tree's last `frame` ({x0, y0, w, h}), each node in its
   *  state from `states` (id → "alloc", "refund", "next", "plan"; anything else is unchosen). */
  function draw(canvas, frame, states) {
    if (!art || !frame) return
    const css = getComputedStyle(canvas)
    const dpr = window.devicePixelRatio || 1
    const cw = Math.max(1, Math.round(canvas.clientWidth * dpr)), ch = Math.max(1, Math.round(canvas.clientHeight * dpr))
    if (canvas.width !== cw || canvas.height !== ch) { canvas.width = cw; canvas.height = ch }
    const ctx = canvas.getContext('2d')
    const k = cw / frame.w, px = 1 / k
    ctx.setTransform(k, 0, 0, k, -frame.x0 * k, -frame.y0 * k)
    ctx.imageSmoothingQuality = 'high'
    const m = 400 // world units past the frame's edge, so half-shown art still draws
    const x0 = frame.x0 - m, y0 = frame.y0 - m, x1 = frame.x0 + frame.w + m, y1 = frame.y0 + frame.h + m
    const inside = (x, y) => x >= x0 && x <= x1 && y >= y0 && y <= y1
    const state = id => states.get(id) || 'other'

    // the stone backdrop, tiled at the sheet's scale
    ctx.fillStyle = css.getPropertyValue('--scene') || '#0b0a08'
    ctx.fillRect(frame.x0, frame.y0, frame.w, frame.h)
    const [bgKey] = art.rects[art.named.Background2]
    const tile = ctx.createPattern(sheets[bgKey], 'repeat')
    tile.setTransform(new DOMMatrix([1 / art.zoom, 0, 0, 1 / art.zoom, 0, 0]))
    ctx.fillStyle = tile
    ctx.fillRect(frame.x0, frame.y0, frame.w, frame.h)

    // group backgrounds: a half image sits above its centre and is mirrored below it
    for (const [gx, gy, r, half] of art.groups) {
      if (!inside(gx, gy)) continue
      if (!half) { sprite(ctx, r, gx, gy); continue }
      const h = art.rects[r][4] / art.zoom
      sprite(ctx, r, gx, gy - h / 2)
      sprite(ctx, r, gx, gy + h / 2, true)
    }
    // class starts: the Character's class shows its portrait, the rest the empty ring
    for (const [id, cls] of Object.entries(art.starts)) {
      const [x, y] = art.nodes[id]
      if (!inside(x, y)) continue
      const lit = taken(state(Number(id)))
      sprite(ctx, art.named[lit ? `center${cls.toLowerCase()}` : 'PSStartNodeBackgroundInactive'], x, y)
    }

    // connections, coloured by what they mean for the build (as the plain Mini-tree does): taken in
    // gold, the way to the Next points in blue, later points dashed, Refunds dotted red
    const col = name => css.getPropertyValue(name).trim()
    const pen = {
      alloc: { color: col('--alloc'), w: 16, dash: [] },
      refund: { color: col('--refund'), w: 14, dash: [2, 26] },
      next: { color: col('--next'), w: 14, dash: [] },
      plan: { color: col('--plan'), w: 11, dash: [34, 22] },
      other: { color: '#4d4436', w: 9, dash: [] },
    }
    const order = ['other', 'plan', 'refund', 'next', 'alloc']
    const byPen = Object.fromEntries(order.map(s => [s, []]))
    for (const e of art.edges) {
      const A = art.nodes[e[0]], B = art.nodes[e[1]]
      if (!A || !B || (!inside(A[0], A[1]) && !inside(B[0], B[1]))) continue
      const a = state(e[0]), b = state(e[1])
      const s = taken(a) && taken(b) ? (a === 'refund' || b === 'refund' ? 'refund' : 'alloc')
        : a !== 'other' && b !== 'other' && (a === 'next' || b === 'next') ? 'next'
        : a !== 'other' && b !== 'other' ? 'plan' : 'other'
      byPen[s].push(e)
    }
    ctx.lineCap = 'round'
    for (const s of order) {
      const p = pen[s]
      ctx.strokeStyle = p.color
      ctx.lineWidth = Math.max(p.w, (s === 'other' ? 1 : 1.8) * px)
      ctx.setLineDash(p.dash)
      ctx.beginPath()
      for (const e of byPen[s]) {
        const A = art.nodes[e[0]], B = art.nodes[e[1]]
        ctx.moveTo(A[0], A[1])
        if (e.length === 2) { ctx.lineTo(B[0], B[1]); continue }
        const [, , cx, cy, r, ta, tb] = e
        let d = tb - ta
        while (d > Math.PI) d -= 2 * Math.PI
        while (d <= -Math.PI) d += 2 * Math.PI
        ctx.arc(cx, cy, r, ta, ta + d, d < 0)
      }
      ctx.stroke()
    }
    ctx.setLineDash([])

    // nodes: icon, then its frame; unchosen ones sit back so the build reads first
    for (const [id, [x, y, kind, on, off]] of Object.entries(art.nodes)) {
      if (kind === 'c' || !inside(x, y)) continue
      const look = LOOK[state(Number(id))] || LOOK.other
      ctx.globalAlpha = look.frame === 0 ? .72 : 1
      const icon = look.lit ? on : off
      if (icon >= 0) sprite(ctx, icon, x, y)
      if (FRAMES[kind]) sprite(ctx, art.named[FRAMES[kind][look.frame]], x, y)
    }
    ctx.globalAlpha = 1
  }

  return { load, ready, draw, layout }
})()
