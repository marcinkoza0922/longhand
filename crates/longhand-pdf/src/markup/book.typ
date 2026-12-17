// Shared page furniture. Physical position controls parity even after
// restarting the logical counter.
#set footnote.entry(gap: 0.5em, indent: 0em)
#show footnote.entry: set text(size: 9pt)
#show footnote.entry: set par(first-line-indent: 0pt)
#let lh-quiet(p) = {
  let opens = query(heading).map(h => h.location().page())
  let ends = query(<lh-end>).map(m => m.location().page())
  opens.contains(p) or (ends.contains(p - 1) and not ends.contains(p) and opens.contains(p + 1))
}
#let lh-outer(p) = if lh-facing and calc.even(p) { left } else { right }
#let lh-headline(value) = layout(size => {
  set text(size: 9pt, hyphenate: false)
  set par(justify: false, first-line-indent: 0pt)
  let title = value
  if measure(smallcaps(title)).width > size.width {
    let chars = title.clusters()
    let lo = 0
    let hi = chars.len()
    while lo + 1 < hi {
      let mid = calc.floor((lo + hi) / 2)
      if measure(smallcaps(chars.slice(0, mid).join() + "…")).width <= size.width {
        lo = mid
      } else { hi = mid }
    }
    title = chars.slice(0, lo).join() + "…"
  }
  [#metadata(none)<lh-head>#smallcaps(title)]
})
#set page(
  header: context {
    let p = here().page()
    let value = if calc.even(p) { lh-even } else { lh-odd }
    if value != "" and not lh-quiet(p) {
      align(lh-outer(p), lh-headline(value))
    }
  },
  footer: context {
    let p = here().page()
    let opens = query(<lh-opening>).map(m => m.location().page())
    if lh-folios != "none" and (opens.contains(p) or not lh-quiet(p)) {
      let side = if lh-folios == "center" { center } else { lh-outer(p) }
      set par(first-line-indent: 0pt)
      align(side, text(size: 9pt)[#metadata(none)<lh-folio>#counter(page).display()])
    }
  },
)
#show heading: it => block(width: 100%, below: 3.5em, {
  set align(center)
  set text(size: if it.level == lh-level { 17pt } else { 22pt }, weight: "regular")
  set par(justify: false, first-line-indent: 0pt)
  it.body
})
#let lh-chapter(title) = {
  v(lh-sink)
  heading(level: lh-level, title)
}
#let lh-part(level, title) = align(center + horizon, heading(level: level, title))
#let lh-contents(names) = {
  align(center, text(size: 17pt, "Contents"))
  v(1.5em)
  context for (i, h) in query(heading).enumerate() {
    let loc = h.location()
    let title = names.at(i, default: "")
    block(width: 100%, breakable: false, link(loc,
      grid(columns: (1fr, auto), gutter: 1em,
        pad(left: (h.level - 1) * 1em, title),
        str(counter(page).at(loc).first()))))
  }
}
// The initial drops beside the opening paragraph. The grid reserves its
// full height even for a one-word paragraph.
#let lh-cap(initial, body) = {
  set par(first-line-indent: 0pt)
  grid(columns: (auto, 1fr), column-gutter: 0.25em,
    text(size: 3em, top-edge: "cap-height", initial), body)
}
#let lh-break(mark) = block(width: 100%, above: 1.1em, below: 1.1em, align(center, mark))
#let lh-quote(body) = block(above: 1em, below: 1em, pad(x: 1.5em, body))
#let lh-centered(body) = block(width: 100%, above: 1em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  align(center, body)
})
#let lh-heading(level, body) = block(width: 100%, above: 1.6em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  align(center, if level <= 2 { text(weight: "bold", body) } else { emph(body) })
})
#let lh-raw(body) = block(width: 100%, above: 1em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  body
})
