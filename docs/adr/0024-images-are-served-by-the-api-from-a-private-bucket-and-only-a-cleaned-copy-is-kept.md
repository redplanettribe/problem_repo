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
- Amended 2026-12-14, by [spec #281](https://github.com/redplanettribe/problem_repo/issues/281), for **Images** on a **Problem** and the **Avatar**:
  - An **Image** is kept as two JPEGs, at most 1600 px and at most 400 px on its longest side, under `images/<key>/1600.jpg` and `images/<key>/400.jpg`; an **Avatar** as one 256 px square cut from the centre, under `avatars/<key>.jpg`.
    A picture smaller than a version is never enlarged, a transparent one is flattened onto white, and every version is written at JPEG quality 82.
    A key is 128 random bits from the operating system in lowercase hex; a key's bytes never change, and a new **Avatar** is a new key.
  - The routes are `GET /api/v1/images/{key}/1600.jpg` and `/400.jpg` and `GET /api/v1/avatars/{key}.jpg`; the `ETag` is the key and the version's side, and a matching `If-None-Match` answers `304` after the row is read and before the store is asked.
  - A store that fails, or lacks the object a row names, answers the site's failure as a `503`, logged with the key: the row is the truth, so the object is what is wrong, and `backend image reconcile` is the repair.
  - The caps of [ADR 0019](0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md) count an upload log, `picture_uploads`: one row per accepted upload, holding its kind (`image` or `avatar`), the **Member** and the time, and nothing of what was uploaded.
    A **Member** adds 10 **Images** a day, 3 on their first day, and changes their **Avatar** 3 times a day; the whole site takes 100 uploads an hour and 300 a day, **Images** and **Avatars** together.
    A deleted **Image** still counts and a refused file never does; a **Member** who leaves keeps counting toward the site-wide caps as nobody, and the hourly cleanup deletes the rows older than a day.
  - The upload's route reads the whole body before it refuses anything, under a limit of its own of 12 MiB, above the 10 MiB Next.js forwards; a file part that never ends, as Next.js leaves a body it cut, is answered as too heavy.
  - One picture is decoded at a time, with the decoder's allocation held to 200 MiB, and at most 8 uploads wait for it; the next is refused at once as busy, which the form shows as "Hay muchas fotos subiendo en este momento. Intenta de nuevo en un minuto.", and counts toward no cap, so the memory held by waiting bodies has a ceiling.
  - The hourly cleanup deletes every object more than an hour old that no **Image** and no **Avatar** points at; the hour spares an upload between its objects and its row.
  - After a restore the order is: apply the leaves again, apply the removals again, then `backend image reconcile`, which deletes the row of every **Image** missing either object and clears every **Avatar** key whose object is missing.
    It drops nothing when the store fails, or holds no object at all while rows point at pictures, which a misnamed or unmounted store also answers.
- Amended 2026-12-17, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333), for **Images** on a **Solution**:
  - One table holds the **Images** of both kinds: a row of `problem_images` names one **Problem** or one **Solution**, never both and never neither, and is deleted with its post.
    The table keeps its name, since renaming it would be a contract step ([ADR 0007](0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)) for no gain.
  - A second table would not survive a rollback: the hourly cleanup deletes every object that no row *it knows of* points at, so the release before this one, reading only the table it knows, would erase every **Image** of a **Solution** within the hour.
    In the one table that release still reads the keys and spares the objects; it shows and serves no **Image** of a **Solution**, which answers `404` until the rollback ends.
  - A **Solution's** **Images** follow the rules of a **Problem's**, through the same code rather than a copy: one use case adds an **Image** to a post of either kind, which it names by its kind and public number, and the rule that a post takes one more while it is not **Hidden** and holds fewer than three is written once.
    The poster alone adds and deletes them, at `POST /api/v1/solutions/{number}/images` and `.../images/{key}/delete`; the cleaning, the versions, the description, the "Editado el" mark and the upload's limit of 12 MiB are a **Problem's**.
  - The caps are **shared**, not counted apart: an upload to either kind logs one `image` row in `picture_uploads`, so a **Member's** 10 a day and the site's 100 an hour and 300 a day count both kinds together.
    [Issue #161](https://github.com/redplanettribe/problem_repo/issues/161) decided it; the caps guard the store and the one decoder, which an **Image** of either kind costs alike, and counted apart they would let a **Member** upload twice as much by spreading it across the two kinds.
  - An **Image's** address names no kind: a key is unique across the table, so `GET /api/v1/images/{key}/...` asks whether its **Problem** is seen by the reader, then whether its **Solution** is, and a **Hidden** **Solution's** **Images** answer `404` to everyone but its poster.
  - Removing a **Solution** deletes its **Images'** rows in its transaction and their objects after it, as for a **Problem**; a **Member** who leaves the site leaves them on the **Solution**, posted by nobody.
  - `backend image remove` erases an **Image** of either kind by its key and says which kind it was on; `backend image reconcile` drops the rows of both kinds and counts them apart, so the steps after a restore are unchanged.
