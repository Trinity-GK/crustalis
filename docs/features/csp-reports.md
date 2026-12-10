# CSP reports

The `csp_reports` module collects the reports browsers send when the [content security policy](csp.md) blocks something, and lists them under **Admin → CSP reports**. Use it to spot a script, image or font the policy is missing, or an injection attempt, before visitors complain.

## In the admin

Open **Admin → CSP reports** (needs **View Content-Security-Policy violation reports**, `csp_reports.view`; grant it in **Admin → Roles**). Each row is one kind of violation:

| Column | What it is |
| --- | --- |
| **Directive** | The policy rule that blocked it, such as `script-src-elem` or `img-src` |
| **Blocked** | The origin of what was blocked, or `inline`, `eval` or `data:` |
| **Page** | The path of the page it happened on |
| **Count** | How many reports came in |
| **First seen**, **Last seen** | When |

"No violations reported." means nothing was blocked, or no browser has reported yet.

A row with your own CDN or a service you added means the policy needs that origin ([Content security policy](csp.md)); an unknown origin under `script-src` may be an injection attempt or a browser extension.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `CSP_REPORTS_ENABLED` | `true` | Ask browsers to report to `/csp-reports`, and list the reports |
| `SCHEDULE_PRUNE` | `0 3 * * *` | When `csp-reports:prune` deletes reports not seen for 30 days (it runs with `cms:prune`) |

Remove it with `npm run module:remove csp_reports`. Its `csp_reports` table stays. Without the module, the policy asks for no reports.

## For developers

While the module is on, its `csp_reports()` hook names `/csp-reports`, and the core adds it to the policy on both services: `report-uri` for older browsers and `report-to csp` with a `Reporting-Endpoints` header for current ones. The policy is only sent with `APP_DEBUG=false`, so test reports with debug off.

```sh
cargo run -- csp-reports:prune     # delete reports not seen for 30 days
```

The endpoint takes `application/csp-report` and `application/reports+json` and answers `204`. A test from the module:

```rust
fn production_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test]
async fn reports_are_counted(app: Application) -> laravel::Result<()> {
    app.post("/csp-reports")
        .header("content-type", "application/csp-report")
        .body(REPORT_URI.to_owned())
        .await
        .assert_no_content();

    let stored = CspReport::query().get().await?;
    assert_eq!(stored[0].directive, "script-src-elem");
    Ok(())
}
```

`REPORT_URI` is a sample report body in [modules/csp_reports/tests/mod.rs](../../modules/csp_reports/tests/mod.rs). A module that wants reports elsewhere can name its own path from `csp_reports()`; the core uses the first module that names one.

## Limits and gotchas

- No IP address, query string, full blocked URL or browser details are kept: only the directive, the blocked origin and the page path.
- At most 1,000 distinct violations are kept. Once full, new kinds are dropped and known ones still count.
- The endpoint needs no session or CSRF token, refuses bodies over 32 KB, and allows 30 requests a minute per client.
- Browser extensions cause reports too. A one-off origin you don't recognise isn't necessarily an attack.

## See also

- [Users and security → HTTP hardening](../users-and-security.md#http-hardening), [Security scan → CSP violation reports](../security-scan.md#csp-violation-reports) and CSP rules in [Business rules](../business-rules.md#content-security-policy-reports)
- [modules/csp_reports/src/lib.rs](../../modules/csp_reports/src/lib.rs), [modules/csp_reports/src/reports.rs](../../modules/csp_reports/src/reports.rs)
