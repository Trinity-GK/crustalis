# Insights

The `insights` module shows how the site is running: which routes are slow or failing, which database queries are slow, how the queue and the scheduled tasks are doing, which errors happen, and the app's log. It's meant for whoever looks after the site, before visitors notice something is wrong. It covers what Laravel sites usually get from Pulse, Telescope, Horizon, a log viewer and Prometheus exporters.

## In the admin

**Admin → System → Insights** (needs **View insights and the log**, `insights.view`; admins hold it) shows the last hour, 24 hours or 7 days:

| Section | What it shows |
| --- | --- |
| **Totals** | Requests and their average time, server errors, requests slower than `INSIGHTS_SLOW_REQUEST_MS`, queued jobs run and failed, jobs waiting, and the failed jobs listed under **Admin → System** |
| **Requests over time** | A bar per five minutes, hour or six hours, with server errors in red |
| **Routes, by total time** | The 20 routes that took the most time in all, with count, errors, average and slowest |
| **Slow queries** | Queries that took at least `INSIGHTS_SLOW_QUERY_MS`, with the code that built them |
| **Queued jobs** | Each job's attempts, failures, average and slowest time |
| **Scheduled tasks** | Each task's latest run, its status and error, how long it took, and how often it failed |
| **Errors** | Server errors grouped by type and place, with a count and when they were first and last seen. **Resolve** hides one until it happens again. |

When a scheduled task that was passing fails, everyone with `insights.view` gets a notice (**A scheduled task started failing** in their notification settings).

**Admin → System → Log** shows one day of the app's log file, newest first, filtered by level and text. The log only reaches a file when `LOG_CHANNEL` includes `daily` (for example `LOG_CHANNEL=stderr,daily`); until then the page says so.

## What's kept, and what never is

- **Requests:** the method and the route pattern (`/pages/{page}`), never the path, the query string, the visitor's address or who they are. A request no route matched isn't counted at all, so made-up addresses can't fill the table.
- **Queries:** the SQL with its placeholders and literals replaced by `?`, never the bound values.
- **Errors:** the type, the message with emails, tokens and secrets scrubbed out (the same scrubbing as error reporting to Sentry), and where it was created.
- Requests, queries and jobs are counted in five-minute buckets, so a busy site adds a row per route and bucket, not per request. Everything older than `INSIGHTS_KEEP_DAYS` is deleted by `insights:prune`, which runs with `cms:prune`.

## Metrics for monitoring

`/metrics` answers in Prometheus' text format to callers that `/health` lets in: `HEALTH_TOKEN` as a bearer token, or an address in `HEALTH_ALLOWED_IPS`. Without either it answers 404. The values are gauges over the last complete five minutes: requests, server errors and slow requests per route, time spent, jobs processed and failed, jobs waiting and failed, and the kinds of error seen in the last hour.

```yaml
scrape_configs:
  - job_name: cms
    scrape_interval: 1m
    metrics_path: /metrics
    authorization:
      credentials: <HEALTH_TOKEN>
    static_configs:
      - targets: ['example.com']
```

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `INSIGHTS_ENABLED` | `true` | Count and show everything above |
| `INSIGHTS_SLOW_REQUEST_MS` | `1000` | A request taking at least this long counts as slow |
| `INSIGHTS_SLOW_QUERY_MS` | `100` | Queries taking at least this long are kept; faster ones aren't counted |
| `INSIGHTS_FLUSH_SECONDS` | `10` | How often each process writes what it counted |
| `INSIGHTS_KEEP_DAYS` | `7` | Counts and errors older than this are deleted |

Remove it with `npm run module:remove insights`. Its tables (`insight_requests`, `insight_queries`, `insight_jobs`, `insight_tasks`, `insight_errors`) stay.

## For developers

- Requests are timed by the module's `web_middleware`, queries by `db::listen`, jobs by a `JobProcessed` listener and scheduled tasks by `ScheduledTaskFinished` and `ScheduledTaskSkipped` listeners (`modules/insights/src/recorder.rs`).
- Errors arrive through the `Module::report` hook, which the kernel calls for every failure the app reports. Any module can implement it ([Modules](../modules.md)).
- Each process keeps request and query counts in memory and writes them every `INSIGHTS_FLUSH_SECONDS`, on its next request or job, adding to what other processes wrote.

## Limits

- Counts from a process that stops before its next write (up to `INSIGHTS_FLUSH_SECONDS` of requests) are lost.
- Errors in the browser aren't shown here; send them to Sentry with `SENTRY_DSN` ([Deployment checks](deployment-checks.md)).
- It isn't a tracing system: for one request's whole path through the app, export traces with OpenTelemetry.
