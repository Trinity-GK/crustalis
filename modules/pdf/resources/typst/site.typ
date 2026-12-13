// The site's look, made for each document by modules/pdf/src/templates.rs. Import it with
// `#import "site.typ": *` and start a document with `#show: base.with(title: …)`.

#let site-name = {site_name}
#let site-url = {site_url}
#let accent = rgb({accent})
#let body-font = {body_font}
#let heading-font = {heading_font}
#let muted = luma(105)

#let base(title: none, doc) = {{
  set document(title: title)
  set page(
    paper: {paper},
    margin: (x: 2.2cm, top: 2.4cm, bottom: 2.2cm),
    header: context {{
      if counter(page).get().first() > 1 {{
        set text(size: 8pt, fill: muted)
        site-name
        h(1fr)
        if title != none {{ title }}
      }}
    }},
    footer: context {{
      set text(size: 8pt, fill: muted)
      site-url
      h(1fr)
      counter(page).display("1 / 1", both: true)
    }},
  )
  set text(font: body-font, size: 10.5pt, lang: {language})
  set par(leading: 0.7em, spacing: 1.1em)
  show heading: set text(font: heading-font, fill: accent)
  show heading: set block(above: 1.4em, below: 0.8em)
  show link: set text(fill: accent)
  show raw: set text(font: ("DejaVu Sans Mono",), size: 9pt)
  set table(stroke: 0.5pt + luma(205), inset: (x: 7pt, y: 5pt))
  show table.cell.where(y: 0): set text(weight: "bold")
  set quote(block: true)
  show quote: set block(inset: (left: 1em), stroke: (left: 2pt + accent))
  doc
}}
