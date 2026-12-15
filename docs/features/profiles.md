# Profiles

Members can have a public page about themselves. The **profiles** module adds **Settings → Public profile**, where a member picks a handle, a display name, a picture, a short bio and a few links, and turns the page on. Visitors see it at `/people/{handle}`, with what other modules add (the comments module lists the member's latest comments). Staff hide a profile from **Admin → Profiles** or from a report.

Nothing is public until the member turns it on, and search engines are kept away until they say otherwise.

## On the site

Signed-in members with a confirmed email address find **Public profile** in their settings. The form has:

- **Show my profile to everyone**: off until they tick it. Off, nobody else sees the page;
- **Handle**: the address, `/people/mina`. 3 to 30 lowercase letters, digits, `-` and `_`, starting with a letter, and not taken by anyone else on the site;
- **Display name**: up to 60 characters;
- **About you**: plain text, up to 600 characters. Line breaks are kept; nothing else is formatted;
- **Links**: up to five, each a label (up to 40 characters, optional) and a web address starting with `https://` or `http://`;
- **Let search engines find my profile**: off by default, and only while the profile is shown.

Names, labels and the bio can't hold control characters, the invisible marks that reverse text or zero-width spaces, which could make one name or address read as another. Joiners stay, as some scripts and emoji need them.

After the profile is saved, **Picture** takes a JPEG, PNG, GIF or WebP image of up to 5 MB and 40 megapixels. The site keeps only a 256-pixel square from its middle, made again from the pixels as a WebP file, so the photo's location, camera details and anything else in the file are gone. A new picture replaces the old one, whose file is deleted; **Remove picture** deletes it.

The public page shows the picture (or the initials), the display name, the handle, the month the member joined, the bio, the links, and each module's section, such as **Comments**: the member's five latest approved comments on live pages, each linking to the comment. Links to other sites open in a new tab with `rel="nofollow ugc noopener noreferrer"`, so they pass on no ranking and no access to the page. With the [reports](reports.md) module running, signed-in members can **Report** a profile.

The page answers `404` while its member has it off, while staff hide it, and while the member's account is suspended. Handles are matched in any case: `/people/Mina` is `/people/mina`.

## Names that sound official

Members can't take a handle or name that would let them pass for the site or its staff:

- handles such as `admin`, `support`, `settings`, `help`, `root` or `webmaster`, and any handle starting with `admin`, `moderator`, `official`, `security`, `staff`, `support`, `system` or `team`;
- a handle that spells a staff member's name (`ada-lovelace` while Ada Lovelace is staff on the site);
- a display name equal to a staff member's name, in any case. Staff may use their own.

## Search engines

Profiles carry `noindex` and stay out of the [sitemap](sitemap.md) until their member ticks **Let search engines find my profile**. Then the page may be indexed and the sitemap lists it under **Profiles**. Turning the profile off, staff hiding it, or the member's account being suspended takes it out again.

## In the admin

**Admin → Profiles** (permission `profiles.manage`; admins hold it, other roles get it in **Admin → Roles**) lists the site's profiles, newest first, with each one's member and whether it's on. Search by handle or display name; the **Hidden** tab lists the ones staff hid.

**Hide** takes a profile off the site whatever its member chooses; **Show again** puts it back as the member left it. Either is recorded in the [audit log](audit-log.md) (`profile.hidden`, `profile.shown`), and the member gets a notice ("Staff hid your public profile…", by email by default, with the [notifications](../notifications.md) module) and sees a note on their settings page while it's hidden. Saving their form doesn't undo it.

A reported profile shows in **Admin → Reports** with its bio and links; **Hide the profile** there does the same as **Hide**.

## For AI assistants

With `profiles.manage`, an assistant can find profiles with `profiles_list` (search, or the hidden ones) and hide or show one with `profiles_hide`, through the same checks and audit log as the screen. See [AI assistants](../ai-assistants.md).

## Your data

A member's data export has their profile on each site (handle, name, bio, links, picture address, choices, and when staff hid it if they did). Deleting their account deletes the profile and the picture's file.

## Settings

| Setting | Effect |
| --- | --- |
| `PROFILES_ENABLED` | `true`. Off, **Public profile** leaves the settings, `/people/…` and **Admin → Profiles** answer `404`, and the profiles are kept |
| `MEDIA_DISK` | Where pictures are stored, as for the media library: `public` (under `/storage/profiles/`) or a bucket |

## For developers

A module adds a section to members' profiles through the kernel's `Module::profile_section` hook and never depends on the profiles module. From the comments module ([modules/comments/src/profile.rs](../../modules/comments/src/profile.rs)):

```rust
use cms_kernel::modules::{ProfileItem, ProfileSection, ProfileSectionFuture};

// In `impl Module`:
fn profile_section<'a>(&'a self, user: &'a User) -> ProfileSectionFuture<'a> {
    Box::pin(async move {
        let items: Vec<ProfileItem> = /* what `user` did that anyone may see */;
        Ok(Some(ProfileSection { title: trans("Comments"), items }))
    })
}
```

Each `ProfileItem` has a `title`, a `url`, an optional plain-text `excerpt` and an optional `date`. Return only what visitors could see anyway (approved, published, on the current site). The kernel keeps at most ten items, drops any whose `url` isn't a path on the site (starting with `/`, never `//` or `/\`), and leaves out empty sections. Everything is shown as text, so a module can't put markup on a member's page.

The rules, with their tests, are PROFILE-1 to PROFILE-8 in [Business rules](../business-rules.md#profiles).
