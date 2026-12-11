# Images are served by the API from a private bucket, and only a cleaned copy is kept

A **Member** can attach **Images** to a **Problem** or **Solution** they posted and set an **Avatar**, and the site has no moderators, so a picture must stop being seen the moment its post is **Hidden** and must really be gone once it is erased.
The pictures live in a private object storage bucket on Sevalla, and the Rust API is the only way in and the only way out: an upload is a multipart form POST that the API decodes and re-encodes to JPEG, and a `GET` route in the API serves the result.
The file a Member sent is never stored, not even for a moment in the bucket, so its EXIF data (the location among it) is dropped by construction.
The design is resolved in [issue #161](https://github.com/redplanettribe/problem_repo/issues/161).

## Considered Options

- **A public bucket** (`<bucket>.sevalla.storage`): no load on the container, but public access is all or nothing, and the CDN copy of an object outlives its deletion until a whole-bucket purge with a Sevalla API key. A report about personal data starts a 3 working day clock, and an erasure must be real.
- **Presigned `GET` URLs**: keeps the bucket private and the bytes off the container, but a URL works for up to 7 days whatever happens to the post, and it cannot tell a **Hidden** post's poster from anyone else.
- **Keeping the original upload**: allows re-processing at a better quality later, but keeps the EXIF location and whatever else the file carries, and doubles what an erasure has to find.
- **Long `immutable` caching**: the cheapest way to serve, but a browser would go on showing a Hidden or erased picture without asking.
- **An S3 server in Compose for local work and tests**: closer to production, but one more container in every contributor's stack to exercise a signer already checked against the real store.
- **Backing the bucket up**: survives losing it, but Sevalla offers no backup of a bucket, and a copy elsewhere is one more place an erased picture could come back from.

## Consequences

- The route answers `Cache-Control: private, no-cache` with an `ETag`, so a browser asks again on every view and gets a `304` that never touches the bucket.
  Hiding and erasing take effect on the next request, and every view of a picture costs the container a request.
- A picture's address is an unguessable random key that never changes.
  A Hidden post's Images answer `404` to everyone but its poster, as the post does.
- The row in Postgres is the truth: the route finds an object only through its row.
  An upload writes the objects and then the row; an erasure deletes the row in its transaction and then the objects.
- The bucket's keys cannot set a lifecycle rule, so the hourly cleanup lists the bucket and deletes every object more than an hour old that no row points at.
  An erased picture is unreachable at once and gone from the store within the hour, even if the process dies halfway.
- The bucket has no backup.
  A picture erased from it cannot return from one, and losing the bucket loses every picture; Terraform's `prevent_destroy` is the guard.
- A restored database dump brings back rows whose objects were erased and lacks the rows of pictures uploaded since.
  `backend image reconcile` deletes the rows with no object, and the cleanup then deletes the objects with no row.
- The object store sits behind an adapter chosen by an environment variable, as the Login code sender does: the bucket in production, the filesystem under `just dev`, memory in tests.
  The bucket adapter is covered by an ignored test against a real bucket.
- Next.js cuts a request body above 10 MiB without an error, so an upload carries one file of at most 8 MB, and adding a picture is its own form, never a field of the posting form.
  The route reads the whole body before it refuses, or the browser gets a bare `500` instead of the reason.
- Decoding runs one picture at a time: a 48 megapixel photograph is about 144 MB decoded, on a 1 GB instance shared with Node.
- Nothing screens pictures automatically at opening.
  The site relies on login, a **Blocked** **Login**, caps on uploads, the **Report** form and a maintainer's command line.
