# Feedback and polls

The `feedback` module asks visitors "Was this page helpful?" under pages of the types you choose, and adds a **Poll** block whose results update live. Like Formbricks, it needs no account and no cookie: each visitor counts once a day, or once for good when signed in. Staff who can view pages read the answers and the results under **Admin → Feedback**. It needs the `pages` module.

## "Was this page helpful?"

Under each page that asks, a visitor answers **Yes** or **No** and may add a comment. Posts ask by default; pages don't. Change that under **Admin → Settings → Feedback** (*Ask on posts*, *Ask on pages*), or for one page in its editor, where *Was this helpful?* is *As set for this content type*, *Ask* or *Don’t ask*.

An answer goes through the same spam checks as a comment: the hidden honeypot field, and Cloudflare Turnstile when it's set up (`TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY`) and the answer has a comment. Once a visitor has answered, the page thanks them instead of asking again.

Admin → Feedback lists the pages with answers, the least helpful share first, each with its counts and its 20 newest comments, their dates and languages.

## Polls

Add a **Poll** block in the page editor, or write one in the body:

````markdown
```poll
question: Which day suits you best?
choices: Monday | Wednesday | Friday
multiple: yes
results: staff
key: meeting-day
```
````

| Field | What it does |
| --- | --- |
| `question` | The question, up to 200 characters. |
| `choices` | Two to ten answers, separated by `|`. |
| `multiple` | `yes` lets people tick more than one. |
| `results` | `staff` keeps the results from voters. Otherwise a voter sees them once they've voted. |
| `key` | Names the poll for its votes. Without one, it's the poll's place on the page (`poll-1` for the first). |

The page shows the question and its choices as plain text, which is what search engines and visitors without JavaScript see, and the cached page stays the same for everyone. In the browser the block becomes a form. After a vote, the results show as bars with percentages and the voter's own choice marked. When anyone votes, the results update in every open browser through Reverb (the public channel `feedback.{page}` carries no counts; each browser asks for the results it may see).

Staff who can view pages always see the results, on the page and under Admin → Feedback.

The demo content (`cargo run -- db:seed demo`) has a *Have your say* page with both kinds of poll, asking "Was this page helpful?", with a few votes and answers.

Votes belong to the poll's key. If you change the choices of a poll that already has votes, give it a new `key` so old votes don't count for new answers. A translation shares its original's votes as long as its polls are in the same order or use the same keys.

## One answer per visitor

There's no cookie or account needed. A visitor is a hash of their IP address, browser and the site's host, with a salt that's random each day and kept only in the cache for two days (`support::fingerprint::visitor`). The same visitor gets the same hash all day, so a second vote or answer that day is refused, and a new hash tomorrow that can't be linked to today's. Signed-in people count by their account, once for good.

People sharing one address and browser, such as an office behind one connection, count as one visitor that day. That's the trade for keeping nothing that identifies anyone.

## Privacy

Answers and votes keep the day's hash, never the address or browser. A signed-in person's answers and votes are in their data export and are deleted with their account.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `FEEDBACK_ENABLED` | `true` | Ask, take votes and serve Admin → Feedback. When it's `false`, pages show polls as plain text. |
| Ask on posts | on | Under **Admin → Settings → Feedback**. |
| Ask on pages | off | |

Answers are throttled to 10 a minute per visitor and votes to 20.
