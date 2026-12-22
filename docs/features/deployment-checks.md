# Deployment checks

Several checks tell you whether an installation can do its job: `doctor` on the command line, warnings in the startup logs, module checks in the admin, and two health addresses for monitors. Run `doctor` after every deploy; point an uptime monitor at `/up` and `/health`.

## In the admin

- **Admin → System** (`system.manage`) shows the version and whether a newer release is out (**Updates**, with **Check now**), failed jobs, each named for what it was ("Send newsletter") with its error (**Retry**, or **Discard**, which asks first because the work then never happens), backups, and **Module checks**: "Problems installed modules found in their configuration.", each marked **Error**, **Warning** or **Note**.
- **Admin → Modules** lists every installed module with its **Checks**, whether it's **On** or **Off**, and what switches it.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `HEALTH_TOKEN` | | Bearer token that may read `/health` |
| `HEALTH_ALLOWED_IPS` | | IPs or CIDR ranges that may read `/health` without the token. With neither set, `/health` is a `404` |
| `HEALTH_MAX_FAILED_JOBS` | `10` | More failed jobs than this mark the queue `degraded` on `/health` |
| `HEARTBEAT_URL` | | Pinged by `heartbeat:ping` so a monitor notices when the scheduler stops |
| `SCHEDULE_HEARTBEAT` | `*/5 * * * *` | When the heartbeat runs (only while `HEARTBEAT_URL` is set) |
| `TRUSTED_PROXIES` | | Behind a load balancer, so `HEALTH_ALLOWED_IPS` checks the real client address |

## For developers

**`doctor`** checks that the installation can run and exits with status 1 if anything fails, so it works as a release step:

```sh
cargo run -- doctor
```

| Check | Fails when |
| --- | --- |
| Database | It can't connect or `migrate` hasn't run |
| Cache | A value can't be written and read back |
| Queue | It can't be read; failed jobs are a warning |
| Media storage | The media disk isn't writable |
| WebSockets | `BROADCAST_CONNECTION=reverb` and the server doesn't answer (off is fine) |
| Frontend build | `public/build` is missing (built without fonts is a warning) |
| Server-side rendering | `INERTIA_SSR` is on and the SSR server doesn't answer |
| Backups | On Postgres, `pg_dump` isn't installed |
| Module … | An installed, switched-on module reports an error from its `checks` hook |

In production it then lists the same warnings the app logs at startup.

**Startup warnings.** With `APP_ENV=production`, the app logs a warning for each setting that only works on a single server ([src/support/deployment_checks.rs](../../src/support/deployment_checks.rs)):

- `CACHE_STORE=memory`: rate limits, scheduler locks and cached pages aren't shared between instances;
- `SESSION_DRIVER` of `file` or `memory`: visitors are signed out when another instance answers;
- `MEDIA_DISK` or `BACKUP_DISK` on a local directory;
- backups in the public media bucket, an off-site disk that isn't off-site, or off-site backups without `BACKUP_ENCRYPTION_KEY`;
- an image provider missing its settings ([Responsive images](responsive-images.md));
- the last off-site upload failed.

Module checks are logged in every environment, labelled with the module's name. Both are logged once, when a server, worker or scheduler starts; other commands, such as the ones the scheduler runs, don't repeat them. A module adds its own with the `checks` hook:

```rust
fn checks(&self, config: &Config) -> Vec<Check> {
    match config.app.debug {
        true => Vec::new(),
        false => vec![Check::warning(
            "EXAMPLES_ENABLED is on without APP_DEBUG: the demos aren't meant for production.",
        )],
    }
}
```

`Check::error` fails `doctor`; `Check::warning` doesn't. A switched-off module isn't asked.

**Health addresses**

```sh
curl -i https://example.com/up                                          # 200 while the process serves
curl -H "Authorization: Bearer $HEALTH_TOKEN" https://example.com/health # JSON, 503 when something is down
```

`/up` is public and checks nothing: use it for load balancers and container health checks. `/health` reports `status` (`ok`, `degraded`, `down`) with an entry each for the database, cache, queue and storage. It never shows error messages, hostnames or versions.

**Heartbeat.** Set `HEARTBEAT_URL` to a heartbeat monitor's ping address (Healthchecks.io, Better Stack and similar), with a period of 5 minutes. When the scheduler stops, the pings stop and the monitor alerts. Try it with:

```sh
cargo run -- heartbeat:ping
```

Before going live, work through the [production checklist](../deployment.md#production-checklist).

## Limits and gotchas

- `doctor` checks this machine's view. Run it where the app runs (in its container), with the same environment.
- Startup warnings only appear in production; locally, the single-server settings are fine.
- `/health` answers `404` until `HEALTH_TOKEN` or `HEALTH_ALLOWED_IPS` is set, and `401` to anyone else.
- The heartbeat URL is treated as a secret: failures are logged by HTTP status only.

## See also

- [Operations: uptime and health](../operations.md#uptime-and-health), [Deployment](../deployment.md), [Configuration](../configuration.md#application), [Backups](backups.md)
- [src/console/doctor.rs](../../src/console/doctor.rs), [src/support/deployment_checks.rs](../../src/support/deployment_checks.rs)
