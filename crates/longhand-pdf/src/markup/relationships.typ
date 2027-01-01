#let lh-keep(id, body) = context {
  let oversized = measure(body, width: lh-body-w).height > lh-body-h
  if oversized { [#metadata(id)<lh-oversized>] }
  block(width: 100%, breakable: oversized, body)
}
#let lh-shape(inset, body) = context {
  if measure(body).width > lh-body-w - inset { [#metadata(none)<lh-overflow>] }
  body
}
