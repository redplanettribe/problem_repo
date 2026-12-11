# Research: accepting, cleaning and serving images that Members upload

Question: [#154](https://github.com/redplanettribe/problem_repo/issues/154), part of the map [#149](https://github.com/redplanettribe/problem_repo/issues/149).
Researched on 2026-12-11 against primary sources: docs.rs for `axum` 0.8.9, `tower-http` 0.7.1, `image` 0.25.10 and `tokio`, the crates.io API, rustsec.org, nextjs.org, the OWASP File Upload Cheat Sheet, MDN, the WHATWG MIME Sniffing standard, docs.sevalla.com, and the Cloudflare and Microsoft pages for their scanning tools.
The object store itself is researched in [#153](https://github.com/redplanettribe/problem_repo/issues/153); here it is only "an S3-like bucket".
What the law requires is [#150](https://github.com/redplanettribe/problem_repo/issues/150).

Nothing here was compiled or run: no crate was added, `cargo deny` was not executed, and no upload was sent through the stack.
Items marked **Unconfirmed** could not be confirmed from a primary source and should be tested in a spike or decided in the ticket named.

## 1. Where the code stands today

- The backend is `axum` 0.8.9 with `tower-http` 0.7.1 (features `request-id`, `trace`, `util`), `tokio` 1.54.1 and Rust 1.100.1; the workspace forbids `unsafe_code` in its own crates (`backend/Cargo.toml`, `backend/rust-toolchain.toml`).
- No route sets a body limit, reads a multipart body or sets a security header such as `X-Content-Type-Options`; `Cargo.lock` holds no `multer` and no image crate.
- The CSRF middleware wraps every route and refuses a write whose `Sec-Fetch-Site` is not `same-origin`, falling back to `Origin` against `PUBLIC_ORIGIN` (`backend/crates/api/src/http/csrf.rs`).
  A multipart form POST is a write like any other, so an upload route is covered without asking.
- The browser reaches Rust only through Next.js: the `rewrites()` rule forwards `/api/*` to `127.0.0.1:8081` ([ADR 0003](../adr/0003-nextjs-fronts-rust-in-one-container.md)), and `frontend/proxy.ts` runs on every path except Next's static assets, so on every `/api` request too.
- Both processes share one 1 GB instance, with Node's heap capped at 448 MB ([ADR 0003](../adr/0003-nextjs-fronts-rust-in-one-container.md)).
- `deny.toml` fails on every RustSec advisory, unmaintained and unsound included, allows only the listed licences, and accepts crates.io as the only source.

## 2. Accepting the upload

### The form

- A file reaches the API from a plain `<form method="post" enctype="multipart/form-data">` with an `<input type="file">`; no client JavaScript is involved, so the constraint of [ADR 0001](../adr/0001-nextjs-as-thin-ssr-frontend.md) holds.
- `accept` on the input is a hint: it "doesn't validate the types of the selected files", the person can usually override it, and it must be "backed up by appropriate server-side validation" ([MDN, `<input type="file">`](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/file)).
- HTML has no attribute that limits a file's size; without JavaScript the browser sends the whole file before the server can refuse it ([MDN, `<input type="file">`](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/file) offers only `File.size` from script).
- A consequence of the form POST and its `303`: when the API refuses the form (a title too long, an image too large), the browser does not keep the chosen file, so the **Member** picks it again.
  The spec for posting a **Problem** should know this.
- **Unconfirmed:** iPhones store photos as HEIC, and Safari on iOS is widely reported to convert them to JPEG when `accept` does not list HEIC.
  I found no Apple or WebKit page that says so; test it on a device, because the `image` crate has no HEIC decoder (its formats are in [section 3](#3-cleaning-the-image)).

### axum's `Multipart`

- `axum::extract::Multipart` is behind the crate feature `multipart`, which pulls in `multer` ^3.0 ([Multipart](https://docs.rs/axum/0.8.9/axum/extract/struct.Multipart.html), [crates.io axum 0.8.9](https://crates.io/api/v1/crates/axum/0.8.9)).
- It consumes the body, so it "must be last if there are multiple extractors in a handler" ([Multipart](https://docs.rs/axum/0.8.9/axum/extract/struct.Multipart.html)).
- Fields arrive in the order the browser sent them, one at a time from `next_field()`; a `Field` offers `name()`, `file_name()` and `content_type()`, and its data whole with `bytes()` or in pieces with `chunk()` ([Field](https://docs.rs/axum/0.8.9/axum/extract/multipart/struct.Field.html)).
- `file_name()` and `content_type()` are what the client wrote in the part's headers.
  OWASP: "don't trust the Content-Type header as it can be spoofed", and replace the client's file name with one the application generates ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)).
  Neither needs to be read at all: the format comes from the bytes and the name from us.
- **Unconfirmed:** how `utoipa` 6 documents a `multipart/form-data` request body, and what `openapi-typescript` generates for it; the site posts the form from the browser, so the generated type may never be called.

### Size limits, layer by layer

| Layer | Limit | Over the limit | Source |
|---|---|---|---|
| Cloudflare, in front of Sevalla | 100 MB on Free and Pro plans, 200 MB on Business | `413` | [Cloudflare limits](https://developers.cloudflare.com/workers/platform/limits/) |
| Cloudflare, waiting for the answer | 185 s | `524` | [Sevalla limits](https://docs.sevalla.com/platform/limits.md) |
| Next.js `proxy.ts` | 10 MB buffered in memory per request | the body is silently cut, no error | [`proxyClientMaxBodySize`](https://nextjs.org/docs/app/api-reference/config/next-config-js/proxyClientMaxBodySize) |
| axum extractors | 2 MB | the extractor rejects the request | [DefaultBodyLimit](https://docs.rs/axum/0.8.9/axum/extract/struct.DefaultBodyLimit.html) |

- **Unconfirmed:** which Cloudflare plan Sevalla's ingress is on, so the 100 MB figure is Cloudflare's lowest and not a Sevalla statement; Sevalla's limits page names no request body size.
- The Next.js limit is the one that bites.
  "When proxy is used, Next.js automatically clones the request body and buffers it in memory", 10 MB by default; past it "only the partial body will be available" and "the request will not fail or return an error to the client" ([`proxyClientMaxBodySize`](https://nextjs.org/docs/app/api-reference/config/next-config-js/proxyClientMaxBodySize)).
  The option is `experimental.proxyClientMaxBodySize`, marked experimental and "not recommended for production".
  This repository has a `proxy.ts` whose matcher covers `/api`, so an upload over 10 MB would reach Rust cut short, and each upload is held in Node's 448 MB heap while it passes.
- **Unconfirmed:** that a body forwarded by `rewrites()` is the buffered, cut one (the page's example is a Route Handler, not a rewrite), and how much memory Node spends per forwarded upload.
  A spike should POST 1, 9 and 11 MB files through the production image and watch Node's memory.
- The ways out, none of which reopens ADR 0001: keep the API's limit well under 10 MB (the simplest), raise the experimental option, or take the upload route out of the proxy's matcher and let Rust issue the request id for it.
- `DefaultBodyLimit` is applied by `Bytes`-based extractors and by `Multipart`, which "limits the request body size to 2MB" by default; `DefaultBodyLimit::max(n)` as a layer on one route raises it for that route alone ([DefaultBodyLimit](https://docs.rs/axum/0.8.9/axum/extract/struct.DefaultBodyLimit.html), [Multipart](https://docs.rs/axum/0.8.9/axum/extract/struct.Multipart.html)).
  So only the route that takes an image needs a higher limit, and every other route keeps 2 MB.
- `tower_http::limit::RequestBodyLimitLayer` (feature `limit`, not enabled today) differs in that it answers `413 Payload Too Large` from `Content-Length` "before reading any of the body" and applies whatever the handler does with the body ([tower-http limit](https://docs.rs/tower-http/0.7.1/tower_http/limit/index.html)).
  It is optional here: `DefaultBodyLimit::max` on the route is enough when the handler uses `Multipart`.
- The limit is on the whole request, so it must leave room for the text fields and for every image the form carries; how many images a **Problem** has is [#161](https://github.com/redplanettribe/problem_repo/issues/161)'s decision.
- Unsourced, for sizing: a phone photo as a JPEG is commonly 2 to 8 MB, so a limit of about 8 MB per request fits one photo under the 10 MB proxy buffer; several photos per form do not fit without raising that buffer.

## 3. Cleaning the image

OWASP's advice for images is to decode and re-encode: rewriting the image "explicitly removing unnecessary metadata", with the warning that it "does not guarantee that all malicious content is removed" ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)).
A file made of freshly encoded pixels carries nothing of the original's bytes: no EXIF, no trailing data, no second file format hidden in it.

### The `image` crate

- `image` 0.25.10 (2026-03-10, MIT OR Apache-2.0, the image-rs organization) decodes and encodes in pure Rust ([crates.io](https://crates.io/crates/image)).
- Its default features are every format plus `rayon`, including `avif`, which pulls the AV1 encoder `ravif`.
  With `default-features = false, features = ["jpeg", "png", "webp"]` the tree is small ([crates.io image 0.25.10](https://crates.io/api/v1/crates/image/0.25.10)).
- JPEG decoding is `zune-jpeg`; the JPEG encoder is inside `image` itself (the `jpeg` feature enables only `zune-core` and `zune-jpeg`).
- WebP is `image-webp`, and "right now only lossless encoding is supported" ([WebPEncoder](https://docs.rs/image/0.25.10/image/codecs/webp/struct.WebPEncoder.html)).
  So WebP can be accepted, but the practical output format for a photo is JPEG; AVIF output would need `ravif` and was not examined.

### Verifying the real format

- `ImageReader::with_guessed_format()` makes "a format guess based on the content" (the magic bytes), and `format()` returns it ([ImageReader](https://docs.rs/image/0.25.10/image/struct.ImageReader.html)).
  The handler compares that with its own allowlist (JPEG, PNG, WebP) and refuses the rest, SVG and GIF included; a format whose feature is off cannot be decoded at all.
- OWASP says a signature check "should not be used on its own" ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)).
  Here the full decode is the real check: bytes that are not a valid image of that format fail to decode.

### Decoding safely

- The threat is a small file that declares enormous dimensions.
  Decoded size is width x height x bytes per pixel: a 4000 x 3000 photo is 36 MB as RGB8, an 8000 x 6000 one is 144 MB, and 192 MB as RGBA8 (arithmetic, not a source).
- `Limits` has `max_image_width` and `max_image_height`, which are strict (a decoder that cannot enforce them must fail), and `max_alloc`, 512 MiB by default, which is best effort: "some decoders may ignore it" ([Limits](https://docs.rs/image/0.25.10/image/struct.Limits.html)).
  512 MiB is half the instance, so the default is not a safe setting here.
- `ImageReader::into_dimensions()` reads the dimensions without decoding the pixels ([ImageReader](https://docs.rs/image/0.25.10/image/struct.ImageReader.html)).
  Checking width x height against our own pixel budget before `decode()`, and setting `Limits` as well, does not depend on each decoder honouring `max_alloc`.
- **Unconfirmed:** which of `zune-jpeg`, `png` and `image-webp` honour `max_alloc`, and the peak memory of decoding a progressive JPEG or resizing; measure with real phone photos.
- Decoding and resizing are CPU work of tens to hundreds of milliseconds, so they belong in `tokio::task::spawn_blocking`, and the docs say that for CPU-bound work "a semaphore or some other synchronization primitive should be used to limit the number of computations" ([spawn_blocking](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)).
  A semaphore of one or two permits is also what bounds memory: peak use is the permits times the pixel budget, next to Node in 1 GB.
  A blocking task "cannot be aborted", so a time limit on the request does not stop a decode already running.
- A decoder bug is contained by Rust's memory safety only as far as the decoders avoid `unsafe`; the workspace's `forbid` covers our crates, not dependencies.
  rustsec.org lists two advisories for `image`, from 2019 and 2020, and has no page for `zune-jpeg`, `png`, `image-webp`, `moxcms` or `multer` (checked 2026-12-11) ([RustSec: image](https://rustsec.org/packages/image.html)).

### Orientation, resizing and re-encoding

- A phone stores a portrait photo as landscape pixels plus an EXIF orientation tag.
  Dropping EXIF without applying it turns photos sideways, so the order is: `decoder.orientation()`, decode, `DynamicImage::apply_orientation()`, then encode ([ImageDecoder](https://docs.rs/image/0.25.10/image/trait.ImageDecoder.html), [DynamicImage](https://docs.rs/image/0.25.10/image/enum.DynamicImage.html)).
- `resize()` keeps the aspect ratio and scales "to the maximum possible size that fits within the bounds", with a chosen filter; `thumbnail()` scales down with "a fast integer algorithm" ([DynamicImage](https://docs.rs/image/0.25.10/image/enum.DynamicImage.html)).
  The docs do not say `resize()` never enlarges, so the code should skip it when the image already fits.
- Producing every size at upload (for example one for the **Problem** page and one for the list) means serving never processes an image; `next.config.ts` already sets `images: { unoptimized: true }`, so Next.js resizes nothing.
- JPEG has no transparency: a PNG or WebP with an alpha channel must be flattened onto a background colour before encoding, or kept as PNG.
- `fast_image_resize` 6.2.0 (MIT OR Apache-2.0) is the faster alternative for the resize step alone; it was not examined, and `image`'s own resize is enough to start.

### EXIF and other metadata

- An `image` encoder writes pixels; EXIF and an ICC profile are written only when the code calls `set_exif_metadata()` or `set_icc_profile()` on the encoder ([ImageEncoder](https://docs.rs/image/0.25.10/image/trait.ImageEncoder.html)).
  So decode-then-encode strips EXIF (GPS position, device, time), XMP and IPTC by construction, and nothing has to parse them.
  The docs imply this rather than state it; a test should assert that a photo with GPS EXIF comes out without it.
- Colour: phone photos often carry a wide-gamut ICC profile, and dropping it shifts colours slightly.
  The options are to copy `decoder.icc_profile()` into the encoder (an ICC profile holds no location) or to convert to sRGB.
  **Unconfirmed:** the API `image` 0.25.10 offers for converting to sRGB with its `moxcms` dependency.
- Stripping is only complete if the original upload is not kept.
  Storing the cleaned files only, never the original bytes, is the choice that keeps location data out of the bucket.
- `img-parts` 0.4.2 removes metadata chunks without re-encoding, which keeps quality but leaves the original bytes in place: no defence against a malformed or polyglot file, so it does not replace the decode.

### What `cargo deny` makes of them

Licences as crates.io reports them for the versions that would resolve; all are on the `deny.toml` allowlist.
**Unconfirmed** until `just check-backend` runs with the crates added: the exact resolved tree, the `multiple-versions` warnings (`png` wants `miniz_oxide` ^0.8 while `flate2` 1.1.11 wants ^0.9), and the `advisories` result.

| Crate | Version | Licence | Brought by |
|---|---|---|---|
| `multer` | 3.1.0 | MIT | axum's `multipart` feature |
| `encoding_rs` | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | `multer` |
| `image` | 0.25.10 | MIT OR Apache-2.0 | direct |
| `zune-jpeg`, `zune-core` | 0.5.15, 0.5.4 | MIT OR Apache-2.0 OR Zlib | `image` feature `jpeg` |
| `png` | 0.18.1 | MIT OR Apache-2.0 | `image` feature `png` |
| `fdeflate`, `flate2`, `miniz_oxide`, `crc32fast`, `bitflags` | | MIT OR Apache-2.0 (or wider) | `png` |
| `simd-adler32` | 0.3.10 | MIT | `fdeflate` |
| `image-webp` | 0.2.5 | MIT OR Apache-2.0 | `image` feature `webp` |
| `quick-error` | 2.0.1 | MIT/Apache-2.0 | `image-webp` |
| `moxcms`, `pxfm` | 0.8.x, 0.1.x | BSD-3-Clause OR Apache-2.0 | `image` (not optional) |
| `bytemuck`, `byteorder-lite`, `num-traits` | | MIT-compatible, all allowed | `image` (not optional) |

- Crates to keep out, because their licence is not on the allowlist: `mozjpeg` 0.10.13 (IJG) and `jpeg-encoder` 0.7.1 ((MIT OR Apache-2.0) AND IJG); neither is needed.
- `kamadak-exif` has an advisory on rustsec.org (RUSTSEC-2021-0143) and is not needed either, since `image` exposes the orientation.
- C libraries (libvips, ImageMagick) were not examined: they would add system libraries to an image that today holds one static Rust binary and Node.
- Architecture: `image` and `multer` are framework crates in the sense of [`ARCHITECTURE.md`](../../ARCHITECTURE.md), so they belong in `api`, behind a port the use case in `domain` calls, and `image` is a candidate for the `[[bans.deny]]` list that keeps such crates out of `domain`.

## 4. Serving

### What stops an image from being served as something executable

- We choose the stored format, so the `Content-Type` is a constant we write (`image/jpeg`), never the client's header and never a guess from a file name.
- The object's name is ours as well: OWASP calls a random name such as a UUID "essential" and recommends serving through a handler "that maps IDs to stored filenames" ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)).
- `X-Content-Type-Options: nosniff` makes the browser use "the supplied `Content-Type` as-is instead of examining the content", for navigations included, so a response declared `image/jpeg` is not interpreted as HTML ([MDN](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/X-Content-Type-Options)).
  Inside an `<img>`, browsers sniff only among image types whatever the header says ([MIME Sniffing, section 8.2](https://mimesniff.spec.whatwg.org/)), which executes nothing.
- `Content-Security-Policy: default-src 'none'; sandbox` on the image response is a second lock: `sandbox` prevents "the execution of plugins and scripts" and gives the response an opaque origin, so even a response somehow rendered as a document could not run script or read the session cookie's origin; it works only as a header ([MDN, CSP sandbox](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/sandbox)).
- SVG is the one image format that is a document with script; it is not on the allowlist and the `image` crate does not decode it.
- `Cross-Origin-Resource-Policy` decides whether other sites may embed the images: `same-origin` blocks hotlinking, `cross-origin` allows it ([MDN](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Cross-Origin-Resource-Policy)).
  A link preview or a shared **Problem** fetches the image from elsewhere, so `same-origin` has a cost.

### A path on the site or a separate origin

OWASP's order of preference for storage is "a different host", then outside the webroot ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)); the bucket satisfies it either way, because nothing in it is ever executed by a server.
The open choice is who answers the browser:

| | Rust answers at `/api/v1/...` | The bucket's public address |
|---|---|---|
| Origin | the site's own, through the Next.js rewrite | a different one, so no cookie of the site is ever sent to it |
| Headers | all of the above, set in the handler | only what the store lets an object carry; **Unconfirmed**, for #153 |
| Load | each image passes Node and Rust on the 1 GB instance unless Cloudflare caches it | none on the container |
| Hiding an image | the handler stops answering at once | delete the object, and purge whatever cached it |
| ADR 0001 | untouched: a `GET` route in Rust, not a Route Handler | untouched |

- Because every stored file is our own re-encoded JPEG, serving from the site's origin is defensible; the separate origin is defence in depth, not a necessity.
- **Unconfirmed:** whether Cloudflare, in front of Sevalla, caches a response from `/api/...` that carries `Cache-Control: public`, and whether a maintainer can purge it; without that, the first column costs a pass through two processes per image view.

### Caching

- A stored image never changes if its key is random and a replacement gets a new key, so it can be served `Cache-Control: public, max-age=31536000, immutable`.
- That conflicts with hiding: a browser or cache that holds the image keeps showing it until the entry expires, whatever the API does.
  A shorter `max-age`, or an `ETag` with revalidation, trades bandwidth for how quickly a hidden image disappears; [#159](https://github.com/redplanettribe/problem_repo/issues/159) and [#161](https://github.com/redplanettribe/problem_repo/issues/161) should decide knowing this.

## 5. Unlawful or abusive images on a site with no moderators

Nothing found removes the need for a person: the automated tools match known material only, and none is confirmed available to this site.

### Before upload

- OWASP: the uploader "should be a registered user, or an identifiable user" so limits can apply ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)).
  The map already requires login to post, and a blocked **Login** cannot upload again.
- Limits that need no moderator: images per **Problem**, uploads per **Member** per day ([#156](https://github.com/redplanettribe/problem_repo/issues/156)), and the format allowlist, which excludes video, animation and documents.
- The cleaning in section 3 protects other people's devices and the uploader's location; it says nothing about what the picture shows.
- Matching against known child sexual abuse material:
  - Microsoft's PhotoDNA Cloud Service is "free for qualified customers", by application ([Microsoft PhotoDNA](https://www.microsoft.com/en-us/photodna)).
    **Unconfirmed:** whether the **Operator** qualifies, how long approval takes, and the API's terms; it sends every image to Microsoft, which the **Privacy notice** ([#165](https://github.com/redplanettribe/problem_repo/issues/165)) would have to say.
  - Cloudflare's CSAM Scanning Tool compares "content served for your website through the Cloudflare cache" with known lists, emails the zone's owner daily and blocks matches; it is enabled per zone in the Cloudflare dashboard ([Cloudflare](https://developers.cloudflare.com/cache/reference/csam-scanning/)).
    **Unconfirmed:** whether it can be used at all here, since the Cloudflare zone in front of a Sevalla application is Sevalla's, not ours.
- No Rust crate that classifies nudity or violence was examined; a classifier would add a model and its false positives to a site with nobody to review them.

### After upload

- OWASP's minimum is to let people report illegal content ([OWASP File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html)); the map's report form and command-line hiding ([#159](https://github.com/redplanettribe/problem_repo/issues/159)) are that.
- Hiding a post must make its images unreachable too, at their own addresses and in caches (section 4), or the image outlives the post.
- Hiding and deleting are different acts: Cloudflare tells a site that finds such material to report it and to preserve the content and records, possibly for about a year ([Cloudflare](https://developers.cloudflare.com/cache/reference/csam-scanning/)).
  **Unconfirmed:** what Ecuadorian law requires the **Operator** to preserve, report or delete, and to whom; that is [#150](https://github.com/redplanettribe/problem_repo/issues/150).
- A hash of each removed image can refuse the same bytes again, but any re-save of the picture defeats it; it is cheap and weak.
- An image can show a person, a face, a number plate or a document, which is personal data whatever the EXIF says; the consent text is [#165](https://github.com/redplanettribe/problem_repo/issues/165)'s.

## 6. Summary

- **Accept:** a no-JavaScript multipart form POST works with axum's `Multipart` (feature `multipart`), the existing CSRF check and `DefaultBodyLimit::max` on the one route; no ADR is reopened.
- **The binding limit is Next.js:** `proxy.ts` buffers 10 MB per request in Node and cuts larger bodies silently, so the API's limit should sit under it (about 8 MB) until a spike says otherwise.
- **Clean:** check the magic bytes against JPEG, PNG and WebP, check the dimensions before decoding, decode with `image` 0.25.10 under strict `Limits` on a blocking thread behind a small semaphore, apply the orientation, resize, and re-encode to JPEG; store only the result.
  That strips EXIF by construction.
- **Dependencies:** `image` with only `jpeg`, `png`, `webp` and `multer` bring licences that are all on the allowlist and no open RustSec advisory found; `cargo deny` itself was not run.
- **Serve:** our own constant `Content-Type`, `nosniff`, a `sandbox` CSP and a random key make the file inert; a route in Rust or the bucket's own address both satisfy ADR 0001, and the choice turns on headers, load and how fast a hidden image must disappear.
- **Abuse:** login, limits, reports and command-line hiding are what the site can count on; hash matching depends on a third party's approval that is not confirmed.
