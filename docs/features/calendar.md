# Calendar

The `calendar` module adds **Admin → Calendar**: published pages and entries laid out by the day they went or go live, with scheduled ones highlighted. Publishers move a scheduled item to another day by dragging it.

## In the admin

**See what's coming.** Open **Admin → Calendar**. Switch between **Month** and **Week**, step with **Previous**, **Today** and **Next**, and narrow to one content type with the type filter (**All types** by default). **Recently published** below lists the ten newest live items. Click an item to open it in its editor.

**Reschedule an item.** Drag a scheduled item to another day. It keeps its time of day. "Drag a scheduled item to another day to move it. Published items stay where they are." The old time is kept as a revision and the move is in the audit log as `page.rescheduled`.

The calendar has no permission of its own. Each person sees only the types they may view (`pages.view`, `posts.view`), and only someone who may publish an item's type can drag it.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `CALENDAR_ENABLED` | `true` | Serve Admin → Calendar |

Remove it with `npm run module:remove calendar`. It has no tables.

## For developers

The calendar reads the range from its query string, so a link can open any period and type:

```
/admin/calendar?from=2026-12-01T00:00:00Z&to=2027-01-01T00:00:00Z&type=post&view=month
```

Moving an item is a `PUT` with the new time, as the drag does ([schedules.rs](../../modules/calendar/src/admin/schedules.rs)). From the module's tests:

```rust
app.put(format!("/admin/calendar/{}", page.id))
    .acting_as(&editor)
    .json(json!({ "published_at": target }))
    .await
    .assert_redirect();

// Not into the past, and not items that are already live.
app.put(format!("/admin/calendar/{}", live.id))
    .acting_as(&editor)
    .json(json!({ "published_at": target }))
    .await
    .assert_invalid(&["published_at"]);
```

AI assistants get `calendar_upcoming`: items published or scheduled between `from` and `to` (at most 45 days apart; by default from 30 days ago), optionally of one `type`, with the 10 most recently published. It needs no permission beyond staff access and the type's own view permission.

## Limits and gotchas

- Only scheduled items move: published items that are already live, and times in the past, are refused.
- Drafts aren't shown; the calendar is for published and scheduled content.
- Changing a publish time is also possible in the editor's **Publish at** field ([Pages](pages.md)).

## See also

- [Content → Content calendar](../content.md#content-calendar) and CALENDAR rules in [Business rules](../business-rules.md#search-engines-and-old-links)
- [modules/calendar/src/admin/calendar.rs](../../modules/calendar/src/admin/calendar.rs), [modules/calendar/src/tools.rs](../../modules/calendar/src/tools.rs), [modules/calendar/tests/mod.rs](../../modules/calendar/tests/mod.rs)
