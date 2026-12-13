# Exports

The `exports` module downloads an admin list as an Excel workbook or a CSV file. It works like Laravel Excel or `league/csv`: the file holds what the list shows, with the same filters, and nobody gets a list they couldn't open in the admin.

## Exporting a list

These lists have an **Export** button at the top, with **Excel (.xlsx)** and **CSV**:

| List | Key | Needs | Filters it follows |
| --- | --- | --- | --- |
| Messages (contact and form submissions) | `inbox` | `contact.read` | The form |
| Comments | `comments` | `comments.moderate` | The status (waiting ones unless another is picked) |
| Redirects | `redirects` | `redirects.manage` | The search |
| Audit log | `audit-log` | `audit.view` | The event and the person |

The button shows only to people who hold the list's permission. The file has every row the filters find, not only the page on screen.

- **Column names** are in the language the admin is shown in, so a Japanese editor gets 受信日時, 名前, メールアドレス and so on. A form's own questions become columns too, named as the form asks them.
- **Times** are in UTC, as `2027-01-04 09:30:00`. In Excel they are real dates, so they sort and filter.
- **CSV** is UTF-8 with a byte-order mark, so Excel opens accents and Japanese correctly. A cell that starts with `=`, `+`, `-` or `@` gets a `'` in front, so a spreadsheet shows it rather than running it as a formula.
- **Excel** files have a bold header row that stays in view while scrolling.

The newsletter keeps its own CSV export under **Newsletter → Export**, which its import reads back.

## Rules

- A download needs the list's own permission: without it the address answers 403, whatever the button shows.
- Every download goes in the audit log as `export.downloaded`, with the list, the number of rows and the format, because exports are where personal data leaves the site.
- Ten downloads a minute per person at most.
- Lists belong to a site, like the pages they come from: each site of a [multi-site](multi-site.md) install exports its own.

## Settings

| Setting | Default | |
| --- | --- | --- |
| `EXPORTS_ENABLED` | `true` | Off, the buttons are gone and the download addresses answer 404 |

## For module authors

A module offers its own lists with `Module::exports`. The export reuses the list's filters, so the file and the page agree:

```rust
use cms_kernel::modules::exports::{Cell, Export, Table};

fn exports(&self) -> &'static [Export] {
    &[Export {
        key: "reviews",
        label: "Reviews",           // English; translated like the module's other strings
        permission: MANAGE,         // the list's own permission
        table: |request, _user| Box::pin(reviews_table(request)),
    }]
}

async fn reviews_table(request: &Request) -> laravel::Result<Table> {
    let filters: ReviewFilters = request.query().await?;
    let mut table = Table::new(&["Received", "Name", "Rating"]); // English; put Japanese in lang/ja/server.json
    for review in filtered(&filters).order_by(Review::id.desc()).get().await? {
        table.push(vec![review.created_at.into(), review.name.into(), Cell::Integer(review.rating)]);
    }
    Ok(table)
}
```

Then put `<ExportButton list="reviews" />` on the list's page (`@/admin/components/ExportButton.vue`). It shows only while the exports module is on and the person may export the list, and it sends the page's query string along.

## Not yet

- Pages, entries of other content types and the 404 log.
- Large exports on the queue, with a download link sent when the file is ready. For now the file is made while the person waits.
- Times in the person's own time zone: the CMS has no time zone setting yet.
- Importing Excel and CSV files into content types.
