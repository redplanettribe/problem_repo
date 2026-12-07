# Research: logs, error reporting and uptime alerts for a Sevalla app

Question: [#28](https://github.com/redplanettribe/problem_repo/issues/28), part of the repository-base map [#1](https://github.com/redplanettribe/problem_repo/issues/1).
Researched on 2026-12-07 against primary sources: docs.sevalla.com, the Sevalla OpenAPI spec, the Terraform provider repository, vendor pricing and docs pages, crates.io, npm, nextjs.org and the GitHub docs.
Prior Sevalla findings are in [sevalla-terraform.md](sevalla-terraform.md).

Items marked **Unconfirmed** could not be confirmed from a primary source and should be tested in a spike or asked to the vendor.

## 1. Sevalla runtime logs

### What is captured and how it is shown

- Runtime logs are every line any process writes to `stdout` or `stderr`; lines written to files inside the instance are not collected ([logs](https://docs.sevalla.com/applications/logs.md)).
- Lines can take up to 2 minutes to reach the dashboard ([logs](https://docs.sevalla.com/applications/logs.md)).
- Separately, access logs record one line per HTTP request, captured by Cloudflare, with method, path, status, response time, size, cache status, IP, geo, user agent and bot score ([logs](https://docs.sevalla.com/applications/logs.md)).
- The Logs tab filters by **Level** (Trace, Debug, Info, Warn, Error, Fatal) and **Process**, has a text search, a log-volume chart by level, live tail, and a 20,000-line view ([logs](https://docs.sevalla.com/applications/logs.md), [limits](https://docs.sevalla.com/platform/limits.md)).
- Because Next.js and Rust run in one container under one web process, the **Process** filter cannot separate them; every line shows the same process name.
  Telling them apart has to come from the log line itself (for example a `service` field).

### JSON lines

- Sevalla parses a runtime log line that is a JSON object: its `message` key becomes the line's text and the other keys become attributes ([OpenRouter guide](https://docs.sevalla.com/guides/ai/openrouter.md), "Read cost in the runtime logs").
- Attribute values come back as strings ([OpenRouter guide](https://docs.sevalla.com/guides/ai/openrouter.md)).
- Attributes are filterable with keys `message`, `severity`, `attributes.<name>` and `tags.<name>`, with operators such as equals, contains and greater-than ([logs](https://docs.sevalla.com/applications/logs.md)).
- If the text is not in a top-level `message` key, the line shows as empty.
  Sevalla's own Loco (Rust) guide switches Loco's logger from JSON to compact for exactly this reason, because Loco's `tracing` JSON nests the text in `fields.message` ([Loco guide](https://docs.sevalla.com/guides/rust/loco.md)).
- This matters for us: `tracing-subscriber`'s JSON formatter nests the message the same way (`{"level":"INFO","fields":{"message":"..."}}`) unless `Json::flatten_event(true)` is set, which moves event fields to the root ([tracing-subscriber 0.3.23 `Json`](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/fmt/format/struct.Json.html)).
- `pino` writes the message under `msg` and the level as a number (`{"level":30,"msg":"..."}`) by default; `messageKey: "message"` and a `formatters.level` returning the label fix both ([pino API](https://github.com/pinojs/pino/blob/main/docs/api.md)).
- **Unconfirmed:** which JSON key Sevalla reads to set a line's severity (`level`, `severity`, or neither), whether it understands pino's numeric levels, and whether `stderr` lines default to Error.
  The API response has a `severity` field such as `INFO`, `WARN`, `ERROR` or `DEBUG` ([OpenAPI](https://api.sevalla.com/v3/openapi.json), `getApplicationRuntimeLogsV3`), but no page says how it is derived.
- **Unconfirmed:** how nested JSON objects (for example `tracing`'s `span` object holding `request_id`) are turned into attributes, flattened or stringified.
  Emitting the request id as a top-level field avoids the question.

### Retention, location, export

- Runtime, access and build logs are kept 30 days, then deleted a day at a time ([logs](https://docs.sevalla.com/applications/logs.md), [limits](https://docs.sevalla.com/platform/limits.md)).
- Logs are stored in the United States in ClickHouse, whatever location the app runs in ([logs](https://docs.sevalla.com/applications/logs.md)).
- Download as JSON or CSV from the dashboard, up to the 10,000 most recent matching lines ([logs](https://docs.sevalla.com/applications/logs.md)).
- There are no log drains.
  The docs' only advice for longer retention is to download logs, or "send them from your application to a logging service of your own" ([logs](https://docs.sevalla.com/applications/logs.md), [limits](https://docs.sevalla.com/platform/limits.md)).

### API, CLI and Terraform

- REST API: `GET /applications/{id}/runtime-logs` and `/access-logs`, with `from`, `to`, `search`, `filters` (JSON array, for example `[{"key":"severity","operator":"EQUALS","value":"ERROR"}]`), `order` and `limit` up to 5,000; needs `APP:READ` ([OpenAPI](https://api.sevalla.com/v3/openapi.json)).
- Log endpoints are rate-limited to 30 requests per minute per company ([limits](https://docs.sevalla.com/platform/limits.md)).
- CLI: `sevalla apps logs runtime <app-id>` and `sevalla apps logs access <app-id>` ([logs](https://docs.sevalla.com/applications/logs.md)).
- The Sevalla MCP server has a `search_runtime_logs` tool ([MCP](https://docs.sevalla.com/ai-agents/overview.md)).
- Terraform (provider v1.2.1) has no log, drain or metric resources or data sources ([resources](https://github.com/sevalla/terraform-provider-sevalla/tree/main/docs/resources), [data sources](https://github.com/sevalla/terraform-provider-sevalla/tree/main/docs/data-sources)).

## 2. Sevalla metrics and alerts

### Metrics

- Application **Analytics > Compute**: CPU and memory against the size's limit, and instance count, per web process or worker ([analytics](https://docs.sevalla.com/applications/analytics.md)).
- Application **Analytics > Web**, built from access logs: requests per minute, average and P90/P95/P99 response time, status codes by class, share of `5xx`, bandwidth, countries, slowest paths, top pages ([analytics](https://docs.sevalla.com/applications/analytics.md)).
- Database **Analytics**: storage, memory and CPU against the size's limits; no query logs or slow-query view for PostgreSQL ([database analytics](https://docs.sevalla.com/databases/analytics.md)).
- **App health** in the dashboard shows every instance's status, restart count and exit code, and a red banner on every app tab after a crash, for example `The app exited with code 137 (OOMKilled, SIGKILL).` ([runtime errors](https://docs.sevalla.com/applications/troubleshooting/runtime-errors.md), [changelog 2026-03-11](https://docs.sevalla.com/changelog.md)).
- All of these are in the API: process `cpu-usage`, `memory-usage`, `instance-count` and `exit-codes`; app `requests-per-minute`, `response-time`, `status-codes`; database `cpu-usage`, `memory-usage`, `storage-usage` ([OpenAPI](https://api.sevalla.com/v3/openapi.json)).
  `exit-codes` returns each exit with a time, the code and a description such as "OOMKilled (SIGKILL)" ([OpenAPI](https://api.sevalla.com/v3/openapi.json), `getProcessExitCodesV3`).

### Alerts

| Event | Alert from Sevalla | Source |
|---|---|---|
| Failed deployment | Email per user, **My account > Notifications > Failed deployment**, on by default | [account](https://docs.sevalla.com/account/overview.md), [go-live checklist](https://docs.sevalla.com/applications/go-live-checklist.md) |
| Any deployment start and end (`success`, `failed`, `cancelled`) | Webhook `APP_DEPLOY`, signed with `svl-signature`, retried up to 10 times | [webhooks](https://docs.sevalla.com/developer-tools/webhooks.md) |
| Spending crosses a budget threshold | Usage alert email, checked hourly, 1 to 10 thresholds, any recipients; usage lags 6 to 8 hours; never stops services | [usage](https://docs.sevalla.com/billing/usage.md) |
| Sevalla platform incident | Status page subscription by email, Slack, Teams or feed | [system status](https://docs.sevalla.com/platform/system-status.md) |
| Crash, OOM kill, restart loop, failed probe | None found; only the dashboard banner and App health | [runtime errors](https://docs.sevalla.com/applications/troubleshooting/runtime-errors.md), [account](https://docs.sevalla.com/account/overview.md) |
| CPU or memory near the limit | None found | [analytics](https://docs.sevalla.com/applications/analytics.md) |
| Database events (DB1) | None; `DATABASE_*` webhook events can be selected but "Sevalla doesn't send them yet" | [webhooks](https://docs.sevalla.com/developer-tools/webhooks.md) |

- Webhooks are company-wide (cannot be scoped to one app), up to 10 per company, need an owner or admin and a payment method, and the endpoint must be public ([webhooks](https://docs.sevalla.com/developer-tools/webhooks.md)).
- Terraform: `sevalla_webhook` exists (endpoint, `allowed_events`, `is_enabled`, sensitive `secret`) ([resource doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/webhook.md)).
  Usage alerts are API-only (`/usage-alerts`), with no Terraform resource ([OpenAPI](https://api.sevalla.com/v3/openapi.json)).
  The failed-deployment email is a personal account setting.
- Our deploy workflow already turns `main` red on a failed deploy (ADR 0008), so the deploy webhook adds little unless it feeds a chat channel.

## 3. Error reporting

### Sentry (SaaS)

Developer (free) plan ([pricing](https://sentry.io/pricing/)):

- 1 user, 5k errors, 5M spans, 50 replays, 5 GB logs, 5 GB metrics, 1 uptime monitor, 1 cron monitor, 1 GB attachments, 30-day lookback.
- Alerts by email only, no API or third-party integrations (so no Slack, Discord or webhook alerts), no spend controls.
- Team is $26/month annual or $29 monthly.

Open source sponsorship ([Sentry for open source](https://sentry.io/for/open-source/)):

- Free, no term limit, with Business features and 5M errors, 1B spans, 5,000 GB logs, 100K replays, 500 cron monitors, 25 uptime monitors.
- The page asks that the project be "released under a friendly license like Apache or MIT" and asks for a link to the license.
- **Unconfirmed:** whether an AGPL-3.0 project qualifies; the page neither includes nor excludes copyleft licenses.
  Apply and see.

Data residency ([data storage location](https://docs.sentry.io/organization/data-storage-location.md)):

- Chosen when the organization is created, US (Iowa) or EU (Frankfurt), and cannot be changed later without a new organization.
- Events, spans, logs, replays, releases and source maps live in the chosen region; user accounts, org settings, audit logs and cron check-ins stay in the US.

Rust ([tracing guide](https://docs.sentry.io/platforms/rust/guides/tracing.md), [axum guide](https://docs.sentry.io/platforms/rust/guides/axum.md), [crates.io](https://crates.io/crates/sentry)):

- `sentry` 0.49.6 (2026-11-16), with the `tracing` feature and `tower-axum-matched-path` for axum route names.
- Layers: `SpanLayer` (spans as transactions), `LogLayer` (events as Sentry logs), `ErrorLayer` (events as issues; give it an `ERROR` filter or every event counts against the error quota).
  The old `sentry::integrations::tracing::layer()` / `SentryLayer` are deprecated since 0.49.4 and combining them with `SpanLayer` can panic.
- Tower middleware: `NewSentryLayer` (a hub per request) and `SentryHttpLayer::new().enable_transaction()`.
- `sentry::init` must run before the Tokio runtime starts, so `#[tokio::main]` is not supported; build the runtime by hand.
- The layers sit beside the existing `fmt` JSON layer, so stdout logging is unchanged.

Next.js ([Next.js guide](https://docs.sentry.io/platforms/javascript/guides/nextjs.md), [manual setup](https://docs.sentry.io/platforms/javascript/guides/nextjs/manual-setup.md), [npm](https://www.npmjs.com/package/@sentry/nextjs)):

- `@sentry/nextjs` 11.24.0, peer `next` `^14 || ^15 || ^16`, Node 20.19 or later.
- App Router setup: `instrumentation.ts` with `export const onRequestError = Sentry.captureRequestError`, `instrumentation-client.ts`, `app/global-error.tsx`, `withSentryConfig` in `next.config.ts` (source map upload), optional `withServerActionInstrumentation`.
- `tunnel: true` plus `serveTunnelIntegration` routes browser events through our own origin, which avoids ad blockers and a CSP exception for the Sentry host.
- Pino and console integrations can forward logs to Sentry Logs.
- **Unconfirmed:** memory and latency overhead of the Node SDK.
  Sentry publishes overhead pages for mobile and Dart SDKs and for browser Session Replay, but none for Node or Next.js ([sitemap](https://docs.sentry.io/sitemap.md)).
  Node is capped at `--max-old-space-size=448` (ADR 0003), so measure memory with and without the SDK in the spike, and start with a low `tracesSampleRate`.

### GlitchTip (hosted)

- Free: 1,000 events per month, 30-day retention; Small is $15/month for 100k events; non-profit and open source discounts "starting at $5 per month" by email ([pricing](https://glitchtip.com/pricing)).
- Accepts "any Sentry-compatible SDK", with Rust and Next.js listed ([SDK docs](https://glitchtip.com/sdkdocs)).
- Ingests logs through the Sentry SDK and has uptime monitors, but uptime checks count toward events (ten checks equal one event), and does not support sessions ([pricing](https://glitchtip.com/pricing), [logs](https://glitchtip.com/documentation/logs), [uptime](https://glitchtip.com/documentation/uptime-monitoring)).
  A 1-minute uptime monitor alone is about 4,300 events a month, over the free tier.
- Uptime alerts are documented by email only ([uptime](https://glitchtip.com/documentation/uptime-monitoring)).
- Fine as a fallback if Sentry turns us down, since the same SDKs work; the 1,000-event cap is tight.

### Better Stack

- Free plan includes 100,000 exceptions per month, 3 GB logs kept 3 days, 10 monitors and heartbeats, 1 status page, Slack and email alerts ([pricing](https://betterstack.com/pricing)).
- Error tracking accepts existing Sentry SDKs ([errors docs](https://betterstack.com/docs/errors/start/)); Rust is not named.
- **Unconfirmed:** Rust SDK support in practice and data region.

## 4. Uptime alerting from outside

| Option | Free allowance | Alert channels on free | Notes |
|---|---|---|---|
| Sentry uptime | 1 monitor (25 with OSS plan) | Email only on Developer | Interval 1, 5, 10, 20, 30 or 60 min; issue after 3 consecutive failures by default ([uptime docs](https://docs.sentry.io/product/uptime-monitoring.md), [pricing](https://sentry.io/pricing/)) |
| UptimeRobot | 50 monitors, 5-minute interval, 1 status page | Email; Discord, Google Chat, Pushover, Pushbullet, Splunk; no webhook, Slack or Telegram on free | "Good for personal and commercial projects" ([pricing](https://uptimerobot.com/pricing/), [integrations](https://help.uptimerobot.com/en/articles/11361285-uptimerobot-integrations-basic-information-overview)) |
| Better Stack | 10 monitors and heartbeats, 1 status page | Slack and email | **Unconfirmed:** free check interval ([pricing](https://betterstack.com/uptime/pricing)) |
| Checkly Hobby | 10 uptime monitors, max frequency 2 min, 6 locations; 10k API and 1k browser check runs, hard-capped | Email, Slack, webhook | ([pricing](https://www.checklyhq.com/pricing/)) |
| Healthchecks.io Hobbyist | 20 jobs (heartbeat / dead-man's switch) | **Unconfirmed** per channel; SMS and WhatsApp credits only on Business plans | Useful to alert when a scheduled job stops checking in ([pricing](https://healthchecks.io/pricing/)) |
| GitHub Actions `schedule` | Free on public repos | Workflow failure notification to the user who last edited the cron | Shortest interval 5 minutes; delayed under load, especially on the hour, and runs may be dropped; disabled after 60 days without repo activity on public repos ([events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule)) |

WhatsApp:

- None of the free monitors above lists WhatsApp; UptimeRobot has no WhatsApp integration on any plan, and Healthchecks.io lists WhatsApp credits only on paid plans.
- A webhook-to-WhatsApp bridge needs the WhatsApp Business API or a third-party relay; **Unconfirmed** that any free path can post into a WhatsApp group.
- Practical: email to the maintainer, plus Discord or Telegram if the community wants a channel, and a human relaying to WhatsApp.

A scheduled GitHub Actions check is a poor primary monitor (dropped runs, 5-minute floor, silent disablement), but it is a good place to poll the Sevalla API for things no monitor can see, such as new `exit-codes` (crashes and OOM kills) or `ERROR` runtime log counts since the last run, using an `APP:READ` key.

## 5. Next.js 16 server logs

- Latest `next` is 16.5.1 ([npm](https://www.npmjs.com/package/next)).
- The standalone `server.js` reads `PORT` and `HOSTNAME` ([output](https://nextjs.org/docs/app/api-reference/config/next-config-js/output)).
- Incoming-request logging and fetch logging are development-only; in production Next.js prints no access log ([logging](https://nextjs.org/docs/app/api-reference/config/next-config-js/logging)).
  Sevalla's access logs cover that role.
- Errors thrown in Server Components reach the browser as a generic message with `error.digest`, which matches "the corresponding server-side logs" ([error.js](https://nextjs.org/docs/app/api-reference/file-conventions/error.md)).
  **Unconfirmed:** the exact plain-text format of the startup banner and server error lines Next 16 writes; they are not JSON, so Sevalla shows them as plain lines.
- `instrumentation.ts` `onRequestError(err, request, context)` receives every server error with `request.path`, `request.method` and `request.headers`, and `context.routePath`, `routerKind`, `routeType` ([instrumentation](https://nextjs.org/docs/app/api-reference/file-conventions/instrumentation)).
  That is the hook to log one JSON line per server error carrying `x-request-id` and the digest, and it is also what `@sentry/nextjs` uses.
- `pino` 10.4.0 is on Next's default `serverExternalPackages` list, so it is not bundled and works in the standalone server ([serverExternalPackages](https://nextjs.org/docs/app/api-reference/config/next-config-js/serverExternalPackages), [npm](https://www.npmjs.com/package/pino)).
  Log synchronously to stdout (no transports or worker threads); configure `messageKey: "message"`, a label `level` formatter, and a base field such as `service: "web"`.
- Request id: in Next 16 Middleware is renamed Proxy and runs on Node by default ([proxy](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)).
  Proxy can set `x-request-id` on the forwarded request with `NextResponse.next({ request: { headers } })`, so Server Components read it with `headers()` and the SSR client forwards it to Rust.
  Whether Rust or Proxy generates the id depends on issue #7's contract; either way one id per request should appear in both processes' JSON lines.

## Implications for this project

- **Logs:** Sevalla's runtime logs are enough for now: 30 days, search, attribute filters, JSON/CSV download, API and CLI, no drain.
  Make both processes emit one JSON object per line with a top-level `message`, a `level` label, `service` (`api` or `web`) and `request_id` at the root.
  For Rust that means `tracing_subscriber::fmt().json().flatten_event(true)` and recording the request id as a flattened field, not only inside a span; for Next that means pino with `messageKey: "message"`.
  Spike one deploy to confirm which key Sevalla maps to **Level** and how nested objects appear.
  Logs are stored in the US regardless of app location; keep personal data out of log lines.
- **Platform alerts:** Keep **Failed deployment** emails on, add a company usage alert (for example $20 budget at 80% and 100%) through the dashboard or API, and subscribe to status.sevalla.com.
  Sevalla has no crash, OOM, probe or resource alerts, and no DB alerts, so cover crashes through error reporting and an external monitor, and optionally a scheduled job that polls `exit-codes`.
- **Error reporting:** Use Sentry SaaS in the EU region: `sentry` 0.49 with `SpanLayer`, `LogLayer` and `ErrorLayer` (ERROR filter) plus the tower layers in Rust, and `@sentry/nextjs` 11 with `onRequestError`, `global-error.tsx` and the tunnel in Next.
  Start on the free Developer plan and apply for the OSS sponsorship (AGPL acceptance unconfirmed).
  Keep `SENTRY_DSN` optional so local dev and forks run without it, and measure Node memory overhead against the 448 MB heap cap.
  GlitchTip is the drop-in fallback since the SDKs are the same, but its free 1,000 events is tight.
- **Uptime:** Point Sentry's free uptime monitor at `/api/health/ready` (1-minute interval, email), and add UptimeRobot free on `/api/health/live` and the home page (5-minute interval, email plus Discord if wanted) so one monitor is independent of the error tracker.
  Do not rely on a scheduled GitHub Action as the uptime monitor; use it only for Sevalla-API checks and the existing drift and key-expiry jobs.
- **WhatsApp:** No free monitor posts to WhatsApp; alert by email (and Discord or Telegram if the community wants a channel), and relay to the WhatsApp group by hand.
