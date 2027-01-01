#set text(top-edge: 0.8em, bottom-edge: -0.2em)
#set par(justify: false, leading: 1em, spacing: 1em, first-line-indent: (amount: 0.5in, all: true))
#set block(spacing: 1em)
// Use the same uppercase treatment for both manuscript families.
#show smallcaps: it => upper(it.body)
#set footnote.entry(gap: 0.5em, indent: 0em)
#show footnote.entry: set par(leading: 0.3em, first-line-indent: 0pt)
#set page(header: context {
  if here().page() > 1 { align(right, [#metadata(none)<lh-head>#lh-running#metadata(none)<lh-folio>#counter(page).display()]) }
})
#show heading: it => block(width: 100%, below: 3em, {
  set align(center)
  set text(size: 12pt, weight: "regular")
  set par(first-line-indent: 0pt)
  it.body
})
#let lh-single(lines) = {
  set par(leading: 0.2em, first-line-indent: 0pt)
  stack(spacing: 0.2em, ..lines.map(l => par(l)))
}
#let lh-chapter(title) = {
  pagebreak(weak: true)
  [#metadata(none) <lh-opening>]
  v(lh-sink)
  heading(level: lh-level, title)
}
#let lh-part(level, title) = {
  pagebreak(weak: true)
  align(center + horizon, heading(level: level, title))
}
#let lh-centered(body) = block(width: 100%, {
  set par(first-line-indent: 0pt)
  align(center, body)
})
#let lh-break(mark) = block(sticky: true, width: 100%, lh-centered(mark))
#let lh-quote(body) = pad(x: 0.5in, body)
#let lh-heading(level, body) = lh-centered(if level <= 2 { strong(body) } else { emph(body) })
#let lh-raw(body) = block(width: 100%, {
  set par(first-line-indent: 0pt)
  body
})
#let lh-end = block(width: 100%, above: 3em, lh-centered("END"))
#let lh-missing-inline(alt) = box(stroke: 0.5pt + luma(140), inset: (x: 2pt, y: 1pt))[#text(size: 8pt, fill: luma(90))[Missing: #alt]]
#let lh-missing(alt, path) = block(width: 100%, breakable: false, stroke: 0.5pt + luma(140), inset: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  set align(center)
  text(size: 9pt, fill: luma(90))[Missing image: #if alt != "" { alt } else { path }]
})
#let lh-figure(path, width: 100%, align: center, caption: none) = block(width: 100%, above: 1em, below: 1em, breakable: false, {
  set par(first-line-indent: 0pt, justify: false)
  std.align(align, image(path, width: width))
  if caption != none {
    v(0.35em)
    std.align(center, text(size: 9pt, style: "italic", caption))
  }
})
#let lh-plate(path, fit: "contain", caption: none) = block(width: 100%, height: 100%, {
  set par(first-line-indent: 0pt, justify: false)
  align(center + horizon, image(path, width: 100%, height: 100%, fit: fit))
  if caption != none {
    v(0.35em)
    align(center, text(size: 9pt, style: "italic", caption))
  }
})
