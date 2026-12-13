// A printable page: its title, summary and fields, then its text from the page's Markdown.
// `data.json` has the title, excerpt (or none), fields (label and value), url and updated date;
// `body.typ` is the text.
#import "site.typ": *
#let data = json("data.json")
#show: base.with(title: data.title)

#text(font: heading-font, size: 24pt, weight: "bold", fill: accent, data.title)

#if data.excerpt != none {
  text(size: 12pt, fill: muted, data.excerpt)
}

#if data.fields.len() > 0 {
  table(
    columns: (auto, 1fr),
    stroke: none,
    inset: (x: 0pt, y: 3pt),
    column-gutter: 1.2em,
    ..data.fields.map(field => (strong(field.label), field.value)).flatten(),
  )
}

#include "body.typ"

#v(1.5em)
#text(size: 8pt, fill: muted)[#data.url · #data.updated]
