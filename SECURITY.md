# Security policy

## Reporting a vulnerability

Please report a vulnerability privately, never in a public issue, pull request or discussion:

**[Open a private security advisory](https://github.com/Trinity-GK/crustalis/security/advisories/new)** (GitHub → Security → Report a vulnerability).

Only the maintainers see it. Include what you can of:

- what an attacker can do, and who they need to be (a visitor, a signed-in customer, staff with a given role, an API token);
- the steps or a request that shows it, against a site you run yourself;
- the CMS version (Admin → System, or `version` in `Cargo.toml`) and the modules installed (`cms.modules.json`);
- anything you know about a fix.

Please don't test against sites you don't run, don't read or change other people's data, and give us a chance to fix the problem before you publish it.

## What happens next

We aim to answer within three working days, and to keep you posted in the advisory as we confirm the problem, fix it and release the fix. Once the fixed release is out we publish the advisory, crediting you unless you'd rather not be named. Security releases are marked as such in the [CHANGELOG](CHANGELOG.md), with what changed and what sites need to do.

## Supported versions

Fixes go into a new patch release of the newest minor version. Sites on an older version get them by updating with `npm run cms:update` ([docs/upgrading.md](docs/upgrading.md)).

| Version | Security fixes |
| --- | --- |
| Newest minor release (2.5.x today) | Yes |
| Older releases | No: update to the newest |
| Release candidates (`-rc.N`) | Fixed in the next candidate or the stable release |
| `main` between releases | Fixed before the next release |

## Scope

This policy covers this repository: the CMS kernel, its first-party modules in `modules/`, and the scripts that set up and update a site. It also covers [create-cms](https://github.com/Trinity-GK/create-cms), the installer. Report problems in a third-party module to its author; problems in Laravel for Rust or another dependency to that project (tell us too if the CMS is affected).

[Users and security](docs/users-and-security.md) describes how the CMS protects sites, and [docs/security-scan.md](docs/security-scan.md) the latest scan.
