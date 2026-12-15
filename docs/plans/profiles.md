# Plan: the profiles module

Status: done, for 2.3 ([Profiles](../features/profiles.md)). Block 1 of [building blocks](building-blocks.md): public member pages,
opt-in, so the member blocks after it (submissions, reviews, conversations) have somewhere to point.

## What it does

A signed-in member with a confirmed address turns on a public profile under **Settings → Public
profile**: a handle (its address, `/people/{handle}`), a display name, an avatar they upload, a short
bio and up to five links. Others see it with when the member joined and what other modules add (the
comments module lists their latest comments). Profiles are off until the member turns theirs on, and
hidden from search engines unless they choose otherwise.

Staff with `profiles.manage` list profiles under **Admin → Profiles** and hide one; members report
profiles through the reports module, whose "hide" is the same.

## Modules stay agnostic

Like the sitemap and reports, modules add to a profile without depending on this module: the
kernel's `Module::profile_section(user)` returns a titled list of links (`ProfileSection`), which the
profile page shows under the module's name. Text only, so a module can't put markup on a member's
page.

## Rules

- **PROFILE-1** Only signed-in members with a confirmed address edit their profile, and only their
  own. A profile is off until its member turns it on; `/people/{handle}` answers `404` for a profile
  that's off, hidden by staff, or whose account is suspended.
- **PROFILE-2** A handle is 3 to 30 lowercase letters, digits, `-` or `_`, starting with a letter, and
  unique per site. Reserved words (`admin`, `staff`, `support`, `moderator`, `official`, `system`, …),
  anything starting with one, and staff members' names as handles are refused, as is a display name
  equal to a staff member's name, except for that staff member.
- **PROFILE-3** The bio is plain text of at most 600 characters, shown with its line breaks; links are
  `http(s)` addresses, at most five, shown with `rel="nofollow ugc noopener"`. The display name is at
  most 60 characters.
- **PROFILE-4** An avatar is an image of at most 5 MB and 12,000 pixels a side, stored as a 256-pixel
  square WebP, so what the camera wrote in the file (location, device) is gone. Replacing or removing
  it deletes the old file. Saving is rate limited.
- **PROFILE-5** A profile is hidden from search engines (`noindex`, not in the sitemap) unless its
  member chooses to be found.
- **PROFILE-6** Staff with `profiles.manage` see their site's profiles, and hide and show them again;
  each is audited. A hidden profile stays hidden whatever its member does, and its member is told
  it's hidden.
- **PROFILE-7** Members can report a profile they can see (with the reports module); "hide" hides it.
- **PROFILE-8** A profile is in its member's data export; deleting the account deletes it and its
  avatar.

## Steps

1. The module: table, settings page and avatar upload, the public page, Admin → Profiles, the kernel's
   `profile_section` hook, reportable profiles, the sitemap, data export, AI tools
   (`profiles_list`, `profiles_hide`), Japanese, docs.
2. Comments add the member's latest comments to their profile.
