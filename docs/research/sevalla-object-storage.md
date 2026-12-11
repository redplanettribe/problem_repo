# Research: Sevalla object storage, and how Terraform and the Rust API reach it

Question: [#153](https://github.com/redplanettribe/problem_repo/issues/153), part of the open-for-posting map [#149](https://github.com/redplanettribe/problem_repo/issues/149).
Researched on 2026-12-11 against primary sources: docs.sevalla.com, the Sevalla OpenAPI spec (`https://api.sevalla.com/v3/openapi.json`), the `sevalla/sevalla` Terraform provider's docs and source at the pinned tag `v1.2.1`, Cloudflare's R2 docs, nextjs.org and the MinIO repository.
Prior Sevalla findings are in [sevalla-terraform.md](sevalla-terraform.md); Sevalla's docs change often, so re-check prices and limits before committing to them.

Nothing here was run: no bucket was created and no Terraform was applied.
Items marked **Unverified** could not be confirmed from a primary source and should be tested in a spike or asked to Sevalla support.

## 1. The product

- Sevalla object storage is S3-compatible buckets, each one a Cloudflare R2 bucket in Sevalla's own Cloudflare account ([overview](https://docs.sevalla.com/object-storage/overview.md), [infrastructure](https://docs.sevalla.com/platform/infrastructure.md)).
  It is the only object store Sevalla offers; a disk on a process is the other place for files, and it limits the process to one instance ([limits](https://docs.sevalla.com/platform/limits.md)).
- A bucket has a display name, a generated bucket name that never changes (the display name lowercased, cut to 27 characters, plus a hyphen and 5 random characters, such as `product-images-x7k2m`), an endpoint `https://<account-id>.r2.cloudflarestorage.com`, and one access key and secret key ([create](https://docs.sevalla.com/object-storage/create.md)).
- The keys read, write, list and delete objects in that one bucket only.
  They cannot list, create or delete buckets, and cannot change bucket settings such as CORS rules or public access ([connect](https://docs.sevalla.com/object-storage/connect.md)).

### Locations

- A bucket's location is an R2 location hint, chosen at creation and fixed after: `wnam`, `enam`, `weur`, `eeur`, `apac` or `oc`.
  It "isn't a data residency guarantee" ([overview](https://docs.sevalla.com/object-storage/overview.md), [locations](https://docs.sevalla.com/platform/locations.md)).
- The API, and so Terraform, creates a bucket in `enam` (Eastern North America) when no location is given ([create](https://docs.sevalla.com/object-storage/create.md)).
  `enam` is the hint that matches the application and database in `us-ashburn-1` ([ADR 0004](../adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md)).
- The API also takes a `jurisdiction` of `default`, `eu` or `fedramp`, fixed at creation; `default` is no restriction (OpenAPI, `POST /object-storage`).
  The dashboard docs do not mention it.

### Pricing and limits

| Item | Value | Source |
|---|---|---|
| Stored data | $0.02 per GB per month, no free allowance, measured as each hour's peak size | [pricing](https://docs.sevalla.com/billing/pricing.md) |
| Operations and egress | Free | [pricing](https://docs.sevalla.com/billing/pricing.md) |
| Buckets per company | 20 by default, raised by support | [limits](https://docs.sevalla.com/platform/limits.md) |
| Creating services through the API | 20 per hour per company, buckets included | [limits](https://docs.sevalla.com/platform/limits.md) |
| Object size | 5 TiB less 5 GiB; a single `PutObject` up to 5 GiB less 5 MiB | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Object key length | 1,024 bytes | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Writes to one key | 1 per second, then `429` | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Presigned URL lifetime | 1 second to 7 days | [R2 presigned URLs](https://developers.cloudflare.com/r2/api/s3/presigned-urls/) |

- The Sevalla company is shared with another project ([ADR 0004](../adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md)), so the 20 buckets are shared too.
  A Sevalla bucket that receives a database's external backups counts as one ([overview](https://docs.sevalla.com/object-storage/overview.md)).
- At $0.02 per GB, 10,000 images of 500 KB cost about $0.10 a month.

### S3 compatibility

- Sevalla points to Cloudflare's own compatibility table for what the S3 API supports ([connect](https://docs.sevalla.com/object-storage/connect.md)).
- R2 implements the object operations an image store needs: `PutObject` (with `Content-Type` and `Cache-Control`, and conditional headers such as `If-None-Match`), `GetObject`, `HeadObject`, `DeleteObject`, `DeleteObjects`, `CopyObject`, `ListObjectsV2` and multipart uploads ([R2 S3 API compatibility](https://developers.cloudflare.com/r2/api/s3/api/)).
- R2 does not implement object versioning, object tagging, ACLs or bucket policies ([R2 S3 API compatibility](https://developers.cloudflare.com/r2/api/s3/api/)).
- The region is always `auto`; `us-east-1` is accepted as an alias ([connect](https://docs.sevalla.com/object-storage/connect.md)).
- R2 is strongly consistent: a read after a write, a read after a delete and a listing all see the latest state at once ([R2 consistency](https://developers.cloudflare.com/r2/reference/consistency/)).
- Objects are encrypted at rest with AES-256 with no configuration, and R2 is designed for eleven nines of durability with a 99.9% availability SLA ([R2 data security](https://developers.cloudflare.com/r2/reference/data-security/), [R2 durability](https://developers.cloudflare.com/r2/reference/durability/)).

## 2. How an object reaches a browser

Sevalla documents three ways ([overview](https://docs.sevalla.com/object-storage/overview.md), [settings](https://docs.sevalla.com/object-storage/settings.md), [connect](https://docs.sevalla.com/object-storage/connect.md)):

| Way | URL | Cached | Notes |
|---|---|---|---|
| Through the application | Ours, such as `/api/...` | Only if we turn on the application's CDN, which is off by default | The Rust API reads the object with the bucket's keys and streams it. Counts against the application's bandwidth ($0.10 per GB). |
| Presigned `GET` URL | `<account-id>.r2.cloudflarestorage.com`, signed query string | No | Expires after at most 7 days; a bearer token for one object. |
| Public access | `https://<bucket-name>.sevalla.storage/<key>` | Yes, by Cloudflare's CDN | All or nothing: every object in the bucket becomes readable by anyone with its URL. Read-only. |

- A bucket is private until public access is turned on, in the dashboard, with `public_access = true` in Terraform, or through the API ([settings](https://docs.sevalla.com/object-storage/settings.md)).
- A bucket cannot have a custom domain: "you can't use a custom domain for a bucket" ([settings](https://docs.sevalla.com/object-storage/settings.md)).
  Public images would therefore load from `<bucket-name>.sevalla.storage`, never from `soluciones.redplanettribe.org`.
- Loading an image with `<img>` from the public domain needs no CORS rule; CORS rules matter only for script requests such as a browser upload ([settings](https://docs.sevalla.com/object-storage/settings.md)).
- Purging the public domain's cache removes every cached copy of the whole bucket; the API call takes no list of keys (OpenAPI, `POST /object-storage/{id}/cache/purge`).
  It needs a Sevalla API key with `OBJECT_STORAGE:UPDATE`, not the bucket's S3 keys.
- Presigned URLs work only on the S3 endpoint, not on a public domain, and R2 does not support presigned `POST`, the HTML form upload ([R2 presigned URLs](https://developers.cloudflare.com/r2/api/s3/presigned-urls/)).
  A browser can upload straight to the bucket only with a presigned `PUT` sent by script, which also needs a CORS rule ([connect](https://docs.sevalla.com/object-storage/connect.md)).
- **Unverified:** how long the public domain's CDN keeps an object, and whether it honours the object's own `Cache-Control`.
  Sevalla's docs say only that the CDN caches public objects and that a replaced or deleted file can still be served until a purge.
- **Unverified:** whether the public domain is rate limited.
  Cloudflare throttles R2's managed `r2.dev` public domain and calls it unfit for production ([R2 limits](https://developers.cloudflare.com/r2/platform/limits/)); `sevalla.storage` is Sevalla's own domain, and Sevalla documents no limit on it.

## 3. Terraform

### The provider can create the bucket

The provider version this repository pins, `sevalla/sevalla` `= 1.2.1` (`infra/production/versions.tf`), has both resources and a data source:

- `sevalla_object_storage`: required `display_name` (2 to 64 characters); optional `location` (default `enam`), `jurisdiction` (default `default`), `public_access` (default `false`) and `project_id`.
  Read-only: `id`, `bucket_name`, `endpoint`, `domain` (the public domain, null when private), `access_key` and `secret_key` (both sensitive), `status` ([resource doc at v1.2.1](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/docs/resources/object_storage.md)).
- `sevalla_object_storage_cors_policy`: `object_storage_id`, `allowed_origins`, `allowed_methods`, optional `allowed_headers` ([resource doc at v1.2.1](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/docs/resources/object_storage_cors_policy.md)).
- `data.sevalla_object_storage`, whose `access_key` and `secret_key` are always null ([data source doc at v1.2.1](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/docs/data-sources/object_storage.md)).

The provider's acceptance tests create, rename and destroy a bucket and a CORS rule against the real API on weekdays ([resource_test.go](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/internal/services/objectstorage/resource_test.go), [acceptance.yml](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/.github/workflows/acceptance.yml)).

**Unverified:** that it works in this company with this repository's setup.
The claim rests on the provider's docs, source and tests, not on an apply of ours; a spike should create a bucket once before a spec depends on it.

### What the source shows ([resource.go](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/internal/services/objectstorage/resource.go), [models.go](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/internal/services/objectstorage/models.go))

- The S3 keys are returned only by the create call, and the provider keeps them in state afterwards.
  The OpenAPI spec says the same of `access_key` and `secret_key`: "Only returned when the bucket is first created".
  The secret key therefore sits in the GCS state beside the database password and the SES key, and Terraform can pass it to `sevalla_application_environment_variable` without anyone copying it, as it does for SES ([ADR 0016](../adr/0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)).
- An imported bucket has null keys.
  A bucket made by hand and imported later could not feed the application's env vars from Terraform, so the bucket should be created by Terraform from the start.
- Changing `location` or `jurisdiction` replaces the bucket.
  Destroying the resource calls the API's delete, which empties the bucket, revokes its keys and removes it, irreversibly; the provider waits up to 30 minutes for it.
  The bucket needs `lifecycle { prevent_destroy = true }`, like the database.
- Toggling `public_access` is an in-place update that enables or disables the public domain.
- The provider has no resource or attribute for rolling the keys.
  Rolling them in the dashboard, the CLI or the API (`POST /object-storage/{id}/rotate-credentials`, grace period 0 to 168 hours) returns new keys that Terraform never sees: its state keeps the old ones and it reports no drift ([settings](https://docs.sevalla.com/object-storage/settings.md)).
  Rotation through Terraform alone means replacing the bucket, which deletes every object.
  **Unverified:** a workable rotation path. The likely one is rolling by hand with a grace period and setting the two env vars outside the bucket resource's attributes; it needs a design and a test.
- The provider has no setting for lifecycle rules, versioning or the CDN cache; the API has none for the first two either (OpenAPI, the 15 `/object-storage` operations).

### Scoped keys ([ADR 0004](../adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md))

- API keys have an `OBJECT_STORAGE` resource type with `CREATE`, `READ`, `UPDATE` and `DELETE`, and the dashboard can limit each to specific buckets ([API keys](https://docs.sevalla.com/developer-tools/api-keys.md)).
  `sevalla_api_key`'s `capabilities` take `id_resource` for any permission ([resource doc at v1.2.1](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/docs/resources/api_key.md)), as `infra/access/` already uses for the application and database.
- What each permission allows on a bucket (OpenAPI, `x-required-permissions`):

  | Permission | Operations |
  |---|---|
  | `OBJECT_STORAGE:CREATE` | Create a bucket |
  | `OBJECT_STORAGE:READ` | Get and list buckets, list CORS rules, list objects |
  | `OBJECT_STORAGE:UPDATE` | Rename, move to a project, enable or disable public access, create, update and delete CORS rules, purge the cache, roll the keys, and delete objects |
  | `OBJECT_STORAGE:DELETE` | Delete the bucket |

- Consequences for the three CI keys, if the bucket joins `infra/production/`:
  - `ci-plan` needs `OBJECT_STORAGE:READ` on the bucket, or every plan fails with `403` when it refreshes the resource.
  - `ci-apply` needs `OBJECT_STORAGE:READ` and `OBJECT_STORAGE:UPDATE` on the bucket to apply in-place changes.
    `UPDATE` is wider here than on a database: it can delete objects, roll the S3 keys and make the bucket public.
    Leaving `UPDATE` off `ci-apply` keeps all of that maintainer-local, at the cost of CI failing on any change to the bucket or its CORS rules.
  - No CI key gets `CREATE` or `DELETE`, so creating the bucket is a maintainer-local apply with a short-lived broad key, as ADR 0004 already requires for every resource.
  - The keys are scoped by the bucket's ID, which exists only after that apply, so the order is: create the bucket in `infra/production/`, output its ID, then add the capabilities in `infra/access/`.
    Updating a key's permissions keeps its token ([API keys](https://docs.sevalla.com/developer-tools/api-keys.md)), and `capabilities` carries no replace-on-change in the provider ([apikey/resource.go](https://github.com/sevalla/terraform-provider-sevalla/blob/v1.2.1/internal/services/apikey/resource.go)), so the GitHub secrets should not need copying again.
- **Unverified:** that the API enforces `id_resource` for `OBJECT_STORAGE`.
  The docs say a limited permission returns `403` for any other resource ([API keys](https://docs.sevalla.com/developer-tools/api-keys.md)); ADR 0004 records a fallback for the case where it does not.
- **Unverified:** whether `GET /object-storage/{id}` ever returns the S3 keys.
  Sevalla's dashboard docs list that call under "Get a bucket's endpoint and keys" ([create](https://docs.sevalla.com/object-storage/create.md)), while the OpenAPI spec and the provider say the keys come back only at creation.
  It matters for `ci-plan`: if the call returned them, a read-only key could read the bucket's write credentials. They are in the state `ci-plan` already reads either way.

## 4. The Rust API

### Authentication and requests

- The API authenticates with the bucket's access key and secret key, signing each request with AWS Signature Version 4, service `s3`, region `auto` ([connect](https://docs.sevalla.com/object-storage/connect.md), [R2 presigned URLs](https://developers.cloudflare.com/r2/api/s3/presigned-urls/)).
  There is no workload identity and no other credential type.
- The endpoint is account-wide, so the bucket goes in the path: `https://<account-id>.r2.cloudflarestorage.com/<bucket-name>/<key>` ([connect](https://docs.sevalla.com/object-storage/connect.md)).
- The backend already signs SigV4 itself for SES, in `backend/crates/api/src/members/infrastructure/sigv4.rs`, over hyper and rustls, with the service and region as parameters ([ADR 0016](../adr/0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)).
  The same signer can sign `PutObject`, `GetObject` and `DeleteObject`; it is private to `members` today and its request type assumes an empty query string, so it would move and, for presigned URLs or listings, grow.
  **Unverified:** that R2 accepts requests signed by that signer as it stands. S3 requires an `x-amz-content-sha256` header that SES does not, and S3 canonicalises the path differently from other AWS services; test against R2 or a stand-in before choosing between extending the signer and adding an S3 crate.
- Sevalla's own examples turn the AWS SDK's default request checksums off (`WHEN_REQUIRED`) because they break presigned uploads ([connect](https://docs.sevalla.com/object-storage/connect.md)); a hand-written client sends none, so this bites only if an SDK is adopted.

### Environment variables

Sevalla's examples use four names of the application's own choosing, `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY_ID` and `S3_SECRET_ACCESS_KEY`, and note that "the names are your choice" ([connect](https://docs.sevalla.com/object-storage/connect.md)).

- `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and `AWS_REGION` are taken: they carry the SES key ([ADR 0016](../adr/0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)).
  The bucket's variables need names of their own.
- The values all come from `sevalla_object_storage` attributes: `endpoint`, `bucket_name`, `access_key`, and `secret_key` as a secret variable.
  A fifth, `domain`, is needed only if images are served from the public domain.
- A switch that picks the adapter, as `LOGIN_CODE_SENDER` does (`ses` in production, `log` in Compose), would let the local stack run without a bucket.
- Terraform sets the variables before any code reads them ([ADR 0007](../adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)); Sevalla applies changed variables on the next deploy ([connect](https://docs.sevalla.com/object-storage/connect.md)).

### Uploads and the no-JavaScript rule

- An upload that works as a plain form POST with no client JavaScript ([ADR 0001](../adr/0001-nextjs-as-thin-ssr-frontend.md)) must go to the Rust API as `multipart/form-data`, and the API then writes the object.
  The alternative Sevalla documents, a browser upload straight to the bucket, needs a presigned `PUT` sent with `fetch`, and R2 has no presigned `POST` for an HTML form ([connect](https://docs.sevalla.com/object-storage/connect.md), [R2 presigned URLs](https://developers.cloudflare.com/r2/api/s3/presigned-urls/)).
  So the bucket needs no CORS rule.
- Such an upload passes through Next.js, which forwards `/api/*` to Rust ([ADR 0003](../adr/0003-nextjs-fronts-rust-in-one-container.md)), and `frontend/proxy.ts` runs on every request.
  When a proxy is used, Next.js buffers the request body in memory up to `experimental.proxyClientMaxBodySize`, 10 MB by default; a larger body is truncated with a warning ([Next.js docs](https://nextjs.org/docs/app/api-reference/config/next-config-js/proxyClientMaxBodySize)).
  Image size limits have to stay under that, or the limit has to be raised.
  **Unverified:** that this limit applies to a body forwarded by a rewrite, as opposed to one read by a route handler; test an upload through `just prod-local`.
- Cloudflare waits up to 185 seconds for the application to answer ([limits](https://docs.sevalla.com/platform/limits.md)).
  **Unverified:** the largest request body Sevalla's Cloudflare layer accepts for an application; the limits page does not give one.
- The web process is S1 with 1 GB for Node and Rust together ([sevalla-terraform.md](sevalla-terraform.md)), so buffering or re-encoding images in memory needs a size cap.

### The local Compose stack and tests ([ADR 0005](../adr/0005-local-dev-runs-entirely-in-docker-compose.md))

`compose.yaml` has no object store today, and no test talks to one.
Two shapes fit the repository:

- **An adapter chosen by an environment variable**, as the sender of a **Login code** is: an S3 adapter in production and one that keeps files on a volume (or in memory, for tests) elsewhere.
  It needs no new container and no credentials, and `ARCHITECTURE.md` already tests "an adapter that calls another service" against a stand-in on loopback inside the adapter's own file.
  It does not exercise the real S3 path in `just dev` or `just prod-local`.
- **An S3-compatible server as a Compose service**, with the S3 adapter pointed at it by the same variables production uses.
  It exercises the real path, at the cost of one more pinned image and a bucket to create at start.
  MinIO, the usual choice, is no longer one: its repository was archived and its README reads "THIS REPOSITORY IS NO LONGER MAINTAINED" ([minio/minio](https://github.com/minio/minio)).
  Cloudflare's own local R2 serves an S3 endpoint, but only from inside a Worker development server run by Wrangler or the `cf` CLI ([R2 local development](https://developers.cloudflare.com/r2/local-development/)).
  **Unverified:** which maintained S3 server (Garage, SeaweedFS and others exist) is small, pinnable by digest and close enough to R2; none was evaluated here.

Either way, `backend/openapi.json` and the generated types are unaffected by the choice, and tests never reach the real bucket.

## 5. Backup, deletion and lifecycle

- Sevalla documents no backup, versioning, soft delete or trash for buckets.
  A deleted object "can't be recovered", and neither can a deleted bucket ([objects](https://docs.sevalla.com/object-storage/objects.md), [settings](https://docs.sevalla.com/object-storage/settings.md)).
  R2 has no object versioning to fall back on ([R2 S3 API compatibility](https://developers.cloudflare.com/r2/api/s3/api/)).
- `DeleteObject` with the bucket's keys is immediate and strongly consistent: later reads fail at once, everywhere ([R2 consistency](https://developers.cloudflare.com/r2/reference/consistency/)).
  So erasing an image when a **Member** leaves the site or removes a post is one S3 call per object, and nothing of ours keeps a copy.
- The exception is the public domain.
  A deleted object can still be served from Cloudflare's cache until the cache is purged, and the purge is for the whole bucket and needs a Sevalla API key the application does not have ([settings](https://docs.sevalla.com/object-storage/settings.md), section 2).
  Serving through the application or through presigned URLs has no such copy, unless we turn on the application's own CDN: that caches a `200` for 30 days when the response has no `Cache-Control` ([caching](https://docs.sevalla.com/applications/caching.md)).
- A presigned `GET` URL for a deleted object stops working at once, because it is not cached.
- Database backups are dumps kept 7 days by default ([sevalla-terraform.md](sevalla-terraform.md)).
  They hold whatever rows point at images, never the objects; a restore after an erasure brings back rows whose objects are gone, which [ADR 0017](../adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) already handles for **Members** by reapplying leaves.
- An upload that fails halfway leaves nothing: R2 returns success only once the object is persisted ([R2 durability](https://developers.cloudflare.com/r2/reference/durability/)).
  An object written whose database row is never committed is an orphan that only our own clean-up can find; `ListObjectsV2` works with the bucket's keys for that.
- R2 has lifecycle rules that expire objects by prefix and age, and by default expires unfinished multipart uploads after 7 days ([R2 object lifecycles](https://developers.cloudflare.com/r2/buckets/object-lifecycles/)).
  **Unverified:** that a Sevalla bucket's keys may set one. Sevalla exposes no lifecycle setting in the dashboard, API or Terraform, managing lifecycles is a bucket-level action in R2, and Sevalla says its keys "can't change bucket settings". Assume no lifecycle rules and clean up in the application.
- Deleting the bucket fails while it is a database's backup target ([settings](https://docs.sevalla.com/object-storage/settings.md)); keep the images bucket separate from any backup bucket.

## Implications for this project

- **Product:** One private Sevalla bucket in `enam`, `jurisdiction` left at `default`, costs cents a month and needs no second vendor.
  It is R2 underneath, so R2's docs are the reference for S3 behaviour.
- **Terraform:** Add `sevalla_object_storage` to `infra/production/` with `prevent_destroy`, created in a maintainer-local apply, and feed its `endpoint`, `bucket_name`, `access_key` and `secret_key` to the application's env vars.
  Add `OBJECT_STORAGE:READ` (and decide on `UPDATE`) for the bucket to the CI keys in `infra/access/`, and amend ADR 0004, which names only the application and the database.
  Run a spike first: create a bucket, confirm the keys land in state, and confirm a bucket-scoped key is refused elsewhere.
- **Key rotation:** There is no Terraform path that keeps the objects.
  Decide the hand procedure and whether the weekly key-age check should cover this key, as it does the SES one.
- **Serving:** Public access is all or nothing, on a `sevalla.storage` domain, with a cache the application cannot purge per object.
  If erasure must take effect at once, serve images through the Rust API (or redirect to short-lived presigned URLs) and keep the bucket private; if a public bucket is wanted for cost or speed, the delay and the whole-bucket purge have to be accepted in the **Privacy notice** and the removal flow.
- **Uploads:** They go through the Rust API as a multipart form POST, which keeps ADR 0001 intact; mind the 10 MB proxy buffer in Next.js and the 1 GB instance.
- **Rust client:** Reuse the SigV4 signer with service `s3` and region `auto` if a test against R2 passes; name the variables apart from the `AWS_*` ones SES owns.
- **Local and tests:** The cheapest fit is an adapter switch like `LOGIN_CODE_SENDER`, with a filesystem or in-memory adapter in Compose and tests; an S3 server in Compose is the alternative, and MinIO is not available for it.
- **Erasure:** With a private bucket, deleting the object is the whole erasure; there are no backups or versions of objects to chase, and equally none to restore from.
