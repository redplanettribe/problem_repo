# Architecture

Where code goes in this repository, which way its dependencies point, and how it is written.
Read it before you write code; [ADR 0010](docs/adr/0010-clean-code-and-a-pragmatic-dependency-rule.md) records why it is this way, and [`GLOSSARY.md`](GLOSSARY.md) defines the domain words used here.

The project follows **Clean Code** in full and **Clean Architecture's Dependency Rule** pragmatically: source dependencies point inward, and the domain knows nothing of HTTP, SQL or JSON, but there is no ceremony where it protects nothing.
The `infra/` Terraform is outside this document.

## The layers

The backend is sliced by feature, and each feature has up to four layers:

| Layer | Holds | Depends on | Crate |
|---|---|---|---|
| `domain` | Entities, value objects and their invariants | nothing | `domain` |
| `application` | Use cases and the port traits they need | `domain` | `domain` |
| `infrastructure` | Implementations of ports (sqlx for storage, the sender of a **Login code**, the object store for pictures and their cleaner, the client of a **Repository's** host), read queries and their read models | the inner layers | `api` |
| `http` | axum handlers, request and response DTOs, OpenAPI annotations | the inner layers, and the feature's `infrastructure` to call it | `api` |

```mermaid
flowchart TD
    server["server: the binaries"] --> app["api: app.rs, the composition root"]
    app --> http["api: &lt;feature&gt;/http"]
    http -- "calls, maps with From" --> infrastructure["api: &lt;feature&gt;/infrastructure"]
    http -. "write path" .-> application["domain: application (use cases, ports)"]
    infrastructure -. "write path" .-> application
    application -.-> domain["domain: entities"]
    frontend["frontend: lib/api/&lt;feature&gt;.ts"] -- "HTTP, typed by openapi.json" --> http
```

An arrow means "imports" (or, for the frontend, "calls over HTTP").
No arrow ever points from `infrastructure` to `http`, from the `domain` crate to the `api` crate, or from one feature's layers to another feature's.
A feature may import what another feature re-exports from its `mod.rs`, its surface, and nothing behind it: a handler of any feature asks for `members::CurrentMember`, and never reaches into `members::http` or `members::infrastructure`.
What every kind of post shares lives in the Problems feature of the `domain` crate and is re-exported from its `mod.rs`: `PostKind`, `PostId`, `PostNumber`, the posting caps (`PostingCaps` and what judges with it), `REPEAT_WINDOW`, `Hiding`, `Remover`, `RemovalRecord` with `ListedRemoval`, `RecordedHide` and `POSTER_KEPT_FOR`, and how a post is filed ([ADR 0027](docs/adr/0027-solutions-carry-their-own-categories-tags-and-votes.md)): `CategoryChoice`, `Tag` and `Tags`, `TagRulings` and `NewTagCap`, with their limits and refusals; and, from its `application`, `VoteRequest`, `VoteError` and `Voting`, what a **Vote** on either kind, or on a **Comment**, is asked and answered, `PostRepository`, the port a post of either kind is hidden and shown again through and the records of **Removed** ones forget their posters through, with `PostState` and the use cases `hide_post`, `unhide_post` and `forget_old_posters`, `CountedPosts`, `PostingState`, `TagRepository`, the port of the one pool of **Tags**, with `TaggedPosts`, how many posts of each kind a maintainer's command on a **Tag** acted on, and, inside the crate alone, `judged_tags`, which judges the ones typed, and `may_vote` and `voted`, which every use case of a **Vote** runs before and after its port.
The Solutions feature takes what it uses of those from the two surfaces and nothing behind them, as Images already takes the caps, and Members the caps and the hide; they have no module of their own, since a move would change every import and protect nothing.
The dotted arrows are the write path, described [below](#the-write-path): the Members feature is the first to use it, Reports the second, and Problems the third, for the commands a maintainer runs to hide and show a post of either kind and to remove a **Problem**, for a **Member** posting, editing and removing one, and for **Votes**: a **Member** casting and withdrawing one, and a maintainer removing a **Blocked** **Member's** **Votes**.
Images is the fourth: a **Member** adding an **Image** to a **Problem** or a **Solution** they posted, through one use case for both kinds, and deleting one, a maintainer erasing one, the hourly cleanup of the store and reconciling it after a restore; setting and removing an **Avatar** are the Members feature's.
An **Image** names its post by the kind beside the post's identity, since a number or an id names a post only within its kind ([ADR 0018](docs/adr/0018-a-posts-address-is-a-number-with-a-decorative-slug.md)): a write and `ImageRepository` take a `PostNumber`, the kind and the public number an address shows, and `erase` answers one; a read of a post's **Images** takes a `PostId`, the kind and the id the post's own read already holds.
In the database it is one row of `problem_images` for both kinds, whose `problem_id` or `solution_id` names the post, exactly one of the two, as the check `problem_images_on_one_post` holds ([ADR 0024](docs/adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)); every statement that names the post matches on `PostKind` for the column, since sqlx checks only literals.
An **Image's** own address carries only its key, unique across both kinds, so serving it asks the Problems feature's `image_seen_by`, then the Solutions feature's.
Solutions is the fifth: a **Member** checking a **Repository** with its host, the first step of proposing a **Solution**, and posting the **Solution**, the second, or saying that the one the **Repository** already is addresses the **Problem** too; undoing that; a **Member** casting and withdrawing a **Vote** on one; its poster editing one and removing it; the commands a maintainer runs to remove one and to delete any statement; and the hourly cleanup of those checks, of the log of statements and of who posted the **Removed** ones.
Comments is the sixth: a **Member** writing a **Comment** under a **Post** of either kind, or a **Reply**, through one use case, editing their own through another, and removing it through a third; a **Member** casting and withdrawing a **Vote** on one; the commands a maintainer runs to hide one, show it again and remove one, with its **Replies** or without; anyone already reads a page of a **Post's** thread, and one **Comment** by its number, and a **Member** all of their own on a private list.

Two paths cross these layers:

- **A write** always goes through a use case: handler, use case, port, sqlx adapter.
  The one exception is the dev seed, which is sample data and not a write anyone makes: `backend/seeds/dev.sql` writes its rows with `psql`, and the sample pictures' rows are written straight to the tables by `images/infrastructure/sample_rows.rs`, which only `seed-pictures` calls.
- **A read** may skip the domain: handler, read query in `infrastructure`, read model, response DTO.
  Listing protects no invariant, so no use case or entity sits in that path.

Each adapter owns its representation.
`infrastructure` fills a read model for a read, and rebuilds an entity with `from_storage` when a use case needs a stored one, so there is no row struct; `http` owns the DTOs and maps into them with `From`.

Not every port is a table.
The `images` feature has two that reach outside the database ([ADR 0024](docs/adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)), in `domain`'s `images/application/ports.rs`, which the Members feature's **Avatar** use cases take too:

- **`ObjectStore`**, where the bytes of every picture are kept under a key.
  It has three adapters in `api`'s `images/infrastructure/`, behind one enum, `StoreAdapter`, which `IMAGE_STORE` selects as `LOGIN_CODE_SENDER` selects the sender: `BucketStore`, production's private R2 bucket over S3 (`bucket`); `DirectoryStore`, files on a Compose volume for `just dev` and `just prod-local` (`directory`); and `MemoryStore`, which no configuration selects, for the tests.
- **`Cleaner`**, which turns the file a **Member** sent into what is kept of it, or a refusal that names why.
  Its adapter is `JpegCleaner`, the only code that decodes a picture, with the `image` crate, one file at a time behind `DecodeQueue`; the `domain` crate's tests use `FakeCleaner`.

The `solutions` feature has one too ([ADR 0025](docs/adr/0025-posting-a-solution-asks-the-repositorys-host-and-is-refused-when-it-cannot-answer.md)), in its own `application/ports.rs`:

- **`RepositoryHosts`**, which asks a **Repository's** host about it and answers that it is public, with what the host says of it, that no public one is there, that the host could not answer, or that it was not asked, as while its limit is spent.
  Its adapters are behind one enum, `HostsAdapter`, in `api`'s `solutions/infrastructure/`, which `REPOSITORY_HOSTS` selects: `Live`, the default and production's, which asks the hosts' own APIs over the HTTP client the SES sender uses; and `Sample`, invented **Repositories** that answer with no network, for `just dev`, `just prod-local` and the tests.
  A request goes to the constant address of the host's API, never to an address a **Member** typed: of that it carries only the path, which `RepositoryAddress` has held to its pattern.
  The one redirect it follows must stay at that same address.
  The `domain` crate's tests use `FakeHosts`.

## Folder map

### `backend/crates/domain`: the inner layers

Its only dependencies are `uuid`, `time` and `thiserror`, and `pollster` for its tests: the use cases are `async` and `tokio` is banned here, so a test blocks on one with `pollster::block_on`.
The `image` crate is banned here too: the **Images** feature hands a file to its cleaner port and never decodes one itself.

```text
crates/domain/src/
  lib.rs
  text/                    rules about text that belong to no feature in particular
    mod.rs                 re-exports slug, excerpt, searched_words and fold_all, which the api
                           crate's tests hold the database's search_fold to; one_line and
                           paragraphs stay inside the crate
    folding.rs             the folding of ADR 0013 a Username, a slug and a search share
    slug.rs                the slug of a post's address (ADR 0018) and its unit tests
    excerpt.rs             the excerpt of a description and its unit tests
    one_line.rs            a text read as one line, as a title, a Solution's name, a Place and
                           an excerpt are; and its unit tests
    paragraphs.rs          a text read as paragraphs, as the description of a Problem or a
                           Solution and the text of a Comment are; and its unit tests
    searched_words.rs      the cleaning of the words a person searches: control characters and
                           line breaks made spaces, read as one line, cut silently to
                           SEARCHED_WORDS_MAX (100) characters; and its unit tests
  comments/                the Comments feature
    mod.rs                 re-exports what the files below hold; from the surfaces of the
                           others the feature takes PostNumber, which names a Post of either
                           kind, the posting caps with CountedPosts, REPEAT_WINDOW, Hiding,
                           Remover, RecordedHide, ListedRemoval and POSTER_KEPT_FOR, from
                           Problems, ReportReason from Reports, and Member, may_write,
                           OperatorEmailSender and the ports' RepositoryError from Members
    comment_text.rs        CommentText, the text of a Comment, cleaned as a description is and
                           held to 1 to 2,000 characters (CommentTextError); and its unit tests
    hiding.rs              what hiding a Comment reaches (Reach: alone or with its Replies):
                           CommentWithStates, whose replies_to_hide() leaves a Reply Hidden before
                           with its own reason and whose replies_to_show() brings back only those
                           Hidden together with the Comment (NotHideable, NotShowable); and their
                           unit tests
    limits.rs              COMMENT_FORM_CAPS, the caps on writing Comments that close the form
                           (PostingCaps::daily: 50 a day, 10 on the first day, the whole site
                           200 an hour and 600 a day), and COMMENT_CAPS, the same with 2 a
                           minute, which judge one when it is sent; and their unit tests
    removal.rs             what a removed Comment leaves behind (ADR 0022), for whatever removes
                           Comments in a transaction of its own: CommentWithReplies, whose
                           reached_from() says which a removal takes and whose
                           after_removing() says which rows go, which stays as a placeholder and
                           whose Votes go (LeftBehind); and CommentRemovalRecord, made from a CommentToRecord,
                           with who posted it only while a cap may count it; and their unit tests
    reply.rs               where a Reply hangs and when one may be written (ADR 0029): AnsweredComment,
                           the Comment a Reply is sent to with the one above it when it is a
                           Reply itself, whose hangs_under() keeps one level of Replies and whose
                           judge() refuses one to a placeholder, to a Hidden Comment or under
                           one, and past REPLIES_PER_COMMENT_MAX (100), Hidden ones counted
                           (NotAnswerable), and whose judge_open() is that without the count,
                           which a write asks before it looks for a repeat; CommentState, Shown,
                           Hidden or Placeholder
    text_piece.rs          text_pieces, the stored text of a Comment split into its TextPieces,
                           Plain or Link: only an http:// or https:// address is a Link, without
                           the punctuation after it or a closing bracket it did not open; and
                           its unit tests
    thread_order.rs        ThreadOrder, the order a thread reads in: most voted first, the
                           default, or newest first, with the name an address and a form carry
                           it by (`orden`), any other name being the default; and its unit tests
    application/
      write_comment.rs     write_comment: a Member writes a Comment under a Post of either kind,
                           or a Reply, the one use case for all of them, refused unless their
                           consent is current, may_write lets them, the text keeps its rules,
                           and the port answers that the Post, then the Comment answered, are
                           there and open, that it is no repeat, that the Comment takes one more
                           Reply and that no cap is reached; how old the Post is does not count; a
                           repeat within REPEAT_WINDOW leads to the first, and the one that fills a
                           site-wide cap tells the Operator (CommentWritten); and its unit tests
      edit_comment.rs      edit_comment: a Member writes a text over that of a Comment they posted,
                           a Reply or not, refused as writing one is but for the repeat and the
                           caps, and while it or its Post is Hidden; the same text writes nothing
                           (CommentEdited); and its unit tests
      commenting_state.rs  commenting_state: whether a Member may write now, which the read
                           of a thread answers for its forms (CommentingState): on an older
                           consent, Blocked, or the cap of COMMENT_FORM_CAPS reached with its
                           wait; and its unit tests
      remove_comment.rs    remove_comment: a Member removes their own Comment, Blocked or not, on
                           an older consent, Hidden and under a Hidden Post, or a maintainer any,
                           its Replies staying; and remove_comment_with_replies, a maintainer's
                           alone; and their unit tests
      reapply_removals.rs  reapply_removals: after a backup restore, what the Problems' use case
                           of that name does, for the Comments; and its unit tests
      forget_old_posters.rs  forget_old_posters: the hourly cleanup's step that clears who posted
                           it on every record of a Comment written more than 24 hours ago; and
                           its unit tests
      hide_comment.rs      hide_comment: a maintainer hides a Comment, recording a Hiding on it, and
                           on its Replies when asked; and its unit tests
      unhide_comment.rs    unhide_comment: a maintainer shows a Hidden one again, with the Replies
                           Hidden together with it when asked; and its unit tests
      cast_vote.rs         cast_vote: a Member casts a Vote on a Comment, a Reply or not, by the
                           checks of the Problems feature's vote_request.rs; and its unit tests
      withdraw_vote.rs     withdraw_vote: a Member withdraws it, or holds none already; and its
                           unit tests
      delete_votes_on_placeholders.rs
                           delete_votes_on_placeholders: the hourly cleanup's step that deletes
                           the Votes a release from before them left on a placeholder after a
                           rollback; and its unit tests
      ports.rs             CommentRepository, whose write stores a Comment where its SentTo says,
                           a Post by its PostNumber or a Comment by its number, in one step
                           under its locks, and answers the WrittenComment, with the ReplyPlace
                           of a Reply: the number it hangs under and the number it was sent to,
                           and the site-wide cap it filled (WriteStored); or NotWritten, which
                           names the check that failed, the EarlierComment of a repeat and the
                           CapReached included; edit, which writes over the text of one and
                           marks it edited (CommentEditing); remove, which erases one as far as its
                           Reach says (CommentRemoving, RemovedComment); hide and unhide, which
                           answer how many Replies went with it (CommentShownAgain);
                           remove_again and keep_numbers_taken_through, which apply a removal
                           again after a restore and keep its number taken;
                           forget_posters_before, which the cleanup calls; and
                           counted_comments, what the caps count; and CommentVoteRepository,
                           where Votes on Comments are kept: cast and withdraw act only on one
                           anyone can read and answer Voting, which names nothing, and
                           delete_on_placeholders, which the cleanup calls
      fakes.rs             the in-memory fake of both ports, compiled for tests only
  images/                  the Images feature: the pictures of Images and Avatars (ADR 0024)
    mod.rs                 re-exports what limits.rs and image.rs hold
    limits.rs              the limits on a file and on what is kept of it, as constants:
                           FILE_BYTES_MAX (8 MB), PIXELS_MAX (50 megapixels), IMAGE_LARGE_SIDE
                           (1600), IMAGE_SMALL_SIDE (400), AVATAR_SIDE (256),
                           IMAGES_PER_POST_MAX (3, for a Problem and for a Solution alike) and
                           DESCRIPTION_CHARS_MAX (200);
                           IMAGE_UPLOAD_CAPS, the caps on adding Images, in the shape of
                           problems/posting_cap.rs (PostingCaps::daily: 10 a day, 3 on the
                           first day, the whole site 100 an hour and 300 a day);
                           AVATAR_CHANGE_CAPS, 3 changes of Avatar a day, with the same
                           site-wide caps; UNHELD_OBJECT_KEPT_FOR (an hour), the age an
                           object no row points at must pass before the cleanup deletes it, and
                           UPLOADS_KEPT_FOR (a day, the longest window a cap counts), how long
                           the upload log keeps a row; and
                           fit_within, the size a picture is kept at, scaled down and never
                           enlarged; and its unit tests
    image.rs               ImageKey, 128 bits written as 32 lowercase hex digits, and the names
                           of an Image's two objects, images/<key>/1600.jpg and 400.jpg;
                           image_description, what a Member typed read as one line, None when
                           blank, refused past 200 characters (ImageError); ImageKey::parse,
                           the key an address names, if it is one; judge_adding, the one
                           place the rule is written that a post of either kind takes one more
                           Image while it is not Hidden and holds fewer than three (NotAdded:
                           NoPost, Hidden, Full, or CapReached, which the repository answers);
                           NewImage, the row an Image is added as; and their unit tests
    application/
      add_image.rs         add_image: the poster adds an Image to their Problem or their
                           Solution, the one use case for both kinds, which the request names
                           by its PostNumber, refused unless
                           their consent is current, may_write lets them, it is theirs, not
                           Hidden and holds fewer than three, the description keeps its rule and
                           the cleaner keeps the file; then the objects are put and the row
                           added, judged again with IMAGE_UPLOAD_CAPS, which count the uploads
                           to both kinds together, and an add the repository
                           refuses deletes the objects again; the upload that fills a site-wide
                           cap emails the Operator; and its unit tests
      delete_image.rs      delete_image: the poster deletes an Image of their Problem or their
                           Solution, Blocked
                           or not, Hidden or not, asking neither consent nor may_write; the row
                           and the edit mark go first, then the objects; and delete_objects,
                           which deletes an Image's two objects and never fails, the adapter
                           having logged a failure for the hourly cleanup to finish; and its
                           unit tests
      erase_image.rs       erase_image: a maintainer erases an Image by its key alone, whoever
                           posted its Problem or its Solution, Hidden or posted by nobody; the
                           row goes first, leaving the edit mark as it was, then the objects
                           through delete_objects; it answers the PostNumber the Image was on;
                           and its unit tests
      clean_up_pictures.rs clean_up_pictures: the hourly cleanup's step that lists the store
                           and deletes every object older than UNHELD_OBJECT_KEPT_FOR no Image
                           and no Avatar points at, answering how many, then prunes the upload
                           log of the rows older than UPLOADS_KEPT_FOR, even when the store
                           failed; and its unit tests
      reconcile_pictures.rs
                           reconcile_pictures: after a restore, reads the rows, then lists the
                           store, and drops the row of every Image missing either object and
                           the key of every Avatar missing its object, answering
                           DroppedPictures, which counts each kind of post's Images apart; a
                           store that fails drops nothing, and so does one
                           that holds nothing at all while rows point at pictures, an answer a
                           misnamed or unmounted store also gives; and its unit tests
      ports.rs             ObjectStore, where the bytes of every picture are kept under a key:
                           put, get, delete, and the list of StoredObjects with when each was
                           written, which the hourly cleanup measures an object's age by; a
                           missing object is got as None and deleting one is no error, and
                           StoreError means the store failed; Cleaner, which turns a file into
                           what is kept of it, a CleanedImage of two CleanedJpegs or an
                           Avatar's one, or a CleaningRefusal that names its reason: TooHeavy,
                           Unreadable or Busy; ImageRepository, which names a post by its
                           PostNumber, judges whether a Member may add an Image to it and
                           adds its row, a line of the upload log and the edit mark in one step,
                           and deletes an Image's row with the edit mark, keeping the log's line;
                           erases one of either kind by its key for a maintainer, with no edit
                           mark; and, for the cleanup, the HeldPictures every row points at
                           and the pruning of the upload log; and, for reconciling, drop_pictures,
                           which deletes the given Images' rows and clears the given Avatar
                           keys in one step
      fakes.rs             FakeCleaner, which decodes nothing and answers fixed versions or the
                           refusal it was told to, and the in-memory fakes of ImageRepository,
                           which keeps the posts of both kinds and the one log of uploads,
                           and ObjectStore, compiled for tests only
  problems/                the Problems feature
    mod.rs                 re-exports Problem, ProblemText, ProblemError, and what every kind of
                           post shares, PostKind, PostId, Hiding, REPEAT_WINDOW and what
                           posting_cap.rs, removal.rs, tag.rs, tag_rulings.rs,
                           category_choice.rs and new_tag_cap.rs hold, which other features
                           take from here
    problem.rs             the Problem entity, ProblemText, the cleaned title, description and
                           Place that posting and editing both build under the same rules
                           (ProblemError), and their unit tests
    post_kind.rs           PostKind, a Problem or a Solution, the name it is stored by and the
                           term a maintainer reads, and
                           PostId, which names one post by its kind and id, as a Report does,
                           and PostNumber, which names one by its kind and public number, as
                           the address of an Image's form does; PostRepository and the hide
                           and unhide commands take one too, for the post to hide or to show
                           again; and their unit tests
    removal.rs             RemovalRecord, the record with no content a Removed post of either
                           kind leaves (ADR 0022): its PostKind and number, when it was posted
                           and removed, its poster only while it was posted within
                           POSTER_KEPT_FOR (24 hours), a maintainer's reason and the hide
                           as RecordedHide, never its note;
                           Remover, the poster or a maintainer with a reason; ListedRemoval, a
                           line of the list of removals the Operator saves before a restore,
                           of a post or of a Comment;
                           and their unit tests
    tag.rs                 Tag, a word or short phrase cleaned, held to its shape and equal
                           to another that folds alike (ADR 0013, ADR 0026); Tags, those of a
                           post of either kind: the field split on commas, repeats merged,
                           MAX_TAGS at most (TagError); and their unit tests
    tag_rulings.rs         TagRulings, what maintainers decided about some Tags, refused or
                           merged into another, which judges the Tags a form typed: a refused
                           one refuses it, a merged one is followed to its target before the
                           six are counted; and its unit tests
    category_choice.rs     CategoryChoice, the Categories a post of either kind is filed under:
                           one to MAX_CATEGORIES slugs of the list or "Otro" (OTHER_CATEGORY)
                           alone (CategoryError), and its unit tests
    hiding.rs              Hiding: what a maintainer records when making a post of either kind
                           Hidden, when, one of the four reasons of a Report and a note
                           for maintainers
    posting_cap.rs         PostingCaps: the caps on posting (ADR 0019), per Member, tighter on
                           their FIRST_DAY, and across the site, as constants Solutions reuse;
                           PostingCaps::per_member, for a kind with no cap across the site;
                           and_per_minute, which adds a cap by the minute to others;
                           CapsInForce, which judges one more post against the StoredPosts and
                           answers the site-wide cap it fills or the CapReached and its Wait,
                           rounded up as the copy says it; and their unit tests
    repeat_window.rs       REPEAT_WINDOW (10 minutes), how long the same thing sent again is
                           taken for the same form sent twice, which Solutions, their
                           statements and Comments take too
    new_tag_cap.rs         NewTagCap: NEW_TAGS_PER_DAY (20) new Tags a Member creates in a
                           rolling day, judged whole for a form's new Tags against when each
                           Tag they created was logged, answering TagCapReached and its hours;
                           TAG_CREATIONS_KEPT_FOR, how long the log keeps a row; and their unit
                           tests
    application/           the use cases a Member posting, editing, removing and voting, the
                           hourly cleanup and a maintainer's commands run, and the ports they
                           need; a Vote on a Problem is cast and withdrawn here, and what one
                           on a Solution shares with it lives here too
      mod.rs               re-exports each use case and the ports
      ports.rs             PostRepository, what is the same for a post of either kind, named by
                           its PostNumber: state, whether it is Shown or Hidden (PostState),
                           hide and unhide, which record a Hiding and clear it, and
                           forget_posters_before, which takes a PostKind and which the cleanup
                           clears the posters of that kind's records with;
                           ProblemRepository, which names a Problem by its number and answers
                           RepositoryError of members/; Posting,
                           what became of a post: Posted (with the site-wide cap it filled),
                           AlreadyPosted (with the EarlierProblem), CapReached, TagCapReached or
                           NoMember; CountedPosts, when each post of a kind the caps count was
                           posted, which Solutions take too; remove, which erases a Problem and stores its
                           record in one step and answers Removing (Removed with the
                           RemovedProblem's counts of Votes and Reports, AlreadyRemoved,
                           NoProblem or NoMember); edit, which writes a Revision (the text,
                           Categories and Tags, judged) over a Problem, or answers that there is
                           none, in one step that locks it, and answers Editing (Edited,
                           Unchanged, Refused, Duplicate, TagCapReached, Hidden, NoProblem or
                           NoMember); remove_again and
                           keep_numbers_taken_through, which apply a removal again after a
                           restore and keep its number taken; TagRepository, the pool of Tags
                           of every kind of post: rulings, refuse, allow and merge, what
                           maintainers decided about Tags and the commands that decide it, a
                           refusal and a merge rewriting the searched words of the posts they
                           touched, and forget_creations_before and delete_unused, the
                           cleanup's steps for Tags; and VoteRepository, where Votes
                           on Problems are kept: cast and withdraw act only on one anyone can see
                           and answer Voting (Done with the VotedProblem, NotFound or NoMember),
                           and remove_every_vote_of deletes a Member's on every Problem,
                           every Solution and every Comment, and answers how many on each
                           (RemovedVotes)
      post_problem.rs      post_problem: a Member posts a Problem, refused unless their consent
                           is current, may_write lets them, the entity's rules hold, and the
                           Categories ticked and the Tags typed keep theirs, and
                           answered with the latest one when they posted the same Problem
                           before, as a Repeat within 10 minutes (REPEAT_WINDOW) or a Duplicate
                           after, then refused when a cap is reached, then when its new Tags
                           pass the NewTagCap; the one that fills a site-wide cap emails the
                           Operator; and its unit tests
      posting_state.rs     posting_state: whether a Member may post now, which the form asks
                           before they write: Open, Blocked, or the CapReached a post would
                           meet, from the checks of post_problem that need no text, in its
                           order; and its unit tests
      edit_problem.rs      edit_problem: a Member edits a Problem they posted, refused unless
                           their consent is current and may_write lets them, then the port
                           answers whether it is theirs, not Hidden, kept by the entity's
                           rules, changed, no duplicate and within the NewTagCap; and its unit
                           tests
      remove_problem.rs    remove_problem: its poster, or a maintainer with a reason, removes a
                           Problem, Hidden or not; for the poster it asks neither consent nor
                           may_write, and it answers how many Votes and Reports went with it
                           and the keys of its Images, whose objects it deletes from the store
                           once the removal is stored; and its unit tests
      forget_old_posters.rs  forget_old_posters: the hourly cleanup's step, one per kind, that
                           clears the poster on every record of a post of the kind it is given
                           posted more than 24 hours ago; and its unit tests
      clean_up_tags.rs     clean_up_tags: the hourly cleanup's steps for Tags, which prune the
                           log of Tags created of rows older than a day and delete every Tag no
                           post carries; and its unit tests
      judged_tags.rs       judged_tags: the Tags field of a post or an edit of either kind, judged
                           for shape and then against the TagRulings the TagRepository answers,
                           which the Solutions' use cases call too
      refuse_tag.rs        refuse_tag: a maintainer takes a Tag off every post and refuses
                           it from then on; and its unit tests
      allow_tag.rs         allow_tag: a maintainer forgets a refusal; and its unit tests
      merge_tag.rs         merge_tag: a maintainer puts one Tag in another's place on every
                           post and remembers it, unless the target is refused
                           (MergeTagError); and its unit tests
      reapply_removals.rs  reapply_removals: after a backup restore, keeps every listed number
                           taken, then removes again each listed Problem the database holds;
                           and its unit tests
      hide_post.rs         hide_post: takes a shown post of either kind out of view, what hangs
                           from it kept (HidePostError); and its unit tests
      unhide_post.rs       unhide_post: shows a Hidden post of either kind again, clearing what
                           the hide recorded (UnhidePostError); and its unit tests
      vote_request.rs      what casting and withdrawing a Vote share, on a post of either kind
                           and on a Comment:
                           VoteRequest, VoteError and the checks run before the port, in order: the Member's consent
                           is current, then may_write lets them
      cast_vote.rs         cast_vote: a Member casts a Vote, or keeps the one they hold; no cap
                           of any kind, and their own Problem too; and its unit tests
      withdraw_vote.rs     withdraw_vote: a Member withdraws their Vote, or holds none already;
                           and its unit tests
      remove_votes.rs      remove_votes: a maintainer removes every Vote of a Blocked Member,
                           on Problems, on Solutions and on Comments, refused
                           (RemoveVotesError::MayWrite) while may_write lets them, and answers
                           how many on each; and its unit tests
      fakes.rs             the handwritten in-memory fakes: of PostRepository, for posts of either
                           kind, and of the three other ports; and the Members and the Problem
                           the tests of a Vote share, compiled for tests only
  members/                 the Members feature
    mod.rs                 re-exports the entities and value objects below
    member.rs              the Member entity, its id value object (MemberId) and their unit tests
    session.rs             the Session entity: its key (SessionTokenHash), the 30 days idle and
                           90 days absolute it lasts, and its unit tests
    avatar.rs              AvatarKey: the key a Member's Avatar is kept under, written as an
                           Image's is, and its one object, avatars/<key>.jpg; and its unit tests
    username.rs            the Username value object, its rules (UsernameError), its folded form,
                           the reserved and offensive lists, and its unit tests
    email_address.rs       the EmailAddress value object: an address as a Login keeps it, trimmed
                           and lowercased
    login_code.rs          the LoginCode value object, 6 digits, how a typed one is read, and
                           what is stored of it (LoginCodeHash)
    login_attempt.rs       the LoginAttempt entity: its key (LoginAttemptTokenHash), the 10 minutes
                           its Login code lasts, its 5 tries, whether the code can still be
                           tried, the hour it is held as a Pending login once verified, and
                           where it returns the person to once logged in
    login_destination.rs   LoginDestination: the fixed list of pages a login may return a person
                           to, each by its code (`publicar`, `mas-votados`,
                           `problema-<number>`, `solucion-para-<number>`,
                           `solucion-<number>`, `otro-problema-<number>`, a Solution's,
                           `publicar-solucion`, and, for the form for a Comment and for one
                           Comment, `problema-<number>-comentar` and
                           `problema-<number>-comentario-<number>`, or the same with
                           `solucion-`; a DestinationNumber is read as a number and
                           nothing else), so login is no open redirect
    send_cap.rs            SendCap: the caps on sending Login codes, per address, per client and
                           site-wide
    departure.rs           the Departure entity: the record that a Member left the site, with what
                           they chose for their Comments (CommentsOnLeaving), the 8 days it keeps
                           their id and the 5 years it is kept
    block.rs               the Block a maintainer records on a Login: one of the four reasons of
                           a Report, and when it lapses, a year on unless a date is given
                           (BlockError); whether it is in force at a moment; and its unit tests
    application/           the use cases and the ports they need
      mod.rs               re-exports each use case and the ports
      ports.rs             SessionRepository, LoginAttemptRepository, MemberRepository (with
                           MemberCreation, and the block list, which it keys as the adapter
                           sees fit; erasing a Member answers the ErasedMember's Avatar key)
                           and RepositoryError; AvatarRepository, which sets an Avatar's key on
                           a Member's row with a line of the upload log, judged by the caps
                           (AvatarReplaced, NotSet), and clears it; LoginCodeSender and
                           SenderError; OperatorEmailSender and OperatorEmail, what the site
                           tells the Operator by email
      <use_case>.rs        one file per use case (authenticate, log_out, start_session,
                           delete_ended_sessions, send_login_code, log_in_with_code,
                           become_member, cancel_pending_login, delete_expired_login_attempts,
                           delete_old_send_records, accept_privacy_notice, leave_the_site,
                           forget_old_departures, reapply_leave, block_member,
                           block_member_hiding_posts, unblock_member, unblock_login,
                           lift_lapsed_blocks), each with its unit tests; leave_the_site
                           deletes the Avatar's object from the Images feature's store once the
                           erasure is stored
      set_avatar.rs        set_avatar: a Member sets their Avatar, refused unless their consent
                           is current, may_write lets them and the Images feature's cleaner
                           keeps the file; the object is put, then the key set and the upload
                           logged, judged with AVATAR_CHANGE_CAPS, then the old key's object
                           deleted; the upload that fills a site-wide cap emails the Operator;
                           and its unit tests
      remove_avatar.rs     remove_avatar: any Member, Blocked or not, clears their Avatar, then
                           its object is deleted; and its unit tests
      avatar_object.rs     delete_avatar_object: an Avatar's object deleted once nothing points
                           at it, which setting, removing and leaving share; a store that fails
                           fails nothing
      may_write.rs         may_write: the one place that answers whether a Member may write,
                           which every write asks: not while a block on one of their Logins is
                           in force; and its unit tests
      fakes.rs             the handwritten in-memory fakes of the ports, OperatorEmailSender's
                           included, compiled for tests only; crate-visible, since other
                           features' use cases ask may_write and tell the Operator
  reports/                 the Reports feature
    mod.rs                 re-exports Report, its reason (ReportReason), what was typed
                           (TypedReport), its rules (ReportError), what it is about
                           (ReportSubject, Reported) and ReportCap
    report.rs              the Report entity: one of four reasons, a text of at most 1,000
                           characters, a reply address that is an EmailAddress or none, the client
                           and when it was received, the 24 hours it keeps its client and the
                           calendar year it is kept; and its unit tests
    subject.rs             what a Report is about, a Post or a Comment, without widening
                           PostKind: ReportSubject, by its id, which the Report keeps; and
                           Reported, with its number and its address (ReportedPost,
                           ReportedComment, which has its Post too), for the Operator's email
    report_cap.rs          ReportCap: the caps on Reports, per client and across the site, as
                           constants with their rolling windows; and its unit tests
    application/
      ports.rs             ReportRepository, which answers RepositoryError of members/, and
                           ReportsCounted, which Reports a cap counts
      send_report.rs       send_report: refuses a client over its cap, stores a Report unless its
                           client reported the same post or Comment within 24 hours, and
                           emails a stored one to the Operator until the site is over its cap,
                           warning once; and its unit tests
      forget_old_reports.rs  forget_old_reports: clears the client of a Report after 24 hours
                           and deletes the Report after a year; and its unit tests
      fakes.rs             the handwritten in-memory fake of the port, compiled for tests only
  solutions/               the Solutions feature
    mod.rs                 re-exports what the files below hold
    limits.rs              ADDRESS_STATEMENT_CAPS, the caps on saying that a Solution addresses
                           a Problem, in the shape of problems/posting_cap.rs
                           (PostingCaps::per_member: 1 a minute, 10 a day, 5 on the first day);
                           REPOSITORY_CHECK_CAPS, 20 checks of a Repository a day
                           (PostingCaps::per_member_daily); CHECK_USABLE_FOR (an hour), how long
                           a check serves the second step of proposing, CHECKS_KEPT_FOR (a day),
                           how long it is kept, and STATEMENTS_LOGGED_FOR (a day), how long the
                           log of statements is; and its unit tests
    repository_address.rs  RepositoryAddress, the RepositoryHost (GitHub, GitLab.com or Codeberg,
                           compared whole) and the path read from the address a Member pasted,
                           with one refusal for anything else (InvalidRepositoryAddress,
                           ADR 0025); and its unit tests
    where_to_use.rs        WhereToUse, an https address on a domain name, judged by its shape and
                           never fetched (WhereToUseError); and its unit tests
    solution.rs            SolutionText, the cleaned name, description and Where to use it that
                           posting and editing both build under the same rules (SolutionError);
                           and its unit tests
    address_statement.rs   AddressStatement, that a Solution addresses a Problem, as a Member
                           said it, with its two rules: is_repeated_by, the same Member saying
                           it again within REPEAT_WINDOW, and may_be_withdrawn_by, only who said
                           it and never the Solution's last one (WithdrawalRefusal); and its
                           unit tests
    application/
      ports.rs             RepositoryHosts, which asks a Repository's host about it: HostAnswer
                           is Public, with the PublicRepository (its host, the host's numeric
                           id, its canonical path and its licence), NoPublicRepository, for a
                           missing and a private one alike, CouldNotAnswer, or NotAsked, when
                           no request left the site; and
                           RepositoryCheckRepository, which finds the Problem a Solution is
                           proposed for (ProposalProblem), counts and stores a check in one
                           step before its host is asked (NewRepositoryCheck, CheckBeginning),
                           keeps the host's answer, deletes a check whose host was not asked
                           (delete_check), reads when the ones the cap counts were
                           asked for, finds the latest that found a Repository public
                           (PublicCheck) and deletes the old ones; and
                           SolutionRepository, where Solutions are kept: with_repository, the
                           one a Repository already is (ExistingSolution, with its NamedSolution,
                           what its address needs), Hidden or not, and
                           post, which judges the posting caps and stores a NewSolution and the
                           statement that it addresses the Problem in one step, creating the
                           Tags nobody has used when the NewTagCap lets it, and answers
                           SolutionPosting (Posted, with the site-wide cap it fills,
                           AlreadyASolution, CapReached, TagCapReached, NoProblem or NoMember);
                           post_with_new_problem, which stores a NewSolution and the new Problem
                           it addresses, filed alike, both or neither, and answers PostingWithNewProblem,
                           a PostingCap of each kind filled or what refused both, and
                           problem_already_posted, the Problem a Member posted with that text;
                           edit, which writes a SolutionContent, the text, the Categories and
                           the Tags, over the one stored, or none when what was typed breaks a
                           rule, in one step that locks the Solution, and answers
                           SolutionEditing (Edited, Unchanged, Refused, TagCapReached, Hidden,
                           NoSolution or NoMember), and never touches its Repository;
                           category_slugs, the list a Solution is filed from;
                           remove, which erases a Solution with its Votes, its statements, its
                           Reports and the rows of its Images and
                           stores its record in one step and answers SolutionRemoving (Removed
                           with the RemovedSolution's counts and its Images' keys,
                           AlreadyRemoved, NoSolution or
                           NoMember); remove_again and keep_numbers_taken_through, which apply
                           a removal again after a restore;
                           counted_posts, when each Solution the caps count was posted;
                           say_it_addresses, which judges the cap on statements and stores a
                           NewAddressStatement and its row of the log in one step (Addressing);
                           counted_statements, when each one in the log was made;
                           withdraw_statement, which deletes one when
                           AddressStatement::may_be_withdrawn_by lets the Member
                           (Withdrawal), and delete_statement, which deletes any, for a
                           maintainer; and delete_logged_statements; and
                           SolutionVoteRepository, where Votes on Solutions are kept: cast and
                           withdraw, which answer the Problems feature's Voting with the
                           NamedSolution
      caps.rs              whether one more Solution, one more statement or one more check of a
                           Repository fits a Member's caps, as both checks of a Repository ask
                           of the first two, and proposing_state and solution_posting_state
                           before any address is given, and addressing_state of the second
                           alone; private to application
      ask_its_host.rs      ask_its_host: what both checks of a Repository share, from reading the
                           address and counting the check to keeping the host's answer; private
                           to application
      check_repository.rs  check_repository: the first step of proposing a Solution, refused
                           unless the Member's consent is current, may_write lets them, anyone
                           can see the Problem, the address is on one of the three hosts, the
                           Member's checks are not used up and the host answers that the
                           Repository is public. One that is a Solution already is also refused
                           when it is Hidden, addresses the Problem already or the cap on
                           statements is reached, and one that is none when a posting cap is
                           (CheckRepositoryError, CheckRefusal). A check whose host was not
                           asked is deleted again, so it does not count; and its unit tests
      check_standalone_repository.rs  check_standalone_repository: the same first step with no Problem,
                           counted by the same cap. A Repository that is a Solution anyone sees
                           is answered with which (StandaloneCheck), whatever cap is reached; a Hidden
                           one is refused, and one that is none when a posting cap is reached
                           (StandaloneCheckError, CheckRefusal); and its unit tests
      post_solution.rs     post_solution: the second step of both ways in, a Member posts the
                           Solution, refused unless their consent is current, may_write lets
                           them, they chose a Problem and anyone can see it, their own check of the Repository is less than an hour
                           old, the Repository is no Solution yet, the form keeps its rules, no
                           posting cap is reached and the new Tags fit theirs, counted with
                           those on Problems (PostSolutionError, SolutionRefusal); the
                           same Repository for the same Problem within REPEAT_WINDOW is a
                           Repeat, and the one that fills a site-wide cap emails the Operator;
                           and its unit tests
      post_solution_with_new_problem.rs  post_solution_with_new_problem: the second step when the
                           Member writes the Problem in the same form, both posted or neither. It
                           asks what post_solution.rs asks of a Repository, judged_form and
                           Problem::new, so no rule is written twice; what refuses the Solution
                           is its SolutionRefusal and what refuses the Problem alone a
                           NewProblemRefusal, a duplicate named (PostWithNewProblemError); the same form
                           within REPEAT_WINDOW is a Repeat (PostedWithNewProblem); and its unit tests
      edit_solution.rs     edit_solution: a Member edits the text, the Categories and the Tags of
                           a Solution they posted, refused unless their consent is current,
                           may_write lets them, it is theirs and not Hidden, the form keeps the
                           rules of posting and the new Tags fit their cap
                           (EditSolutionError); one that changes nothing is a success that
                           sets no edit mark (SolutionEdited); and its unit tests
      solution_form.rs     judged_form: what a form of a Solution holds, posting or editing one,
                           as a SolutionContent, or the first rule it breaks
                           (SolutionFormError), of the text, the Categories or the Tags, the
                           last two by the Problems feature's own types
      cast_vote.rs         cast_vote: a Member casts a Vote on a Solution, by the checks of the
                           Problems feature's vote_request.rs; and its unit tests
      withdraw_vote.rs     withdraw_vote: a Member withdraws it, or holds none already; and its
                           unit tests
      remove_solution.rs   remove_solution: its poster, or a maintainer with a reason, erases a
                           Solution (SolutionRemoved, RemoveSolutionError); it asks neither
                           consent nor may_write, and deletes the objects of its Images from
                           the store once the removal is stored; and its unit tests
      reapply_removals.rs  reapply_removals: after a backup restore, what the Problems' use case
                           of that name does, for Solutions; and its unit tests
      say_it_addresses.rs  say_it_addresses: a Member says that a Solution already on the site
                           addresses a Problem, refused unless their consent is current,
                           may_write lets them, anyone can see both, nobody said it yet and the
                           cap on statements is not reached (SayItAddressesError,
                           StatementRefusal); the same Member saying it again within
                           REPEAT_WINDOW is a Repeat (StatementMade); and its unit tests
      withdraw_statement.rs  withdraw_statement: the Member who said it undoes it, unless it is
                           the Solution's last statement (WithdrawStatementError); it asks
                           neither consent nor may_write; and its unit tests
      stop_addressing.rs   stop_addressing: a maintainer deletes the statement that a Solution
                           addresses a Problem, whoever made it and even the last one, and
                           tells a statement nobody made from a Solution that is not there,
                           which it asks the PostRepository (StopAddressingError); and its unit
                           tests
      proposing_state.rs   proposing_state: whether a Member may propose a Solution now, which
                           the block on a Problem's page asks before they give an address: Open,
                           Blocked, ChecksUsedUp, with the wait, or NothingFits, when the caps on
                           posting and on statements are both reached, with the one that opens
                           first (ProposingCap); and its unit tests
      addressing_state.rs  addressing_state: whether a Member may say now that one more Solution
                           addresses a Problem, as a PostingState, which the block on a
                           Solution's page asks before they search for one; and its unit tests
      solution_posting_state.rs  solution_posting_state: whether a Member may post a Solution now
                           with no Problem named yet, as a PostingState, and the wait of the cap
                           on checks apart, since it closes the first step alone; and its unit
                           tests
      forget_old_checks.rs forget_old_checks: the hourly cleanup's step that deletes the checks a
                           day old or more; and its unit tests
      forget_old_statements.rs  forget_old_statements: the same for the log of statements; and its
                           unit tests
      fakes.rs             FakeHosts, which gives the one answer it was told to and remembers
                           what it was asked, and the in-memory fakes of
                           RepositoryCheckRepository and of SolutionRepository, which is
                           SolutionVoteRepository's too, compiled for tests only
```

### `backend/crates/api`: the adapters

```text
crates/api/src/
  lib.rs                   the crate's public surface, re-exported for `server` and the tests
  app.rs                   the single composition root: AppState, the router, the OpenAPI document
  cleanup.rs               clean_up(), which `backend serve` runs every hour with the image
                           store: it runs each feature's own
  operator_arguments.rs    what several features' Operator commands read alike: date_given()
                           and NotADate, a date strictly as YYYY-MM-DD, for `--since` and
                           `--until`; and reason_names(), the four reasons a refusal lists
  randomness.rs            fill_random() and NoRandomness: the operating system's random
                           source, which the Members feature's tokens and Login codes and the
                           Images feature's keys are drawn from
  sigv4.rs                 AWS Signature Version 4 (ADR 0016), which the adapters of several
                           features sign their requests with: SES's, and S3's, with a query
                           string and `x-amz-content-sha256`; and its tests against AWS's
                           published examples
  health.rs                the health probes, a feature with no domain
  comments/                the Comments feature: anyone reads a page of a Post's thread, whose
                           routes are merged into the Problems' and into the Solutions' in
                           app.rs, and one Comment by its number, under a route of its own;
                           and a Member writes one from the forms of a thread, a Reply under the
                           route of the Comment it answers, and edits and removes theirs from
                           pages of their own; and a Member reads all of theirs on a private
                           list, under the route of the Member who is logged in
    mod.rs                 re-exports routes(), solution_routes(), comment_routes(),
                           own_comment_routes(); for a Report
                           about a Comment, comment_seen_by and its addresses; CommentCode and
                           CommentNoticeCode, for the sets of a Problem's page and a Solution's;
                           clean_up; the commands of operator.rs; PgCommentRepository and
                           PgCommentVoteRepository, for the tests that arrange a Comment and a
                           Vote on one; and, to the crate, what other features
                           call within a transaction of their own: hide_comments_of,
                           forget_who_commented, lock_posts_of and lock_member for a block and a
                           leave, erase_comments_of for a leave that removes them,
                           delete_votes_cast_by for a leave and for a maintainer's removal of
                           a Member's Votes,
                           erase_comments_under and lock_members_recorded_with for the
                           removal of a Post, count_of_each_post, for the cards of a
                           list of either kind, and count_posted_by_member, for the read of the
                           Member who is logged in
    cleanup.rs             clean_up(), the feature's part of the hourly cleanup, which runs
                           forget_old_posters and delete_votes_on_placeholders
    operator.rs            what `backend comment hide`, `unhide` and `remove` read (CommentToHide,
                           CommentToUnhide, CommentToRemove) and run (hide_comment_by_number,
                           unhide_comment_by_number, remove_comment_by_number), and the log line
                           each leaves; and comment_removals_since(), list_comment_removals(),
                           CommentRemovals and reapply_comment_removals(), which write and read
                           the list of removals around the restore of a database backup
    http/
      routes.rs            one handler per kind of Post, which finds it as its reader sees it,
                           and what both share: the page of its thread, of COMMENTS_PER_PAGE,
                           with whether the Member asking may write; read_comment, which
                           answers one Comment; read_own_comments and read_own_comment, the
                           private list of a Member and one of it; and the forms: write_problem_comment,
                           write_solution_comment, write_reply, edit_comment,
                           remove_comment, cast_comment_vote and withdraw_comment_vote
      writing.rs           what the first three share: SentForm, a form as it was sent; write(), which
                           hands it to write_comment, logs what became of it and finds the page
                           to go to next, in the order sent; log_in_first(); and
                           thread_page_seen_by(), a page of a thread in a ThreadOrder, or its last one
      editing.rs           edit(), which hands the edit form to the use case, logs what became of it
                           and finds the page to go to next, by what writing.rs shares
      voting.rs            vote(), which hands either form of a Comment's pill to its use case, with
                           the VoteAction of the Problems feature, logs a Blocked Member's
                           refusal by their id alone, outside the request's span, whose path holds
                           the number, and finds the page to go to next, in the order sent
      vote_outcome.rs      the 303 of a Vote: at the Comment, on the page that holds it, the head of
                           the thread with an outcome code for a Blocked Member, or the 404 page
      own_comments.rs      page_of() and numbered(), a Member's own Comments, each with the title of
                           its Post when they still see that, which the feature that owns it says,
                           and one of them alone with its Votes too
      removing.rs          remove(), which removes one for its Member, logs the counts and finds
                           where to go back to: the thread the form names, or the Member's own list
                           when it names none, when they see it no more and on an older consent
      removal_outcome.rs   the 303 of a removal: the thread or the Member's own list, either of
                           which says so, or the 404 page
      edit_outcome.rs      the 303 of a refused edit: the edit page with a CommentEditPageError and
                           the text, or the 404 page
      writing_outcome.rs   the 303 of each answer: at the Comment written, or edited, on the page that holds
                           it, or back to a ThreadForm, at the end of the thread or under the
                           Comment answered (`responder`), with a CommentCode and the text
      outcome_codes.rs     CommentCode and CommentNoticeCode, the groups of codes about Comments
                           that the sets of a Post's page nest, CommentEditPageError, the set
                           of the edit page, and OwnCommentsPageNotice, the one of the private list
      seen_comment.rs      comment_seen_by(), which finds a Comment, then its Post as its reader
                           sees it, by post_seen_by(), and page_for(), the page of the thread
                           that holds it in a ThreadOrder, for read_comment, a Report and the way back from a form
      address.rs           the paths of a Comment on the site: the one to keep, its edit page, the page
                           of the thread and its fragments, the forms of the thread, and the one that is
                           the 404 page
      requests.rs          CommentPageParams, the page asked for, ThreadOrderParams, the order of a
                           thread (`orden`), CommentForm, ReplyForm, CommentEditForm, CommentRemovalForm
                           and CommentVoteForm, the order alone
      responses.rs         ThreadPageResponse, with the ThreadOrderResponse it was read in and a
                           CommentingStateResponse for a Member, which
                           holds a CommentingRefusalResponse, and its ThreadPlaceResponses, each a
                           ThreadCommentResponse or, where one was removed, a
                           RemovedCommentResponse, with whether it takes one more Reply, by the
                           rule of the domain crate, or, where a Hidden one is not the reader's,
                           an UnavailableCommentResponse, each with its Replies;
                           CommentResponse, what both are; SingleCommentResponse, one Comment read
                           by its number, with its CommentedPostResponse; OwnCommentResponse, one
                           on its Member's own list, with its OwnCommentPostResponse, and
                           OwnCommentToRemoveResponse, that one read alone with its Votes; and
                           TextPieceResponse
    infrastructure/
      queries.rs           the read queries (thread_page, count_thread, single_comment and
                           count_before, which its page is worked out from, and
                           count_of_each_post, how many Comments everyone sees under each
                           Post of a page of cards, in one query; posted_by_member, a page of
                           those a Member wrote, own_comment, one of them,
                           stored_votes_on_own, the Votes that go when they remove it, and
                           count_posted_by_member, how many); places_in_order!, which puts
                           the places of a thread in a ThreadOrder, for a page of it and for
                           count_before alike; and visible_comments!,
                           which decides which Comments, and lines in the place of one, a thread
                           shows its reader
      read_models.rs       the structs they fill (CommentReadModel, with its
                           CommentVotesReadModel, ThreadPlaceReadModel
                           with what it holds, HeldInPlace,
                           ThreadCountReadModel, SingleCommentReadModel, OwnCommentReadModel), and
                           pages_of(), how many pages a count makes
      comment_repository.rs
                           PgCommentRepository, the sqlx implementation of CommentRepository,
                           over the one table comments, whose row names a Problem or a Solution:
                           a write locks the Member, then the Post, then the Comments answered by
                           ascending number, and so do an edit, a removal, a hide and showing one again,
                           the last two with no Member; the caps count its rows and
                           removed_comments
      vote_repository.rs   PgCommentVoteRepository, the sqlx implementation of
                           CommentVoteRepository: a cast locks the Member, the Post, then the
                           Comment, so that none outlives a removal that leaves a placeholder; a
                           withdraw is one statement and locks nothing first, and the cleanup's
                           delete one that locks what it deletes in the order of their key
      by_member.rs         hide_comments_of(), which hides every Comment of a Member within the
                           transaction that blocks them, forget_who_commented(), which leaves
                           them and the records posted by nobody within the one in which the
                           Member leaves, once erase_comments_of() of erasure.rs removed them if
                           the Member asked, lock_posts_of(), the locks both need on the Posts,
                           and delete_votes_cast_by(), which deletes the Votes a Member cast on
                           Comments as they leave and as a maintainer removes all of theirs
      erasure.rs           lock_with_replies(), which locks a Comment, then its Replies, for a
                           removal and a hide alike; and what a removal does within its
                           transaction: erase() stores the records in
                           removed_comments, deletes the Reports and leaves of the rows and of
                           the Votes on them what the domain crate says; erase_comments_under(), which does so to every
                           Comment under a Post within the transaction that removes it;
                           erase_comments_of(), to every Comment of a Member within the one in
                           which they leave, with the threads around them locked;
                           lock_votes(), the one order in which whatever deletes Votes on
                           Comments locks them; and lock_members_recorded_with(), the locks that one takes before the
                           Post; and the reads of those records, removals_since() for the list of
                           removals among them
  images/                  the Images feature: the store pictures are kept in, the cleaner, a
                           Member adding and deleting an Image, a maintainer erasing one, and
                           the addresses an Image is fetched from; the upload's and the
                           deletion's routes are merged into the Problems' and into the
                           Solutions' in app.rs, since an
                           Image hangs from a post of either kind, and the addresses sit under
                           /api/v1/images
    mod.rs                 re-exports routes(), solution_routes(), serving_routes(), and for
                           the reads of a Problem and of a Solution, images_of,
                           ImageReadModel, ImageResponse and ImageAddingResponse; the store's
                           adapters, for
                           `server` and the tests, and the cleaner, for `server` and the tests;
                           and for the Members feature's Avatar, MeasuredCleaner, the upload
                           log's judge_upload and log_upload, and avatar_change_cap_reached;
                           and the Operator's command, for `server`;
                           and PgImageRepository, for the tests that arrange an Image
    cleanup.rs             clean_up(), the feature's part of the hourly cleanup, which runs
                           clean_up_pictures against the image store and logs how many objects
                           it deleted, never whose; a failure is logged at error
    operator.rs            what `backend image remove --key <key>` reads and runs for the
                           Operator: ImageToRemove, the key as the Image's address shows it,
                           read before the command connects; and remove_image_by_key(), which
                           runs erase_image and logs its own line, "a maintainer erased an
                           Image", the kind and the number of the post and the key, so a test
                           can read it; and reconcile_images(), what
                           `backend image reconcile` runs, which drives reconcile_pictures and
                           logs how many Image rows it dropped, in all and of each kind of
                           post, and how many Avatar keys it cleared
    seed.rs                seed_pictures(), what `seed-pictures` runs for `just seed`, local
                           only: the files of backend/seeds/pictures/ cleaned as an upload is,
                           written to the store under fixed keys, then their rows through
                           sample_rows.rs; objects whose row is not there are deleted again
    http/
      routes.rs            the handlers add_image and add_solution_image, POST
                           /api/v1/problems/{number}/images and
                           /api/v1/solutions/{number}/images, which both hand the request to
                           add_to(): it reads the whole body before it judges
                           anything, runs the one use case and logs one line per upload (the
                           kind of post, its outcome, the bytes in and
                           out and the decode time, never the file's name nor the description);
                           their #[utoipa::path] annotations; the routes' own body limit;
                           serving_routes(), GET /api/v1/images/{key}/1600.jpg and 400.jpg, a
                           read that goes straight to the image_seen_by of the Problems feature
                           and then of the Solutions', so a key with no row and an
                           Image of a Hidden post to anyone but its poster are the same 404,
                           then answers with the shared picture.rs; and the handlers
                           delete_image and delete_solution_image, POST
                           .../{number}/images/{key}/delete under each kind, which hand to
                           delete_from()
      requests.rs          ImageForm, which only describes the multipart body in the contract
      responses.rs         the response DTOs the reads of a Problem and of a Solution both
                           carry (ImageResponse, named `Image` in the contract, and
                           ImageAddingResponse, whether its poster may add one more and if not
                           why, with its ImageAddingRefusalResponse)
      outcome_codes.rs     the set of outcome codes the forms that add an Image can receive,
                           one for both kinds of post (ImagePageError), and the enums nested in
                           it but PictureCode, which http/upload_form.rs shares with the Avatar's
      image_outcome.rs     where the browser is sent after an upload or a deletion, by the
                           PostPage of the post: its page with its `aviso`, the
                           form at /problemas/<number>-<slug>/foto with or without an `error`
                           (a cap's code carries its wait, as posting's does), and as the edit
                           route answers a Blocked Member, a Hidden post or
                           one that is not theirs; a Solution's addresses and codes say
                           `imagen` where a Problem's say `foto`
    infrastructure/
      image_repository.rs  PgImageRepository, the sqlx implementation of ImageRepository, over
                           the one table problem_images, whose row names a Problem or a
                           Solution: the
                           add locks the Member's row, then the post's, so two uploads at once
                           cannot make four nor step over the Member's cap; a maintainer's erase
                           deletes the row by its key alone, in one statement; the cleanup reads
                           the keys of problem_images, of both kinds, and members.avatar_key
      upload_log.rs        picture_uploads as the caps count it, the whole site's rows and one
                           Member's of one UploadKind (Image or Avatar): judge_upload and
                           log_upload, in the transaction that adds an Image or sets an Avatar,
                           and by queries.rs
      queries.rs           images_of, the Images of a post of either kind in upload order,
                           which only its own read carries; image_upload_cap_reached, the read
                           query the poster's Problem or Solution asks,
                           and avatar_change_cap_reached, which the Member's own read asks
      read_models.rs       the struct images_of fills (ImageReadModel)
      image_key.rs         new_image_key(), 128 bits from the shared randomness.rs
      sample_rows.rs       the dev seed's rows, local only: add_sample_image and
                           set_sample_avatar, written straight to the tables as dev.sql writes
                           its own, only where the local stack holds none of its own
      store.rs             StoreAdapter, the enum that implements ObjectStore and that
                           IMAGE_STORE selects: Bucket, Directory, and Memory, which no
                           configuration selects
      bucket_store.rs      BucketStore: each object in production's private R2 bucket, over
                           S3's HTTP API signed with the shared sigv4.rs (no AWS SDK), the
                           bucket in the path; a GET answered NoSuchKey is missing, and the list
                           follows its continuation to the last page; and its unit tests
                           against a stand-in for the bucket on loopback
      s3_xml.rs            what S3 answers in XML: a page of the list, and an error's code
                           without its message; and its unit tests
      directory_store.rs   DirectoryStore: each object a file under IMAGE_STORE_DIRECTORY, for
                           `just dev` and `just prod-local`, written beside the objects and
                           moved under its key in one step; a key is a path below the directory
                           whose every part is a plain name, so one that would leave it, or name
                           the directory's own files, is refused
      memory_store.rs      MemoryStore, for the tests; clones share what they hold
      cleaner.rs           JpegCleaner, the Cleaner with the `image` crate (JPEG, PNG and WebP
                           only): the format told from the bytes, the size from the header before
                           a pixel is decoded, the decoder's allocation held to
                           DECODER_ALLOCATION_MAX (200 MiB), the decoded picture counted in it,
                           the EXIF orientation applied,
                           transparency flattened onto white, and JPEGs at JPEG_QUALITY (82)
                           that carry no metadata; MeasuredCleaner, one per upload, which
                           remembers the bytes in and out and the decode time for the log line
      decode_queue.rs      DecodeQueue: one file decoded at a time, in a blocking task behind a
                           semaphore of one permit, with at most WAITING_MAX (8) waiting and the
                           next answered Busy at once; and its unit tests
  members/                 the Members feature, the shape a feature that writes copies
    mod.rs                 re-exports the feature's surface: routes(), CurrentMember,
                           PgMemberRepository, which a feature that writes asks may_write of,
                           clean_up, the Operator's commands and what the tests need to log a
                           Member in or stand up a Pending login
    consent.rs             CONSENT_VERSION, the Privacy notice version a person consents to today;
                           CONTRIBUTING.md says when to bump it
    cleanup.rs             clean_up(), the feature's part of the hourly cleanup
    operator.rs            what the `backend member` commands run for the Operator:
                           leave_by_username(), the use case of the "Sí, dejar el sitio"
                           button, with the store the Avatar's object is deleted from and
                           whether the Comments go; list_departures() and reapply_leaves(),
                           which write and read the departures list, with that choice, around
                           the restore of a database backup;
                           MemberToBlock, block_by_username() and unblock_by_username(), what
                           `backend member block` and `backend member unblock` read and run,
                           the first logging its own line, so a test can read it;
                           remove_votes_by_username(), what `backend member remove-votes`
                           runs, through remove_votes of the Problems feature, and which logs
                           its own line, so a test can read it;
                           remove_avatar_by_username(), what `backend member remove-avatar`
                           runs, through remove_avatar, and which logs its own line, the
                           Member's id, so a test can read it;
                           LoginToUnblock and unblock_login_by_email(), what `backend login
                           unblock` reads and runs;
                           and send_operator_email_test(), what `backend operator email-test`
                           runs
    http/
      routes.rs            the handlers (me, log_out, send_login_code, login_attempt,
                           check_login_code, become_member, cancel_pending_login,
                           accept_privacy_notice, leave_the_site, set_avatar, which reads the
                           whole body before it judges anything and logs one line per upload,
                           never the file's name, and remove_avatar) and their
                           #[utoipa::path] annotations; and avatar_serving_routes(),
                           GET /api/v1/avatars/<key>.jpg, nested there in app.rs, a read that
                           goes straight to avatar_is_held, so a key no Member holds is a 404,
                           then answers with the shared picture.rs; axum captures whole
                           segments only, so its path is /{file} and the route takes `.jpg` off
      requests.rs          the request DTOs (LoginCodeForm, TypedLoginCodeForm, MembershipForm,
                           ConsentForm, LeaveForm; AvatarForm, which only describes the multipart body in
                           the contract); private to http
      responses.rs         the response DTOs (CurrentMemberResponse, with the Avatar's key and
                           AvatarSettingResponse, whether one may be set now and if not why,
                           and the count of the Solutions they posted;
                           LoginAttemptResponse, PendingLoginResponse); private to http
      avatar_outcome.rs    where the browser is sent after setting or removing an Avatar:
                           /perfil, with an outcome code or none
      outcome_codes.rs     the sets of outcome codes the feature's pages can receive
                           (ProfilePageError, ProfilePageNotice, LoginPageError,
                           LoginCodePageError, LoginCodePageNotice, UsernamePageError and
                           ConsentPageError), and the enums nested in them
      current_member.rs    the CurrentMember extractor, which answers 401 when nobody is logged in
      public_page.rs       public_page_member(), the Member whose Public page a path names, or the
                           404 of a name nobody has, for the read of each of its two lists
      cookies.rs           what both cookies share: their attributes and how one is read
      session_cookie.rs    the `__Host-session` cookie: how it is set, cleared and read
      login_cookie.rs      the `__Host-login` cookie, which names a browser's login attempt
      login_outcome.rs     where the browser is sent after asking for a Login code, after
                           typing one, after picking a Username or cancelling, after accepting
                           a changed Privacy notice and after leaving the site: the 303s,
                           with a code of outcome_codes.rs or, for the home page, a
                           HomePageNotice of the Problems feature, and the page each
                           LoginDestination lands on
      errors.rs            the mapping from the use cases' errors into AppError
    infrastructure/
      session_repository.rs  PgSessionRepository, the sqlx implementation of SessionRepository
      login_attempt_repository.rs  PgLoginAttemptRepository, the sqlx implementation of
                           LoginAttemptRepository: the attempts and the record of sent codes
      secret_token.rs      the random token a cookie carries; session_token.rs and login_token.rs
                           wrap it, and are the one place each that hashes it
      login_token.rs       LoginToken, and issue_login_code(), which draws a Login code
      sender.rs            SenderAdapter, the enum that implements LoginCodeSender and
                           OperatorEmailSender: Ses, Log and Recording, which keeps the codes and
                           the emails to the Operator in memory for the tests, and can be told
                           to refuse the latter
      ses.rs               SesSender: the one request to the SES HTTP API, signed with
                           the shared sigv4.rs
      login_email.rs       the subject and the body of the Login code email, in Spanish
      operator_email.rs    the subject, the body and the Reply-To of each email to the
                           Operator (the test email, a Report and the warnings that the site
                           reached its posting cap, its upload cap or its cap on Comments), in
                           Spanish
      member_repository.rs PgMemberRepository, the sqlx implementation of MemberRepository:
                           the Member an email Login belongs to, the one transaction that
                           creates a Member, the consent a Member gives again to a changed
                           Privacy notice, the transaction that erases a Member, the one that
                           erases a Member a restored backup brought back, how the records
                           of departures age, the block on each Login: recorded (with every
                           Problem, Solution and Comment the Member posted hidden in the same
                           transaction when the maintainer asks), cleared, read and lifted
                           once it lapses, and the block list: carried over onto a Login that
                           becomes a Member, taken off and cleaned
      member_store.rs      insert_member(), the write that stores a Member and their Login;
                           that transaction runs it, and the tests' helper calls it directly
      avatar_key.rs        new_avatar_key(), 128 bits from the shared randomness.rs
      member_erasure.rs    erase_member(), the writes that erase a Member who leaves the site,
                           answering the key of the Avatar that went with their row,
                           and erase_member_again(), the same after a backup restore; both
                           list each Blocked Login first, delete the Member's Votes on
                           Comments, on Problems and on Solutions, checks of Repositories and log of
                           statements, and leave the Problems, the Solutions and the Comments
                           the Member posted, and the records of Removed ones, posted by
                           nobody, and what they said a Solution addresses said by nobody;
                           the Comments are Removed instead when the Member chose so, which
                           the departure records
      block_list.rs        BlockListKey, BLOCK_LIST_KEY: the one place a Login is hashed for the
                           block list (ADR 0020), an HMAC-SHA-256 of its issuer and subject,
                           each after its length; and the writes that list a departing
                           Member's blocks, take a Login's entry off and delete the lapsed
                           ones
      queries.rs           the read queries (login_email, member_with_username,
                           departures_that_hold_a_member_id, avatar_of, the Member's own
                           Avatar, avatar_is_held, which an Avatar's address answers by, and
                           member_named, which public_page_member finds the Member of a Public
                           page and their Avatar with)
  problems/                the Problems feature, the shape a feature's reads copy
    mod.rs                 re-exports routes(), clean_up, the Operator's commands, and for a
                           feature that hangs from a Problem, the read of one by number and
                           its address; count_posted_by_member, how many a Member posted, for
                           the read of their Solutions; titles_of, what names those of a list to a
                           reader who sees them, for a Member's own Comments, as the Solutions
                           feature has one; the records and the list of removals,
                           which Solutions share, as their search shares SearchParams,
                           begin_search, words_to_compare, SIMILAR_PROBLEMS_THRESHOLD and
                           SIMILAR_PROBLEMS_MAX, as their list shares ListOrderParams,
                           ListOrder, ListNarrowing, Narrowed and CategoryResponse, as
                           their posts and edits share PgTagRepository, claim_tags, classify, delete_unused_tags and
                           what travels beside the code of a refused Tag (tag_in_query,
                           tag_wait_in_query), as one posted with a new Problem shares
                           earlier_post, judge_new_problem, store_problem, log_problem_posted,
                           duplicate_in_query, and as their Votes share VoteForm,
                           PillPressed, VoteFound and cast_failed; VoteAction, which the Votes on
                           Solutions and on Comments share; addressed_by and
                           addressed_by_each, the Problems a Solution addresses, and
                           lock_visible_problem; PgPostRepository, which tells the Solutions'
                           stop_addressing whether a Solution is there and their cleanup
                           forgets the posters of Removed ones through; and PgProblemRepository
                           and PgVoteRepository, for the tests that arrange a Problem and a Vote;
                           PgVoteRepository is also for the Members feature's command that
                           removes a Blocked Member's Votes, on Problems, on Solutions and on
                           Comments; and,
                           of the outcome codes, HomePageNotice, which the Members and the
                           Solutions features send too, ProblemPageError and ProblemPageNotice,
                           which the Images, the Reports and the Solutions features do, with
                           HiddenPostCode and VoteCode, which a Solution's page receives too,
                           PostingCapCode, CategoriesCode and TagsCode, which the Solutions'
                           codes nest, and
                           ProblemEditPageError with ProblemFormCode, for a Blocked Member's
                           Image
    cleanup.rs             clean_up(), the feature's part of the hourly cleanup, which runs
                           forget_old_posters for the Problems, and clean_up_tags
    operator.rs            what the `backend problem` commands run for the Operator:
                           ProblemToRemove, which reads what the command was given;
                           remove_problem_by_number(), which runs the use case and logs its own
                           line, so a test can read it;
                           problem_removals_since(), list_removals() and reapply_removals(),
                           which write and read the list of removals around the restore of a
                           database backup
    post_operator.rs       what `hide` and `unhide` of the `backend problem` and the `backend
                           solution` commands run, for a post of either kind: PostToHide and
                           post_number_given(), which read what the command was given;
                           hide_post_by_number() and unhide_post_by_number(), which run the use
                           cases and log their own lines; and their errors
    removal_list.rs        write_removals() and read_removals(), the text of a list of removals
                           of either kind or of Comments (RemovalsOf), which the Solutions and
                           the Comments features write and read too; a Solution's line starts
                           with the word `solution` and a Comment's with `comment`, so none of
                           the lists reads as another
    tag_operator.rs        what the `backend tag` commands run for a maintainer: tag_given()
                           and TagToMerge, which read the Tags the command was given;
                           refuse_tag_by_name(), allow_tag_by_name() and merge_tag_by_name(),
                           which run the use cases and log their own lines, naming the Tag
    http/
      mod.rs
      routes.rs            the handlers (list, search, post_problem, edit_problem, remove_problem,
                           read, sitemap, categories, popular_tags, posting_state, cast_vote,
                           withdraw_vote;
                           public_page, the read of a Public page, served from
                           public_page_routes() under /api/v1/members) and their
                           #[utoipa::path] annotations
      requests.rs          the request DTOs (ProblemForm, what the form at /publicar and the
                           edit form post, built from its fields as pairs since `category`
                           repeats; VoteForm, what the pill of either kind posts, `desde`
                           and what narrows and pages that list, or the home page;
                           ListOrderParams, the list's `order`, which the list of
                           Solutions takes too; ListNarrowingParams, the
                           list's `category` and `tag`; SearchParams, a search's `q`,
                           which the search of Solutions takes too); the rest private to
                           http
      narrowed.rs          Narrowed, the Category and the Tag a list of either kind was asked to
                           be narrowed by, looked up, or the 404 of one no visible post of that
                           kind carries; the list of Solutions takes it too
      outcome_codes.rs     the sets of outcome codes the feature's pages can receive
                           (PostingPageError, ProblemEditPageError; ProblemPageError, which
                           nests an enum per block of the page, and ProblemPageNotice, both of
                           which the Images, the Reports and the Solutions features send too;
                           HomePageError and
                           HomePageNotice, whose codes the Members and the Solutions features
                           send too; PostListPageError, of both lists), and the enums nested in
                           them, which other pages' sets reuse: ProblemTextCode, CategoriesCode,
                           TagsCode, the cap on new Tags included, PostingCapCode, VoteCode,
                           a refused Vote, and HiddenPostCode, an edit or an Image for a Hidden
                           post; and ProblemFormCode, which posting and editing share
      posting_outcome.rs   where the browser is sent after posting a Problem, with an outcome
                           code and what travels beside it, which the edit form shares:
                           tag_in_query(), duplicate_in_query() and tag_wait_in_query()
      edit_outcome.rs      where the browser is sent after saving the edit form: the Problem's
                           page at its new address, the edit page at its address as stored with
                           an outcome code, the Problem's page when it is
                           Hidden, the re-consent page, the login page or the bare number
      removal_outcome.rs   where the browser is sent after pressing "Sí, eliminar": the home page,
                           the login page or the bare number
      voting.rs            what the vote routes share: VoteAction, cast or withdraw, which those
                           of a Comment take too, and, for both kinds of post alone,
                           PillPressed, which builds what the feature's use case is
                           asked and turns its answer into the browser's next page, logging a Blocked Member's
                           refusal
      vote_outcome.rs      where the browser is sent after pressing the pill of either kind: back
                           where it was pressed, built from `desde` and what narrows and pages
                           its list (VotedFrom), and the post's kind and number, and never from an address in the request, a return to the list or to the home page ending
                           in the card's id; with an outcome code for a Blocked Member
      address.rs           post_number(), how a request writes the number of a Problem, of a
                           Solution or of a Comment, spelled as ADR 0018 says; and a Problem's address:
                           problem_path(), the path of its page, as the frontend's problemPath()
                           builds it; and post_path() and post_number_path(), those of a post of
                           either kind, with its slug and by its bare number
      responses.rs         the response DTOs (ProblemResponse for one Problem in full, with
                           the Images feature's ImageResponses and, for its poster, its
                           ImageAddingResponse, its CategoryResponses
                           and its Tags, ProblemSummaryResponse, what every list shows of a
                           Problem, with the excerpt, its counts of Solutions and Comments,
                           from ProblemCounts, and no description,
                           ProblemListItemResponse for the list and search, a summary with its
                           Categories, ProblemListResponse for the list's page and the
                           Category and Tag that narrowed it, CategoryResponse for the list of
                           Categories,
                           ProblemSearchResultsResponse for a search, the list's
                           page with the words searched and whether its items are similar
                           rather than exact, ProblemSitemapResponse for the sitemap, its
                           ProblemSitemapEntryResponses and the slugs of the Categories that
                           hold a Problem,
                           PostingStateResponse for the form's read, with its refusal and wait,
                           PublicPageResponse and
                           PublicPageProblemResponse for a Public page, a summary and whether
                           it is Hidden), built with From, or with a `new` or `each` that also
                           takes each Problem's Categories and counts, which add
                           the slug and the excerpt of the domain crate's `text` and the folded Username;
                           private to http but for CategoryResponse, which the list of
                           Solutions answers with too
    infrastructure/
      mod.rs
      queries.rs           the read queries (list, in its ListOrder and ListNarrowing, by a
                           Category's slug and a Tag's folded form, count, search, which reads
                           the words two ways, as typed and folded, against the `search` column,
                           ranks title over Place over description and runs with its count in
                           one transaction under a 2-second statement timeout; when nothing
                           matches and the words are not all filler it falls back, in the same
                           transaction, to at most SIMILAR_PROBLEMS_MAX Problems whose folded
                           title or Place is SIMILAR_PROBLEMS_THRESHOLD similar to the folded
                           words by word_similarity, with no trigram index; begin_search, the
                           transaction under that timeout, and words_to_compare, what a
                           fallback compares, which the search of Solutions takes too;
                           by_number, sitemap,
                           posted_by_member for a Public page, and count_posted_by_member, its
                           total and whether any of it is Hidden;
                           image_seen_by, whether a reader sees the Problem an Image hangs
                           from, which the Image's addresses answer by;
                           categories, the list in order; category_by_slug, the one a list
                           of either kind is narrowed by;
                           categories_of, the Categories of a page of Problems in one query;
                           categories_holding_a_problem, the sitemap's; tags_of, one Problem's
                           Tags by folded form; visible_tag, a Tag a visible Problem carries;
                           popular_tags, the Tags the most visible posts of both kinds carry;
                           addressed_by, the Problems a Solution addresses,
                           addressed_by_each, how many each Solution of a page addresses and the
                           first of them, in one query, and lock_visible_problem, which keeps
                           one from being hidden or removed while a Solution is posted for it,
                           the three for the Solutions feature)
                           and visible_problems!, the one place that decides which Problems a
                           read shows: every one not Hidden, and to the Member a Hidden one is
                           posted by, that one too; list, by_number and posted_by_member
                           count each Problem's Votes and whether the reader holds one
      post_repository.rs   PgPostRepository, the sqlx implementation of PostRepository, which
                           matches on the PostKind for the table and reads problems and
                           solutions directly, since it must find a Hidden post; a hide and an
                           unhide are one UPDATE, and so is forgetting the posters of the
                           records of a kind, in removed_posts, which holds both kinds
      problem_repository.rs  PgProblemRepository, the sqlx implementation of ProblemRepository,
                           which reads problems directly, since it must find a Hidden one; a
                           post is one transaction that locks the Member's row, looks for the
                           same Problem posted before and inserts it, its Categories and its
                           Tags, creating a Tag nobody has used, and writes its searched words
                           (classify of storage.rs) from them; the form's read takes the
                           same counts without a lock; the caps count the records of Removed
                           Problems with the rows; a removal deletes the row, its Votes, its
                           Reports, the statements that Solutions address it, its Images'
                           rows, answering their keys, its links to its Categories and Tags
                           and every Tag no other post carries, and
                           inserts the record in one transaction; an edit locks the row it
                           overwrites, replaces its Categories and Tags, writes its searched
                           words again and deletes a Tag it took off the last post that
                           carried it; earlier_post(), judge_new_problem() and store_problem()
                           are the parts of a post that one with a Solution runs too
      tags_of_a_post.rs    claim_tags(), which a post and an edit of either kind take their Tags
                           with: it locks those that exist, judges the new ones against the
                           NewTagCap, creates them and logs each
      tag_repository.rs    PgTagRepository, the sqlx implementation of TagRepository: a
                           maintainer's refusal or merge of a Tag locks the
                           Problems, then the Solutions, that carry it before the Tag, as an
                           edit does, acts on both, writes their searched words again and
                           counts each kind (TaggedPosts); the targets of the merges remembered
                           are folded in Rust, since SQL never folds a Tag
      storage.rs           what the feature's adapters share: classify(), which writes the
                           searched words of a post of either kind from its Categories and
                           Tags, delete_unused_tags(), which spares a Tag that a Solution
                           carries, and failed()
      removal_records.rs   the records of Removed posts of either kind, which the Solutions feature
                           writes through too: removed_by() and store_removal();
                           removed() and removals_since(), which read them for the Operator's
                           commands; and stored_hiding() and listed_removal(), which read the
                           hide of a post of either kind, or of a Comment, and a line of the
                           list of removals of either, from their columns
      vote_found.rs        VoteFound and cast_failed(), what the statements of a Vote on either
                           kind found or broke, as a Voting
      vote_repository.rs   PgVoteRepository, the sqlx implementation of VoteRepository: a cast
                           and a withdraw are one statement each, which finds the Problem
                           among those anyone can see; the removal reaches every Problem
                           and every Solution, in one transaction
      read_models.rs       the structs the read queries fill (ProblemReadModel,
                           AddressedProblemReadModel, AddressedOnCardReadModel,
                           ProblemSitemapEntryReadModel, PostedByMemberCountReadModel,
                           ProblemSearchReadModel, CategoryReadModel,
                           FiledCategoryReadModel, PostTitleReadModel, for a post of either kind)
  reports/                 the Reports feature, a write that copies members/; its routes are
                           merged into the Problems', the Solutions' and the Comments' in
                           app.rs, since a Report hangs from what it is about
    mod.rs                 re-exports routes(), solution_routes() and comment_routes(), clean_up, the Operator's command
                           and PgReportRepository, for the tests that arrange a Report
    cleanup.rs             clean_up(), the feature's part of the hourly cleanup
    operator.rs            what `backend report list --since <date>` runs: report_list_since(),
                           which reads the date, and list_reports(), which writes the list
    http/
      routes.rs            routes(), solution_routes() and comment_routes(), each with one
                           handler (send_report, send_solution_report and
                           send_comment_report), which finds the post or the Comment among
                           those anyone may see, receive(), which the three hand the form to,
                           and their #[utoipa::path] annotations
      requests.rs          the request DTO (ReportForm), with the honeypot; private to http
      outcome_codes.rs     the set of outcome codes the Report forms can receive, one for both
                           kinds of post and for a Comment (ReportPageError)
      report_outcome.rs    where the browser is sent after sending a Report: the post's page,
                           or the Comment in its thread, which thanks the person, the form with
                           an outcome code, and with what was typed when it is about a Comment,
                           or the bare number
    infrastructure/
      report_repository.rs PgReportRepository, the sqlx implementation of ReportRepository
      queries.rs           the read query of the Operator's list (received_since), which reads
                           problems, solutions and comments without visible_problems!,
                           visible_solutions! and visible_comments!, so the Reports of a
                           Hidden post or Comment are listed, and skips a Report about none
                           of the three
      read_models.rs       the struct it fills (ReportReadModel)
  solutions/               the Solutions feature
    mod.rs                 re-exports routes(), public_page_routes() and solution_routes();
                           HostsAdapter, for AppState, `server` and the tests;
                           PgSolutionRepository and PgRepositoryCheckRepository, for the tests;
                           proposing_block_path, where a login on the way to proposing a Solution
                           lands, solution_number_path, where one on the way to a Solution's
                           page does, and addressing_block_path, where one on the way to its
                           block for another Problem does; visible_tag, which the Problems
                           feature's Narrowed asks for a Tag of the list; solution_path and
                           by_number, for a Report about
                           a Solution and for an Image of one; image_seen_by, whether an Image
                           hangs from a Solution the reader sees; count_of_each_problem, how
                           many Solutions every read of a Problem
                           says it has, and count_posted_by_member, how many a Member posted,
                           for the read of their Problems and their own; of the outcome codes,
                           ProposingCode and WithdrawalCode, which a Problem's page nests, and
                           SolutionPageError and SolutionPageNotice, for the features whose
                           forms lead to a Solution's page, and SolutionEditPageError with
                           SolutionFormCode, for a Blocked Member's Image; clean_up(); and, for
                           `server`, the commands of operator.rs
    cleanup.rs             clean_up(), which deletes the old checks of Repositories and the old
                           log of statements, and lets the records of Removed Solutions forget
                           their posters, with forget_old_posters of the Problems feature
    operator.rs            what the `backend solution` commands run, but for hiding one and
                           showing it again, which are post_operator.rs's of the Problems
                           feature: SolutionToRemove and AddressingToStop, which
                           read what the command was given; remove_solution_by_number(), which
                           takes the store its Images' objects are deleted from, and
                           stop_addressing(), which run the use cases and log their own lines;
                           solution_removals_since(), list_solution_removals() and
                           reapply_solution_removals(), which write and read the list of
                           removals around the restore of a database backup; and their errors
    http/
      routes.rs            routes(), nested under the Problems' in app.rs: the handlers
                           check_repository, POST /api/v1/problems/{number}/solutions/check, the
                           first step of proposing, and proposal, GET .../solutions/proposal,
                           what the second step shows, which never asks a host; post_solution,
                           POST .../solutions, the second step; say_it_addresses and
                           withdraw_statement, POST .../solutions/{solution}/address and
                           .../withdraw; of_problem, GET .../solutions, a Problem's Solutions,
                           whether the Member asking may undo each and whether they may propose
                           one;
                           from public_page_routes(), served under /api/v1/members, the read
                           of a Public page's second list, public_page_solutions;
                           and, from solution_routes(), served under /api/v1/solutions, list,
                           GET /api/v1/solutions, every visible one newest first or by Votes,
                           in the `order` the list of Problems takes, narrowed by
                           a `category` and a `tag` of its own, which it finds through
                           the Problems feature's Narrowed, read,
                           one Solution by its number, with its Images and whether its poster
                           may add one more, and whether the Member asking may say that it
                           addresses another Problem, search, GET /api/v1/solutions/search,
                           which cleans the words and logs only that it ran, how many it
                           matched and whether it fell back, sitemap, the address and last
                           change of every visible one and the Categories whose list holds
                           one, categories, GET /api/v1/solutions/categories, those same
                           Categories with their names, for the row above the list,
                           edit_solution and remove_solution,
                           POST /api/v1/solutions/{number}/edit and .../remove, and
                           say_it_addresses_another, POST .../address, the statement made from
                           the Solution's page, which shares the use case and its logging with
                           say_it_addresses; cast_vote and withdraw_vote, POST .../vote and
                           .../vote/withdraw, answered by the Problems feature's PillPressed;
                           and their #[utoipa::path] annotations
      standalone_routes.rs the handlers of posting a Solution that starts from its Repository,
                           which solution_routes() merges: check_repository,
                           POST /api/v1/solutions/check, proposal, GET .../proposal,
                           posting_state, GET .../posting, the Member's caps and the
                           Categories, and post_solution, POST /api/v1/solutions, for the
                           Problem its body names, or with the new one it holds. They
                           share the logging, the read of a
                           proposal and the post with routes.rs
      standalone_outcome.rs  where the browser is sent after each of those steps: the form,
                           /publicar/solucion/formulario, the page of the Solution posted with
                           a SolutionPageNotice, or that of the one the Repository already
                           is, at its block `#otro-problema`; and on a refusal the login page,
                           the re-consent page, /publicar/solucion with a
                           SolutionPostingPageError, or the form with a
                           SolutionPostingFormPageError and what was typed, at `#problema`
                           when the Problem is what is wrong
      typed_in_query.rs    what was typed in any form of a Solution, carried back to it by a
                           refusal, by the names of its fields (http/typed_in_query.rs)
      address.rs           solution_path() and solution_number_path(), a Solution's address on
                           the site; and its unit tests
      edit_outcome.rs      where the browser is sent after saving a Solution's edit form, as a
                           Problem's edit_outcome.rs does: its page at its new address, the edit
                           page at its address as stored with a SolutionEditPageError and what
                           was typed, its page with a HiddenPostCode, `/soluciones/<number>`, or the login or
                           re-consent page
      refused_fields.rs    RefusedFields, the code of the rule or of the cap on new Tags that
                           refused what a form of a Solution holds, with what travels beside
                           it, and the way back to the form with what was typed
      outcome_codes.rs     the sets of outcome codes the feature's pages can receive:
                           SolutionPageError, which nests an enum per block of a Solution's page
                           and which the Images and the Problems features send too, and
                           SolutionPageNotice, which the Images and the Reports features do;
                           ProposalPageError, of the second step of proposing one;
                           SolutionEditPageError, of its edit page, which the Images feature
                           sends too; SolutionPostingPageError, of the first step of posting
                           one from its Repository, and SolutionPostingFormPageError, of the
                           form it leads to;
                           and the groups that forms about a Solution are refused
                           with: SolutionFieldsCode, what every form of one shares,
                           which nests SolutionTextCode, Where to use it included, and the
                           Problems feature's CategoriesCode and TagsCode; ProposingCode, all those of the block "Proponer una Solución",
                           which nests SolutionFormCode, a block, RepositoryCheckCode,
                           ProposalRefusal, which the second step's read answers too and
                           which nests UnusableRepositoryCode, which the first step from a
                           Repository receives too, and AddressingSolutionCode,
                           StatementCapCode and the Problems feature's PostingCapCode;
                           WithdrawalCode, of undoing a statement, which ProblemPageError nests
                           beside it; and AddressingCode, all those of the block "¿Atiende otro
                           Problema?", which nests SolutionFormCode, StatementCapCode,
                           AddressedProblemCode and ProblemChoiceCode, the Problem chosen,
                           which the form from a Repository receives too, beside
                           NewProblemCode, all those of a new Problem written there, each
                           stated in full with its `problema-`
      removal_outcome.rs   where the browser is sent after removing a Solution: the home page
                           with a HomePageNotice of the Problems feature, `/soluciones/<number>` or the login
                           page
      requests.rs          the request DTOs (RepositoryCheckForm, SolutionForm,
                           StandaloneSolutionForm, the same with the Problem's number or the
                           title, description and Place of a new one, the
                           words searched for it and the number of the Problem its Categories
                           and Tags were filled in from, and
                           SolutionEditForm, which has no Repository: the three describe their
                           bodies to the contract, and the routes read each as a TypedSolution,
                           since `category` repeats; AddressForm, the number
                           of the Problem a Solution is said to address, ProposalParams,
                           SolutionListParams, the list's `category` and `tag`); private
                           to http
      responses.rs         the response DTOs (ProposalResponse, with the checked Repository and
                           the ProposedSolutionResponse it already is, or the ProposalRefusal
                           that sends the Member back to the first step;
                           SolutionPostingStateResponse, the Problems feature's
                           PostingStateResponse, the wait of the cap on checks and the
                           Categories; RepositoryResponse; SolutionSummaryResponse, what a list shows of a
                           Solution, with the excerpt and no description, its count of Votes
                           and whether the Member asking holds one, how many Problems it
                           addresses and the first, a FirstProblemResponse, how many
                           Comments it has, and its Categories and Tags; SolutionResponse for
                           one in full, a summary, the AddressedProblemResponses and the Images
                           feature's ImageResponses and ImageAddingResponse, and a
                           PostingStateResponse of the caps on statements;
                           ProblemSolutionsResponse for a Problem's, each a
                           ProblemSolutionResponse, with the ProposingStateResponse of the Member
                           asking; PublicPageSolutionsResponse and PublicPageSolutionResponse
                           for a Public page's, a summary and whether it is Hidden;
                           SolutionSearchResultsResponse for a search, a page of summaries
                           whose total counts the exact matches, with the words searched and
                           whether its items are similar ones instead;
                           SolutionListResponse for the list of every one, a page of summaries
                           and the Category, the Problems feature's CategoryResponse, and Tag
                           that narrowed it;
                           SolutionSitemapResponse, its SolutionSitemapEntryResponses and the
                           slugs of the Categories whose list holds a Solution);
                           private to http
      addressing_outcome.rs  where the browser is sent after saying on a Solution's page that it
                           addresses another Problem: that page with a SolutionPageNotice,
                           its block `#otro-problema` with an AddressingCode (a cap's
                           carries its wait, `ya-atiende` the Problem's number),
                           `/soluciones/<number>`, or the login or re-consent page; and the block's address
      proposing_outcome.rs where the browser is sent after each step: after the first, the
                           second; after the second, or after undoing it, the Problem's page
                           with a ProblemPageNotice, or with a WithdrawalCode at its top; and
                           on a refusal of a step the login page, the re-consent page, the
                           block `#proponer` of the Problem's page with a ProposingCode (a
                           cap's carries its wait, `ya-atiende` the Solution's number), or the
                           second step with a ProposalPageError and what was typed
    infrastructure/
      check_repository.rs  PgRepositoryCheckRepository, the sqlx implementation of
                           RepositoryCheckRepository: a check locks its Member's row, so two at
                           once cannot step over the cap; it finds the Problem through the
                           Problems feature's by_number, as nobody
      solution_repository.rs  PgSolutionRepository, the sqlx implementation of
                           SolutionRepository, which reads solutions directly, since a Hidden
                           one still holds its Repository; a post is one transaction that locks
                           the Member's row, then the Problem's while anyone can see it, looks
                           for the Solution the Repository already is, judges the posting caps
                           against the Solutions and the records of Removed ones, and inserts
                           the Solution, unless the unique host and numeric id refuse it, its
                           Categories, its Tags through claim_tags of the Problems feature, and
                           the statement; one with a new Problem is one transaction too, which
                           judges and stores the Problem through the Problems feature's
                           judge_new_problem and store_problem; a removal and an edit
                           delete a Tag no post carries any
                           more; a removal deletes the rows of its Images too,
                           answering their keys; saying it, undoing it, and editing and removing the
                           Solution lock its row too; a
                           maintainer's removal locks its poster's row before it, as their
                           leaving does
      filing.rs            a Solution's own links to Categories and Tags, which no Problem's
                           touch: file(), which writes the Solution's searched words too, through
                           classify of the Problems feature, unfile(), tags_on(),
                           lock_tags_on() and is_filed_as()
      vote_repository.rs   PgSolutionVoteRepository, the sqlx implementation of
                           SolutionVoteRepository, in the shape of PgVoteRepository
      storage.rs           what the adapters share: lock_member() and failed()
      queries.rs           latest_public_check, the Member's latest check that found the Repository
                           public, by either path of a renamed one, which the second step shows
                           and posts with; by_number, one Solution; image_seen_by, whether a
                           reader sees the Solution an Image hangs from; list, every visible one
                           in the Problems feature's ListOrder and ListNarrowing, by its own
                           Categories and Tags, and count, how many; visible_tag, a Tag a visible
                           Solution carries; categories_holding_a_solution,
                           the Categories a visible one is filed under, the sitemap's and the
                           row's above the list; sitemap, the
                           address and last change of every visible one; of_problem, a Problem's, most
                           voted first and then oldest statement first, with whether the
                           reader may withdraw each,
                           and count_of_each_problem, how many they are for each Problem of a
                           page, in one query; on_cards, what the cards of a page of Solutions
                           show beside their rows, the Problems, the Categories and Tags of
                           each, from filing_of, its Votes, from votes_on, and how many Comments it
                           has, from the Comments feature; posted_by_member for a
                           Public page, and count_posted_by_member, its total and whether any
                           of it is Hidden, which a Member's own read takes too; titles_of, the
                           numbers and names of those with some ids that a reader sees; search,
                           which reads the words as the search of Problems does, and once
                           more with every `/` typed made a space, against the `search` column, ranks name
                           over path over description and runs with its count in one
                           transaction of the Problems feature's begin_search; when nothing
                           matches it falls back to at most SIMILAR_SOLUTIONS_MAX Solutions
                           whose folded name, or the folded last part of whose path, is
                           SIMILAR_SOLUTIONS_THRESHOLD similar to the words, which is the
                           threshold of Problems;
                           proposed_solution, the one a checked Repository already is, Hidden or
                           not; lock_visible_solution, for the writes about one; and
                           visible_solutions!, the one place that
                           decides which Solutions a read shows, by visible_problems!'s rule
      read_models.rs       the structs they fill (CheckedRepositoryReadModel, SolutionReadModel,
                           PostedByMemberCountReadModel, ProblemSolutionCountReadModel,
                           ProposedSolutionReadModel, SolutionSearchReadModel,
                           SolutionSitemapEntryReadModel, SolutionFilingReadModel, the
                           Categories and Tags of one, SolutionVotesReadModel, its Votes, and
                           SolutionCardsReadModel)
      hosts.rs             HostsAdapter, the enum that implements RepositoryHosts and that
                           REPOSITORY_HOSTS selects: Live and Sample; and its unit test
      live_hosts.rs        LiveHosts, which Live asks: one anonymous request, and one more for a
                           renamed Repository, within 5 seconds and 1 MB; it leaves a host whose
                           limit is spent alone, which it answers as NotAsked unless the check
                           had sent a request, and logs each check without the path; and its
                           unit tests, against a server on loopback that plays the hosts with
                           the answers recorded in crates/api/tests/hosts/
      host_api.rs          what differs between the three APIs: where each answers, the path it
                           is asked at, how its answer is read, and GitLab's licences
      allowance.rs         what an answer's headers say of the requests a host still allows, and
                           until when its limit is spent; and its unit tests
      sample_hosts.rs      the invented Repositories Sample answers from, with no network, which
                           CONTRIBUTING.md lists: one per host at least, with and without a
                           licence, a renamed one, a path never answered, one whose host is
                           not asked, and those of the dev seed's Solutions; any other
                           address has none; and its unit tests
  http/                    HTTP pieces every feature shares
    error.rs               AppError and the RFC 9457 Problem Details response
    pagination.rs          PageParams, PageRequest, Page
    client.rs              Client: who a request comes from, the way the login caps count it and
                           a Report records it
    csrf.rs                the CSRF check on every non-safe method, and PublicOrigin
    redirect.rs            see_other: the 303 every form is answered with; each feature picks
                           the page, mostly in its *_outcome.rs; see_other_with_code() and
                           with_code(), the same page, a narrowed list's address included, told
                           an outcome code, which take only an
                           OutcomeCode, the enum of a page's set; with_parameter(), what
                           travels beside a code; percent_encoded, for what a
                           person typed that travels back in its query string
    site_pages.rs          the pages more than one feature sends a browser to: the home page,
                           HOME_PAGE; the login page,
                           log_in_first(), which takes the LoginDestination to come back to, and
                           log_in_to_return_to(), for a post's page; and the re-consent page,
                           accept_privacy_notice_first()
    typed_in_query.rs      with_typed(): what was typed in a form, carried back to it by a
                           refusal in the query string, but for the longest texts of an address
                           that would pass 28 KiB, which it marks with `incompleto=1`; the limit
                           goes with the Dockerfile's NODE_OPTIONS
    upload_form.rs         read_upload(): the multipart body of an upload, an Image's
                           `description` then `file` or an Avatar's `file`, read to its end; a
                           file part that never ends is TooHeavy, a body Next.js cut above
                           10 MiB; UPLOAD_BODY_MAX (12 MiB); and PictureCode, the outcome codes
                           of a file that was not kept
    wait.rs                WaitResponse, a cap's wait as the reads that say a cap is reached
                           send it; and wait_in_query and minutes_in_query, the same wait as a
                           refused form's 303 carries it
    posted_by.rs           PostedByResponse, Posted by as the reads of a Problem, of a
                           Solution and of a Comment send it
    picture.rs             StoredPicture, the answer of a stored picture whose row the route
                           found, an Image's or an Avatar's: image/jpeg, nosniff, a sandboxing
                           Content-Security-Policy, `private, no-cache` and an ETag of the key
                           and the size; a 304 to a matching If-None-Match before the store is
                           asked; a store that fails or lacks the object is a 503 logged with
                           the key
  platform/                process wiring
    config.rs              environment configuration
    db.rs                  MIGRATOR and the schema check
    telemetry.rs           logging, the request id and the request log: method, path, request
                           id, client_ip, status and duration_ms, and never the query string, for
                           every route, since a search's words travel in it (spec #268)
crates/api/tests/          one file per feature or contract, driving the router
  common/                  the shared test module: the SQL that writes a table, but for the schema
                           tests', and what two files share; mod.rs re-exports it all, so a test file
                           names any of it as common::<name>
    mod.rs                 Site, the app of one test, which keeps the emails it was asked to
                           send and the MemoryStore its pictures are kept in; a request as a
                           browser on the site makes it: read(), press(), which sends a form,
                           and upload_in_pieces(); assert_sent_to(), which checks where a 303
                           sends the browser, and set_cookies(), what it was handed; count(),
                           how many rows a table holds, and constraint_broken(), the
                           constraint a refused statement broke
    members.rs             logged_in_member(), which hands a test a logged-in Member's cookie,
                           seeded_member(), which logs in a Member of the dev seed, and
                           seeded_vecina(), its vecina; pending_login(), which hands it the
                           cookie of a person who has yet to pick a Username; block() and
                           block_hiding_posts(), which block a Member as the maintainer's command
                           does;
                           consent_to_the_older_notice(), which makes a Member's consent stale;
                           leave_by_the_form(), which leaves the site as the browser does
                           and lands on the farewell, and leave_removing_comments(), the same
                           with the box ticked
    member_rows.rs         single writes for the tests of a rule the schema holds on Members and
                           Logins, each answering what the database said
    problems.rs            with_problem(), which stores a NewProblem posted by a Member, and
                           with_vote(); the acts, such as post_problem_as(); and
                           remove_problem(), which removes one as the maintainer's command does
    solutions.rs           with_solution(), which stores a NewSolution; said(), which stores that
                           a Member said a Solution addresses a Problem; with_checks(); the acts,
                           such as post_solution_as(); and proposal_as(), the read of the second
                           step of proposing one, and standalone_proposal_as(), with no Problem
    comments.rs            ana_and_two_posts(), a Problem and a Solution to write under;
                           thread_uri(), where a thread is read and its form posts, and
                           replies_uri(); send_comment_as() and send_reply_as(), the forms, and
                           comment_edit_uri() and send_comment_edit_as(), those of an edit, and
                           comment_removal_uri() and press_remove_comment_as(), of a removal;
                           renumber_comment(), which gives one a number a log holds by no chance;
                           with_comment_edited_at(), an edit of a given date by the adapter;
                           write_comment_as(), which writes a Comment or a Reply by the use case,
                           write_comment_telling(), which keeps the emails to the Operator too,
                           and commenting_state_of(); cast_vote_on_comment_as() and
                           withdraw_vote_on_comment_as(), a Vote by the use cases,
                           press_vote_on_comment_as() and press_withdraw_vote_on_comment_as(),
                           one by the forms of the pill, at comment_vote_uri() and
                           comment_vote_withdrawal_uri(), and
                           with_votes_on_comments(), several by the use case;
                           votes_on_comments(), those stored, voted_comments(), the Comments
                           that hold any, and lock_votes_on_comment(), which holds those on one
                           for a test of two writes at once; thread_page_of(), a page of a
                           thread as someone reads it, and votes_in(), the counts it tells;
                           with_comment(), with_comments_ago() and with_reply(), which store
                           them through the adapter;
                           remove_comment_as(), which removes one by the use case as its Member,
                           remove_comment_by_command() and
                           remove_comment_with_replies_by_command(), as the maintainer's command
                           does; hide_comment_by_command() and unhide_comment_by_command(), and
                           the same two with Replies; lock_comment(), which holds one for a test of
                           two writes at once, and insert_reply(), which stores a Reply within such a
                           transaction;
                           write_comment_hide(), a hide held under way; refuse_comments()
                           and refuse_comment_hides(), which make the next write or hide
                           fail; and stored_comments(),
                           comment_hides() and comment_records(), what the tables hold
    posts.rs               what is the same for a Post of either kind: hide_problem() and
                           hide_solution(), which hide one as the maintainer's commands do,
                           and unhide_problem() and unhide_solution(), which show it again;
                           lock_post(), which holds one for a test of two writes at once;
                           with_record(), which stores the record a Removed one leaves;
                           refuse_to_forget_posters(), which makes the cleanup of one kind's
                           records fail; and the reads, such as records(), hides(),
                           solutions_and_count_of() and problems_and_count_of()
    reports.rs             with_report(), which stores a Report on a Post, and
                           with_comment_report(), one on a Comment
    images.rs              with_image() and with_avatar(), which store an Image or an Avatar with
                           its objects; erase_image(), which erases an Image as the maintainer's
                           command does; stored() and stored_keys(), what the store holds; and
                           hourly_upload_cap_filled(), the email to the Operator
    time.rs                time passing, one function per thing that ages and its scope, such as
                           let_sessions_age() and end_first_day_of()
    backup.rs              back_up() and restore(), the one simulation of a database backup
                           restored, every table and sequence
    logging.rs             capture_logs(), which captures the logs at a level or above, and why
                           each *_logging.rs is a binary of its own
```

Each folder's `mod.rs` declares its modules; the map names only the ones worth a note.
A feature's `mod.rs` and a layer's keep their modules private and re-export what the folder offers.
The shared `http/mod.rs` and `platform/mod.rs` declare theirs `pub` and re-export nothing, so the crate names the full path, such as `crate::http::error::AppError`.
The map leaves out `build.rs`, which rebuilds the crate when a migration changes.

### `backend/crates/server`: the binaries

`src/main.rs` is the `backend` binary (`migrate`, `serve`, `member leave --username <name> [--remove-comments]`, `member departures`, `member reapply-leaves`, `member block --username <name> --reason <category> [--until <date>] [--hide-posts]`, `member unblock --username <name>`, `member remove-votes --username <name>`, `member remove-avatar --username <name>`, `login unblock --email <address>`, `operator email-test`, `report list --since <date>`, `problem hide --number <n> --reason <category> [--note <text>]`, `problem unhide --number <n>`, `problem remove --number <n> --reason <category>`, `problem removals --since <date>`, `problem reapply-removals`, `solution hide --number <n> --reason <category> [--note <text>]`, `solution unhide --number <n>`, `solution remove --number <n> --reason <category>`, `solution removals --since <date>`, `solution reapply-removals`, `solution stop-addressing --number <n> --problem <n>`, `comment hide --number <n> --reason <category> [--note <text>] [--with-replies]`, `comment unhide --number <n> [--with-replies]`, `comment remove --number <n> --reason <category> [--with-replies]`, `comment removals --since <date>`, `comment reapply-removals`, `image remove --key <key>`, `image reconcile`, `tag refuse --tag <tag>`, `tag allow --tag <tag>` and `tag merge --from <tag> --into <tag>`), `src/bin/openapi.rs` writes `backend/openapi.json`, `src/bin/seed-pictures.rs` runs `api::seed_pictures` for `just seed`, local only, and `src/bin/check-database-locale.rs` is the check `just check-backend` runs before the tests: the database server has production's locale ([ADR 0023](docs/adr/0023-search-folds-text-itself-and-every-database-runs-the-c-locale.md)).
`server` holds no feature code: it reads the configuration, builds the pool, the sender of **Login codes** and of the emails to the **Operator**, the store pictures are kept in, what answers for the hosts of **Repositories**, which it logs at start, and `AppState`, serves `api::router`, calls `api::clean_up` every hour, and calls `api::leave_by_username`, `api::list_departures`, `api::reapply_leaves`, `api::send_operator_email_test`, `api::report_list_since`, `api::list_reports`, `api::PostToHide::read`, `api::post_number_given`, `api::hide_post_by_number`, `api::unhide_post_by_number`, `api::ProblemToRemove::read`, `api::remove_problem_by_number`, `api::problem_removals_since`, `api::list_removals`, `api::reapply_removals`, `api::SolutionToRemove::read`, `api::remove_solution_by_number`, `api::solution_removals_since`, `api::list_solution_removals`, `api::reapply_solution_removals`, `api::AddressingToStop::read`, `api::stop_addressing`, `api::CommentToHide::read`, `api::hide_comment_by_number`, `api::CommentToUnhide::read`, `api::unhide_comment_by_number`, `api::CommentToRemove::read`, `api::remove_comment_by_number`, `api::comment_removals_since`, `api::list_comment_removals`, `api::CommentRemovals::read`, `api::reapply_comment_removals`, `api::MemberToBlock::read`, `api::block_by_username`, `api::unblock_by_username`, `api::remove_votes_by_username`, `api::remove_avatar_by_username`, `api::ImageToRemove::read`, `api::remove_image_by_key`, `api::reconcile_images`, `api::tag_given`, `api::refuse_tag_by_name`, `api::allow_tag_by_name`, `api::TagToMerge::read`, `api::merge_tag_by_name`, `api::LoginToUnblock::read` and `api::unblock_login_by_email` for the Operator.

Beside the crates, `backend/migrations/` holds the schema, `backend/seeds/dev.sql` the sample **Problems**, **Solutions**, **Members**, **Votes**, **Categories**, **Tags** and **Comments** of the local stack, the **Tags** refused and merged included, `backend/seeds/pictures/` the files its sample **Images** and **Avatar** are cleaned from, and `backend/openapi.json` the generated API contract.

### `frontend`: rendering only

Next.js renders and nothing else ([ADR 0001](docs/adr/0001-nextjs-as-thin-ssr-frontend.md)): no Server Functions, and no Route Handlers besides `app/sitemap.ts` and `app/robots.ts`.

```text
frontend/
  app/                     Next.js's own files only: layout.tsx, page.tsx, error.tsx, not-found.tsx,
                           sitemap.ts, globals.css, icon.svg, ...
    page.tsx               the home page: the six most voted Problems and the six most voted
                           Solutions in two sections of the same shape (home-section.tsx), on the
                           lists' cards, whose pills send `desde=inicio` to come back here; the
                           notices above the heading, a Blocked Member's refused Vote among
                           them; and the redirect to /problemas of an `orden` or a `pagina`,
                           which the list of Problems had here before
    problemas/page.tsx     the list of every Problem, newest first at /problemas, by Votes at
                           ?orden=votos (any other `orden` is newest first), 20 to a page, a
                           later page at ?pagina=N, with a Blocked Member's refused Vote above
                           the heading, narrowed at ?categoria=<slug>&etiqueta=<tag>, either or
                           both; what the API answers 404 for, and a `pagina` that names no
                           page, is the 404 page (list-address.ts). The whole list, and a
                           Category's while it holds a Problem, is canonical to itself without
                           `orden` or `pagina`, indexed and in the sitemap; an empty Category's,
                           and any list with a Tag, is noindex, follow
    soluciones/page.tsx    the list of every Solution, newest first at /soluciones, by
                           Votes at ?orden=votos, 20 to a page on a Public page's cards, with
                           a Blocked Member's refused Vote above the heading, narrowed at
                           ?categoria=<slug>&etiqueta=<tag>, either or both, in the frame of the
                           list of Problems (list-frame.tsx), its links within /soluciones and its
                           row naming the Categories that hold a Solution. What the API
                           answers 404 for, and a `pagina` that names no page, is the 404 page
                           (solution-list-address.ts). The whole list, and a Category's while it
                           holds a Solution, is canonical to itself without `orden` or `pagina`, indexed and
                           in the sitemap; an empty Category's, and any list with a Tag, is
                           noindex, follow. The whole list, empty, says so with a link to the
                           Problems
    _components/           components only the root route's files use: the layout's and the
                           error boundaries' (request-id.tsx, server-error-page.tsx,
                           site-header.tsx, whose links are "Problemas" and "Soluciones", the
                           list being read marked as the current page, then the search box and
                           "Entrar" or member-menu.tsx, the Member menu: a <details> whose
                           control is the Member's own Avatar or the first letter of their
                           Username (components/avatar-circle.tsx), holding the Username, "Publicar un Problema", "Publicar una
                           Solución", "Mi perfil", "Mi página pública" and "Salir"; site-footer.tsx, which holds the
                           site's name, the way home; and home-section.tsx, a section of the
                           home page: its heading, its post button, the link to its full list
                           and its cards, or that there are none)
    problemas/[address]/page.tsx  a Problem's page at /problemas/<number>-<slug> (ADR 0018): it
                           answers the current address, redirects any other slug with a 308 and
                           anything else with the 404 page, all before it renders; it says
                           the Problem was posted to the Member who just posted it, thanks
                           the person who reported it and links to its Report form; it shows
                           the Vote pill, words spelled out, beside the title and again under
                           the description with a line inviting the reader to vote, sending no
                           `desde`, and a Blocked Member's refused Vote above the back link;
                           to its poster it links to the edit page, the form that adds an Image
                           ("Agregar una foto (N de 3)", gone at three) and the confirmation
                           page beside the Report form, says the changes were saved or the
                           Image added or deleted, and asks after posting "¿Quieres agregar
                           fotos?" as a link to that form; once edited, "Editado el" and the
                           date follow Posted by; its Images, if it has any, sit between the
                           meta line and the description (components/post-images.tsx),
                           each a plain <img> of the API's 1600 px file with its stored width
                           and height inside a link to it, its alt the description or "Foto
                           del Problema: <title>", and the first is its Open Graph image;
                           under each, its poster alone reads "Foto n de m" and "Eliminar esta
                           foto", Hidden or not; under the line of the pill, "Soluciones", the
                           Solutions that address it (_components/problem-solutions.tsx), or
                           that nobody proposed one, and at their foot the block "Proponer una
                           Solución" (_components/proposing-block.tsx), with the id `proponer`
                           the API's 303 names: a plain form with a Repository's address posted
                           to the API, the sentence of the `error` it came back with above the
                           field, from PROPOSING_ERRORS, the block's part of the page's map; a link to the login page that lands back on the block for
                           nobody logged in, and the block or the limit the read's `proposing`
                           names in place of the hint and the field; above the back link, that a
                           Solution was posted, said to address it or taken off it, and in the
                           row of one "Quitar de este Problema" to the Member who may undo it,
                           as the read's `mayWithdraw` says; a Hidden one, which only
                           its poster reads, shows no such block,
                           is noindex and says it was hidden instead of showing the pills and
                           linking to either form, links its poster to the confirmation page
                           alone, and says it cannot be edited when an edit was refused for it;
                           above the line of the Report, the thread of its Comments
                           (components/comment-thread.tsx) with the forms that write one and
                           answer one, most voted first, or newest first at `?orden=recientes`,
                           a later page at `?pagina=N` in either; one past the last leads to the
                           last in the same order, and every page is canonical to the address
                           without `orden` and `pagina`
    problemas/[address]/comentarios/[comment]/page.tsx  a Comment's own address (ADR 0029),
                           which shows nothing: it redirects while it renders, with a 307 to the
                           page of the thread that holds the Comment, at `#comentario-<n>`, with
                           a 308 to the same address under the right Post when it names another,
                           and is the 404 page for anything the reader does not see
                           (comment-thread.ts)
    problemas/[address]/comentarios/[comment]/editar/page.tsx  the edit page of a Comment
                           (components/comment-edit-form.tsx), noindex, for its own Member: 404
                           for anybody else, the login page for nobody logged in, and a sentence
                           in place of the form while they are Blocked or it or its Post is Hidden
    problemas/[address]/comentarios/[comment]/eliminar/page.tsx  the page that confirms removing a
                           Comment (components/comment-removal.tsx), noindex, for its own Member,
                           Hidden, Blocked or on an older consent; 404 for anybody else, whoever
                           posted the Post included, and the login page for nobody logged in
    problemas/[address]/comentarios/[comment]/reportar/page.tsx  the Report form of a Comment
                           (components/comment-report-form.tsx), noindex; its address answers
                           308 for another Post or an outdated slug, and 404 for a Comment not
                           everyone sees, to its own Member and the Post's poster too
    problemas/[address]/proponer/page.tsx  the second step of proposing a Solution, at
                           `?repositorio=<address>`, noindex: a sheet with the Problem, the
                           Repository and its licence, from the API's `proposal`, which asks no
                           host, then the form that posts the Solution, its Categories and Tags
                           filled in from the Problem and a text's error in place of its hint
                           (components/solution-form.tsx), or for a
                           Repository that is a Solution already the form that says it addresses
                           this Problem too (_components/existing-solution.tsx); its address
                           answers 308, keeping `repositorio`, and 404 as the Problem's page
                           does, and 404 for a Hidden one; nobody logged in is sent to the login
                           page, and whatever leaves nothing to do here leads back to the block,
                           with its `error` unless it is a block or a limit, which the block
                           reads for itself
    soluciones/[address]/page.tsx  a Solution's page at /soluciones/<number>-<slug>, which answers
                           308 and 404 as a Problem's does: its name with the Vote pill beside
                           it, words spelled out, its Categories and Tags
                           (components/solution-filing.tsx), a sheet with its
                           Repository, where to use it, its licence, who posted it and when, with
                           "Editado el" once edited, and the Problems it addresses with their
                           counts of Votes (_components/addressed-problems.tsx), or that they are
                           gone; then its Images, if it has any, as a Problem's are
                           (components/post-images.tsx), their alt the description or "Imagen
                           de la Solución: <name>", the first its Open Graph image, under each
                           "Imagen n de m" and "Eliminar esta imagen" for its poster alone,
                           Hidden or not; then its description, the block "¿Atiende otro
                           Problema?" (_components/addressing-block.tsx), with the id
                           `otro-problema` the API's 303 names: a plain GET form that searches
                           the Problems, its words in `q`, and returns to the block with the
                           first page of what the search finds as radio buttons, one it already
                           addresses marked and disabled, in a form posted to the API; above
                           them the sentence of the `error` it came back with, from
                           ADDRESSING_ERRORS, the block's part of the page's map; a link to the
                           login page that lands back on the block for nobody logged in, and
                           the block or the limit the read's `addressing` names in place of the
                           search; and the way to report it, with "Editar", "Agregar una
                           imagen (N de 3)", gone at three, and "Eliminar" for its poster;
                           above the back link, that it was posted from its Repository, that a
                           Report was received, the changes were
                           saved, an Image added or deleted or another Problem said; a Hidden one, which only its
                           poster reads, is noindex, says it was hidden and links to "Eliminar"
                           alone, and says it cannot be edited when an edit was refused for it;
                           under the block, the thread of its Comments, as on a Problem's
    soluciones/[address]/comentarios/[comment]/page.tsx  a Comment's own address, as under a
                           Problem
    soluciones/[address]/comentarios/[comment]/editar/page.tsx  the edit page of a Comment,
                           as under a Problem
    soluciones/[address]/comentarios/[comment]/eliminar/page.tsx  the page that confirms removing
                           a Comment, as under a Problem
    soluciones/[address]/comentarios/[comment]/reportar/page.tsx  the Report form of a Comment,
                           as under a Problem
    soluciones/[address]/imagen/page.tsx  the form that adds an Image to a Solution, a Problem's
                           (components/image-form.tsx) in the copy that says "imagen", posted
                           to the API's route for Solutions; its address answers as the
                           Solution's edit page does
    soluciones/[address]/imagen/[key]/eliminar/page.tsx  the confirmation of deleting a
                           Solution's Image, a Problem's (components/image-deletion.tsx) in the
                           copy that says "imagen"; it answers as the Solution's confirmation
                           page does, and a key that is not one of its Images gets the 404 page
    soluciones/[address]/reportar/page.tsx  a Solution's Report form, as a Problem's below
    soluciones/[address]/editar/page.tsx  a Solution's edit page: its Repository as text, which
                           never changes, and the second step's form filled with the Solution as
                           stored, or with what was typed after a refusal; its address, and a block, answer as on a Problem's
    soluciones/[address]/eliminar/page.tsx  the confirmation of removing a Solution, with how many
                           Votes it holds, Problems it addresses and Comments go with it; its
                           address answers as a Problem's does
    problemas/[address]/reportar/page.tsx  the Report form, a plain form posted to the API,
                           noindex; its address answers 308 and 404 as the Problem's page does,
                           and 404 for a Hidden one
    problemas/[address]/editar/page.tsx  the edit page, the posting form filled with the Problem
                           as stored and posted to the API, noindex; its address answers 308 and
                           404 as the Problem's page does, nobody logged in is sent to the login
                           page, anyone but its poster gets the 404 page, a Hidden one too, and a
                           Blocked Member sees the block in place of the form
    problemas/[address]/foto/page.tsx  the form that adds an Image (components/image-form.tsx),
                           a multipart form, posted to the API with the description before
                           the file, noindex; its address answers as the edit page's does, a
                           refused file comes back with its sentence above the file field, and
                           the read's refusal (three Images, a cap) replaces the form with one
                           sentence
    problemas/[address]/foto/[key]/eliminar/page.tsx  the confirmation of deleting an Image
                           (components/image-deletion.tsx): "Eliminar una foto", the Problem's
                           title, the Image's 400 px file and "Sí, eliminar", a plain form
                           posted to the API, noindex; it answers
                           as the Problem's confirmation page does, and a key that is not one
                           of the Problem's Images gets the 404 page
    problemas/[address]/eliminar/page.tsx  the confirmation page: the Problem's title, its counts
                           of Votes, of Solutions and of the Comments that go with it and "Sí, eliminar", a plain form posted to the API, noindex;
                           its address answers 308 and 404 as the Problem's page does, nobody
                           logged in is sent to the login page and anyone but its poster gets
                           the 404 page, while its poster may open it Hidden, Blocked or on an
                           older consent
    miembros/[username]/page.tsx  a Member's Public page at /miembros/<folded Username> (ADR
                           0021): their Avatar as a small circle at the left of the Username
                           as typed, or nothing without one, "Problemas (N)" and "Soluciones (N)"
                           as links to its two lists, the one shown marked, and the Problems they
                           posted on the list's cards, newest first, 20 to a page with the page
                           links under them at `?pagina=N`; to its own Member a notice linking
                           to /perfil, whose second line explains "Oculto" on every page while
                           any of theirs is Hidden (the read's `anyHidden`), and their Hidden
                           Problems marked "Oculto" with no pill;
                           pills send no `desde`, so a Vote lands on the Problem's page;
                           noindex, follow, and not in the sitemap; any other spelling of the
                           Username redirects with a 308, and no such Member, a `pagina` that is
                           not a number from 1 and one past the last page are the 404 page
                           (public-page-address.ts), all before it renders;
                           _components/public-page-frame.tsx is what its two lists share, the
                           sentence in place of an empty one included
    miembros/[username]/soluciones/page.tsx  the second list of that page, the Solutions they
                           posted on cards of their own (components/solution-list.tsx), under
                           the same rules, a Hidden one with no pill
    buscar/page.tsx        the results of a search at /buscar?q=…: "Resultados para «…»" with the
                           words the API cleaned, "Problemas (N) · Soluciones (M)", each a link
                           to its kind at `?q=…&tipo=problemas` or `tipo=soluciones` and
                           counting exact matches, then the shown kind's cards, the list's for
                           Problems and a Public page's for Solutions, best match first, 20 to
                           a page with the page links at `?q=…&tipo=…&pagina=N`, each kind
                           paged on its own. With no `tipo`, or one naming no kind, it opens on
                           the Solutions only when no Problem matches exactly and one Solution
                           does. Similar ones of the shown kind under their line with the count
                           at 0 and no page links; a kind with none beside the other says so
                           and links to it, the Problems' side inviting to post; a search that
                           finds neither kind offering "Publicar un Problema"; with no words, a
                           wide box and no call to the API. Pills send no `desde`; noindex,
                           follow, its canonical at /problemas, and not in the sitemap; a `pagina` that
                           is not a number from 1 or past the shown kind's last page is the
                           404 page (search-address.ts)
    privacidad/page.tsx    the Privacy notice; its text is in messages/es.json
    privacidad/aceptar/page.tsx  the re-consent page: it asks a Member whose consent is to an
                           older Privacy notice to accept the one in force, or to leave
    publicar/page.tsx      the form a Member posts a Problem with, a plain form posted to the API,
                           noindex and wider than the other pages: five numbered questions,
                           the Categories as boxes from the API's list and the Tags with the
                           popular ones as text, and the guidance column
                           (components/problem-form/), one summary of why a post was refused and where the text is, and in place
                           of the form
                           the block or the cap the API's posting state names, below that summary
                           when a refused post came back to it; nobody logged in is sent to the
                           login page
    publicar/solucion/page.tsx  where posting a Solution starts from its Repository and no Problem's
                           page, noindex: the address, in the form of the block "Proponer una
                           Solución" (components/repository-form.tsx), posted to
                           /api/v1/solutions/check, with why the last one was refused above the
                           field; in its place the block, the posting cap or the limit of checks
                           the API's solution posting state names; nobody logged in is sent to
                           the login page, which leads back here
    publicar/solucion/formulario/page.tsx  the second step, at `?repositorio=<address>`, noindex: a
                           sheet with the Repository and its licence, from the API's `proposal`,
                           which asks no host, and the form (components/solution-form.tsx) with
                           the search of the Problem it addresses, which is a GET back to this
                           page, so what was typed and picked is read from the query string, as it
                           is after a refusal, and the Categories and Tags of the Problem picked
                           fill in the fields the Member left untouched; "No encuentro el
                           Problema" opens the fields of a new Problem by the same GET, as a
                           refusal of one does when the address names no part, kept
                           when closed, with the Problem a refusal says it repeats offered in
                           its place, or the cap on Problems the API's posting state names; no usable check, a
                           block or a posting cap leads back to the first step, and a
                           Repository that is a Solution by now to that one's page, at the
                           block for another Problem
    normas/page.tsx        the Posting rules; their text is in messages/es.json, and no Member
                           consents to them
    entrar/page.tsx        the login page: the form that asks for a Login code, which passes
                           `destino` on to the API as a code it keeps only when on its list
    entrar/codigo/page.tsx the page that says where the Login code went and asks for it
    entrar/nombre/page.tsx the page where a person with a Pending login picks a Username and
                           consents
    perfil/page.tsx        the private profile page: what the site holds about the Member, the
                           row "Foto de perfil", whose multipart form posts a file to the API's
                           /api/v1/me/avatar and whose "Quitar la foto" posts a plain form,
                           both coming back here with a notice or a refusal in that row, and in
                           place of the file control the block or the daily or site-wide cap
                           the read's `avatarSetting` names; and "Lo que publicaste", how many
                           Problems and how many Solutions they posted, each count a link to its
                           list on their Public page, at 0 too unless both are; and "Tus
                           comentarios", how many Comments they wrote, a link to their list
    perfil/dejar/page.tsx  the page that says what leaving the site erases and asks to confirm;
                           it is also where "No acepto" of the re-consent page leads; to a
                           Member with Problems or Solutions still on the site it says they can
                           no longer edit or remove them, and links each count to its list on
                           their Public page, and to one with Comments that only the site's team can
                           remove them afterwards, with their count linked to perfil/comentarios and
                           an unticked box, remove_comments, that removes them all
    perfil/comentarios/page.tsx  the private list of every Comment and Reply the Member wrote, newest
                           first, noindex, open on an older consent: each with its Post's title, a
                           link to the Comment's own address, or a sentence for a Post they see no
                           more, "Editar" where the API takes an edit and "Eliminar" always; a
                           `pagina` past the last leads to the last one, as in a thread; nobody
                           logged in is sent to the login page
    perfil/comentarios/[comment]/eliminar/page.tsx  the page that confirms removing one from that
                           list (components/comment-removal.tsx), noindex and open on an older consent
                           too: it hangs from the list since the Comment's own address names the
                           Post, which the Member may see no more; 404 for one that is not theirs
    <route>/_components/   components only that route uses
  components/              components shared across routes: outside-link.tsx, the one link to an
                           address a Member supplied, with rel="nofollow ugc noopener";
                           repository-link.tsx, a Repository's host and path as such a link;
                           post-description.tsx, the description of a Problem or a Solution on
                           its page, in paragraphs;
                           posting-limits.tsx, the sentence that a Blocked Member may not post
                           and a limit's wait in words, for /publicar and wherever a Solution is
                           posted from, and the sentence of each limit on a Problem or a Solution;
                           repository-form.tsx, the first step of posting a Solution: the
                           address of its Repository and the sentence of each refusal, from
                           REPOSITORY_ERRORS, for the
                           block "Proponer una Solución" and /publicar/solucion;
                           checked-repository.tsx, the rows of the second step's sheet about the
                           Repository, for both ways in; posting-links.tsx, "Publicar un
                           Problema" and "Publicar una Solución" in the header of both lists;
                           report-form.tsx, the page with the Report form of a Problem, a
                           Solution or a Comment, and comment-report-form.tsx, the one of a
                           Comment, with the Comment above the form and what was typed back in it;
                           removal-confirmation.tsx, the page that confirms removing either;
                           post-images.tsx, the Images on the page of either, and imageAlt(),
                           their alt text; image-form.tsx, the form that adds an Image to
                           either, and image-deletion.tsx, the confirmation of deleting one,
                           each in the copy of the namespace it is given, since a Problem says
                           "foto" where a Solution says "imagen";
                           editing-blocked.tsx, what a Blocked Member reads in place of the edit
                           form of either; filing-fields.tsx, the fields of the Categories and
                           the Tags, for the forms of either, with the sentences of their
                           refusals (FILING_ERRORS); solution-form.tsx, the fields of a Solution, which the
                           second step of either way in posts one with and the edit page edits
                           one with, and the maps of outcome codes of what its fields hold,
                           SOLUTION_FIELDS_ERRORS, of the second step of proposing one and
                           of the edit page, PROPOSAL_ERRORS and SOLUTION_EDIT_ERRORS;
                           problem-section.tsx, the part of that form that
                           asks for the Problem when it starts from no Problem's page, which
                           shows one of two and keeps what the other holds in hidden fields:
                           problem-picker.tsx, the search, with
                           "Elegir este Problema", which fills in its Categories and Tags, and
                           new-problem-fields.tsx, the fields of a new one, each with the map
                           of the codes it says, PROBLEM_PICKER_ERRORS and
                           NEW_PROBLEM_ERRORS; field-error.tsx, the
                           sentence of a refusal by its field;
                           problem-search.tsx, the search of a Problem to pick, its field and
                           the radio buttons of what it found, for that part and for the block
                           on a Solution's page;
                           problem-list.tsx, the cards of the
                           list of Problems, of the home page, of a Public page and of /buscar, which carry the id `problema-<number>`
                           a Vote's 303 returns to; solution-list.tsx, the cards of any list of
                           Solutions, which carry the id `solucion-<number>` for the same
                           reason; where-to-use-link.tsx, "Úsala en
                           <host>" on such a card and on a Problem's rows; posted-by.tsx, who a Problem or a Solution
                           was posted by and when, in the list, on a Problem's page, its rows of
                           Solutions included, on a Solution's and on a Public page, the Username
                           a link to that Member's Public page; filed-under.tsx, the Categories
                           of a Problem or a Solution as links separated by "·", and its Tags as
                           quieter ones, each to the narrowed list of its kind: a Problem's
                           Categories on its card, its search row and its page, its Tags on its
                           page alone; solution-filing.tsx, the line of both on a Solution's
                           card and page; list-frame.tsx, what the lists of Problems and of
                           Solutions share, each with its own words, cards and addresses: the
                           heading, the Category's name or the line of the Tag with "Quitar",
                           both ways to post, the row of Categories, the order links
                           (order-links.tsx, whose OrderNav draws those of a thread too), the cards and the page links, or the empty state (empty-state.tsx, to which the whole list of
                           Solutions gives a link to the Problems); category-row.tsx,
                           "Todas" and the Categories a list gives it as links, the chosen one
                           marked: every one for Problems, those that hold a Solution for
                           Solutions; avatar.tsx, a Member's Avatar
                           as a small circle, its alt their Username, on their Public page and
                           /perfil; avatar-circle.tsx, the smaller one of the Member menu and of
                           each Comment, or the first letter of the Username without one (ADR
                           0021); comment-thread.tsx, a page of the thread of a Post of either
                           kind, the links to its two orders, which its page links, dates,
                           pills and forms keep, its Comments with their Replies, a Hidden one marked "Oculto"
                           to its own Member, and the line where one was removed or is not
                           available, with its pill and "Reportar" under each that anyone may see and "Editar" under
                           the reader's own, "Eliminar" under those in any state, that one was
                           just written, edited or removed, or that a Blocked Member's Vote on one
                           was not counted, and what each form is told: closed or not, and what came
                           back to it; comment-forms.tsx, those forms, plain ones posted to the
                           API: the one at the end of the thread and the one folded under each
                           Comment, "Responder", with what stands in the place of a closed one,
                           the one at the end alone on an older consent, which links to the
                           re-consent page, and, for nobody logged in, "Entra para comentar" and "Responder" as
                           links to the login page that land back on the form or the Comment,
                           refusedInThread(), which finds the form a refusal is about, and the
                           copy of the codes that refuse a Comment, or a Vote on one
                           (COMMENT_VOTE_ERRORS); comment-edit-form.tsx, the
                           edit page of one, with the field and what stands in the place of a
                           closed form taken from those, and the copy of its own codes;
                           comment-removal.tsx, the page that confirms removing one, with how
                           many Replies stay, how many Votes go and the Comment, from its
                           thread or from its Member's own list; own-comment-byline.tsx, the line over one on that
                           list, with its Post's title and its date;
                           comment-count.tsx, how
                           many Comments a Post has, on its card, a link to its thread;
                           comment-body.tsx, one Comment as the thread,
                           its Report form and the page that removes it show it;
                           lines.tsx, a text with its line breaks and what ends a paragraph
                           of it, for a description and a Comment; page-links.tsx, "← Anterior",
                           "Página N de M" and "Siguiente →" under a list of more than one page,
                           which any list can take with its own addresses; vote-pill.tsx, the
                           count of Votes of a Problem, a Solution or a Comment, told which, which for a
                           Member is a plain form posted to the API to cast a Vote or withdraw
                           it, with `desde` naming where it was pressed, or on a Comment `orden`
                           the order its thread was read in, and for anybody else a
                           link to the login page; with `spelled` it shows "Votar", on a
                           Solution "Votar: merece usarse", or "Quitar mi voto" beside the
                           count; vote-count.tsx, the count alone, beside each Problem on a
                           Solution's page and each Solution on a Problem's;
                           vote-refused-notice.tsx, the notice that a Blocked Member's Vote
                           was not counted, on both lists, on the home page, on the page of
                           either kind and at the head of a thread, and VOTE_ERRORS, the map of VoteCode their maps spread;
                           list-refusal.tsx, what both lists show for an `error`, from the one
                           map of their set;
                           unknown-refusal.tsx, the generic line for an `error` a page does not
                           know, once at its top;
                           problem-form/, the posting form's five questions, those of a
                           Problem's text shared with a Solution's form
                           (problem-questions.tsx), its guidance
                           column and its one summary of a refusal, which /publicar posts a
                           Problem with and the edit page edits one with; the summary serves
                           a Solution's edit page too, and form-refused.tsx holds the maps of
                           outcome codes of both pages, POSTING_ERRORS and EDIT_ERRORS;
                           form-draft/, the Client Components that keep what is typed in the forms
                           of a Problem and of a Solution in the tab (ADR 0019): FormDraft, inside
                           each form, DraftKept, the words that depend on there being a draft, and
                           ClearStoredDraft and ClearDraftsOnSubmit, which clear it once the post is
                           stored and on logging out or leaving
  lib/
    api/
      client.ts            the raw typed client; only lib/api/ imports it
      problems.ts          the Problems API module: listProblems(), readProblem(),
                           listCategories(), listPopularTags(),
                           readProblemSitemap(), readPostingState(), their types,
                           POST_PROBLEM_PATH, where the form at /publicar posts, and
                           problemPath(), the one function that builds a Problem's address;
                           editFormPath() and removalFormPath(), the addresses below it, and
                           saveEditPath() and confirmRemovalPath(), where their forms post;
                           logInToProblemPath(), the login page that lands back on it;
                           readPublicPage() and publicPagePath(), a Member's Public page;
                           searchProblems(), one page of a search;
                           countOwnProblems(), its total read as its own Member, which
                           /perfil and the leave confirmation show
      solutions.ts         the Solutions API module: readProblemSolutions(), the Solutions of a
                           Problem and whether the Member may propose one, with their types;
                           checkRepositoryPath(), where the block "Proponer una Solución" posts,
                           logInToProposePath(), the login page that lands back on it, and
                           proposingBlockPath(), its address; SOLUTION_POSTING_PATH,
                           /publicar/solucion, with solutionPostingErrorPath(),
                           LOG_IN_TO_POST_SOLUTION, the login page that lands back on it,
                           CHECK_STANDALONE_REPOSITORY_PATH, where its form posts, and
                           readSolutionPostingState() and readStandaloneProposal(), what it and
                           the step after it read, SOLUTION_POSTING_FORM_PATH, that step's
                           page, and POST_STANDALONE_SOLUTION_PATH, where it posts;
                           repositoryIn(), the address a second step's
                           `repositorio` names; readProposal(), what the second
                           step shows, and proposalPath(), its address; postSolutionPath(),
                           sayItAddressesPath() and withdrawStatementPath(), where the
                           step's two forms and "Quitar de este Problema" post;
                           addressingBlockPath(), the block of a Solution's page that says it
                           addresses another Problem, logInToAddressPath(), the login page that
                           lands back on it, and sayItAddressesAnotherPath(), where it posts;
                           repositoryAddress(), a Repository's address as the site shows it,
                           and repositoryUrl(), the whole of it; and
                           solutionPath(), the one function that builds a Solution's address,
                           with solutionEditFormPath() and solutionRemovalFormPath(), those below
                           it, saveSolutionEditPath() and confirmSolutionRemovalPath(), where
                           their forms post, and logInToSolutionPath(), the login page that
                           lands back on it; readPublicPageSolutions() and
                           publicPageSolutionsPath(), the second list of a Member's Public page;
                           readSolution(), one in full; listSolutions(), a page of the list of
                           every one, and listSolutionCategories(), the Categories of the row
                           above it; readSolutionSitemap(); and
                           searchSolutions(), a page of a search of Solutions
      images.ts            the Images API module: largeImagePath() and smallImagePath(), the
                           addresses of an Image's 1600 px and 400 px files, which the browser
                           fetches with its own cookies; addImagePath(), where the form that
                           adds one posts, and imageFormPath(), the form's address below the
                           Problem's; deleteImagePath(), where "Sí, eliminar" posts, and
                           imageDeletionPath(), the confirmation's address below the form's; the
                           same four for a Solution, addSolutionImagePath(),
                           solutionImageFormPath() at /imagen, deleteSolutionImagePath() and
                           solutionImageDeletionPath(); the domain's limits the form shows; the
                           PostImage, ImageAdding and ImagePageError types
      reports.ts           the Reports API module: sendReportPath(), where the Report form posts,
                           and reportFormPath(), the form's address below the Problem's;
                           sendSolutionReportPath() and solutionReportFormPath(), a Solution's;
                           sendCommentReportPath() and commentReportFormPath(), a Comment's
      comments.ts          the Comments API module: readThread(), a page of the thread of a Post
                           of either kind, and readComment(), where one is read; threadPath(),
                           a page's address, commentInThreadPath(), a Comment's place on it, and
                           commentPath(), the address of a Comment that keeps working; THREAD_ANCHOR
                           and commentAnchor(), the ids those name; writeCommentPath() and
                           writeReplyPath(), where the forms of a thread post, and
                           COMMENT_FORM_ANCHOR and replyFormAnchor(), their ids;
                           logInToCommentPath() and logInToReplyPath(), the login pages that
                           come back to the form and to a Comment; and commentEditFormPath() and
                           saveCommentEditPath(), its edit page and where that posts, and
                           commentRemovalFormPath() and removeCommentPath(), those of its removal;
                           and readOwnComments() and readOwnComment(), the Member's own list and
                           one of it, with ownCommentsPath() and ownCommentRemovalFormPath(), their
                           pages
      votes.ts             the Votes API module: votePath(), where the pill of a Problem, a
                           Solution or a Comment posts to cast a Vote or withdraw one,
                           VotedFromThread, the field a Comment's sends, and VotedFrom, the fields
                           that name where it was pressed: `desde`, and of a narrowed or later
                           page of a list `categoria`, `etiqueta` and `pagina`
      members.ts           the Members API module: currentMember(), cached for the request being
                           rendered, loginAttempt(), and their types, those of the outcome codes
                           of the feature's pages included; SET_AVATAR_PATH and
                           REMOVE_AVATAR_PATH, where /perfil's forms post, and avatarPath(),
                           the address of an Avatar's file, which the browser fetches itself
    api-types.ts           generated from backend/openapi.json by `just gen`; never edited
    *.ts                   helpers with no UI: the logger, the request id, the cookies an API
                           call forwards, the words the header's search box holds and the list
                           whose link it marks (request-context.ts), where the box searches and
                           how its words travel from proxy.ts (searched-words.ts), which list an
                           address is, for that mark (current-list.ts), the site and API URLs,
                           the address the Operator is written to (operator.ts), the rules that
                           turn an address segment into a post of either kind, its 308 or its
                           404 (post-address.ts), those rules for a Problem
                           (problem-address.ts) and for a Solution (solution-address.ts), the
                           number an address segment starts with, and a public number alone
                           (post-number.ts), the page of a thread a `pagina` and an `orden` name, and where a
                           Comment's own address leads, the Comment a Report form is for, the
                           one an edit page is for and what closes it, the one a removal is
                           confirmed for, and
                           how many go with a Post when it is removed (comment-thread.ts), what a refusal brings back to a form in the
                           query string (typed-in-query.ts),
                           the list of a Public page an address segment and a `pagina` name, or
                           its 308 or 404 (public-page-address.ts), the page a `pagina` names and a
                           list's last page (page-number.ts), a search's address and its page,
                           or its 404 (search-address.ts), the address of the list of Problems, at
                           /problemas, narrowed by a Category or a Tag or not, the Tag in its
                           display form, encoded, which the row, the order and page links
                           build, its page or its 404, the redirect of its old addresses at /,
                           and what the pills of a list of either kind send to come back to it
                           (list-address.ts), the list of
                           Solutions' address, at /soluciones, narrowed the same way or not and
                           in either order, and its page or its 404
                           (solution-list-address.ts), what a Solution's form opens with: what
                           was typed, from the query string, and the Categories and Tags of the
                           Problem picked, and which part asks for the Problem
                           (solution-form-values.ts), the drafts of the forms in the tab's
                           sessionStorage, their keys and how they are read, written and cleared
                           (form-draft.ts),
                           the Member a page renders for once their consent is current
                           (consent.ts), whether a code of the query string is one a page knows
                           (is-key-of.ts), what a page shows for an outcome code: readOutcome(),
                           the one way to read one, OutcomeCopy, the type of a page's map, and
                           SHOWN_FROM_STATE (outcome-code.ts), what travels beside a code:
                           waitIn(), the one reader of `minutos` and `horas`, postedBeforeIn(),
                           addressingSolutionIn(), addressedProblemIn(), answeredCommentIn(),
                           earlierCommentIn(), refusedTagIn() and
                           refusedUsernameIn() (outcome-parameters.ts), the login page told that a Pending login
                           expired (expired-login.ts), the Open Graph fields every page spreads into its own
                           (open-graph.ts)
  i18n/                    next-intl wiring
  messages/es.json         the Spanish copy
  public/og-image.png      the link preview picture every page names, 1200 by 630 and under 300 KB
  proxy.ts                 gives every request its request id and logs it, with its method and
                           path and never its query string, as telemetry.rs does, since a
                           search's words travel in it; on /buscar it hands the words searched
                           on to the header's search box, and on a list which list it is, to
                           the header's link to it
  instrumentation.ts       runs once at start: refuses a bad SITE_URL or LOG_FORMAT, wires logging
```

## Where does my code go?

| You are adding | It goes in |
|---|---|
| An entity, a value object or a rule about one | `crates/domain/src/<feature>/<entity>.rs`, with its `thiserror` enum |
| A rule about text that several features share, such as the slug | `crates/domain/src/text/<rule>.rs`, re-exported from `text/mod.rs` |
| A use case, with its error enum | `crates/domain/src/<feature>/application/<use_case>.rs` |
| A port: a trait a use case needs the outside world to implement | `crates/domain/src/<feature>/application/ports.rs` |
| The implementation of a port, sqlx or not | `crates/api/src/<feature>/infrastructure/` |
| A read query, and the read model it fills | `crates/api/src/<feature>/infrastructure/queries.rs` and `read_models.rs` |
| A handler and its OpenAPI annotation | `crates/api/src/<feature>/http/routes.rs`, or `standalone_routes.rs` for posting a **Solution** that starts from its **Repository** |
| A request or response DTO | `crates/api/src/<feature>/http/` (`requests.rs`, `responses.rs`) |
| An outcome code: why a form was refused, or what it did, as the page it leads to reads it | A variant of the page's set, in `crates/api/src/<feature>/http/outcome_codes.rs` of the feature the page belongs to, or of an enum nested in it, with when it is sent as the variant's comment; then its copy in the page's map ([below](#outcome-codes)) |
| The mapping from an entity or a read model to a DTO | A `From` beside the DTO in `http` |
| The mapping from a use case's error to an HTTP status | `crates/api/src/<feature>/http/`, into `AppError` |
| A new feature | `crates/api/src/<feature>/` and, if it has rules or writes, `crates/domain/src/<feature>/`, copying `problems/` for its reads and `members/` for its writes; nest its routes in `app.rs` |
| A handler that needs to know who is logged in | An argument of type `members::CurrentMember`, or `Option<CurrentMember>` when it only greets, is a form route that answers a logged-out browser with a `303`, as leaving the site does, or is a read whose answer depends on who is asking, as reading one **Problem** shows a **Hidden** one to the **Member** it is **posted by**, and a **Public page's** reads list a **Member's** **Hidden** **Problems** and **Solutions** only to them, and every read of a **Problem**, of a **Solution** or of a thread of **Comments** that shows **Votes** says whether they hold one, or is a form anyone sends that leads back to what depends on them, as a **Report** about a **Comment** does to a page of its thread; never a cookie or a session |
| A type, a rule or a behaviour every kind of post shares, such as a hide, a posting cap or the **Tags** | `crates/domain/src/problems/`, and `crates/api/src/problems/` for its adapter and its command, taking a `PostKind`, or a `PostNumber`, where the kinds differ, re-exported from each `mod.rs`; only what differs is written per kind |
| Something another feature may use | A re-export in the feature's `mod.rs` |
| An HTTP piece several features use (an extractor, an error, paging) | `crates/api/src/http/` |
| A piece of an adapter that several features' adapters use, such as signing a request to AWS | `crates/api/src/<piece>.rs`, as `sigv4.rs`, under the same rules as a feature's `infrastructure` |
| Configuration, the migrator, the schema check, logging: process wiring no feature owns | `crates/api/src/platform/` |
| Building the pool and `AppState`, a subcommand of the binary | `crates/server/src/main.rs` |
| Reading an argument that the Operator's commands of several features take alike, such as a date | `crates/api/src/operator_arguments.rs`; what one feature's command reads stays in its `operator.rs` |
| A schema change | A new file in `backend/migrations/` ([ADR 0007](docs/adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)) |
| A row of a list maintainers define, such as a **Category** | A new migration too, never the seed or a command; [`docs/maintainers.md`](docs/maintainers.md#adding-or-renaming-a-category) says how, and what else a rename rewrites |
| A backend test of an entity or a use case | The entity's or the use case's own file |
| Something several test files of `api` need, or SQL that writes a table in any one of them | The shared test module, `crates/api/tests/common/`, in the file of its feature. SQL that writes a table lives there behind a named helper, even when one file needs it: the helper calls the adapter production stores the row with, and runs SQL only for what no adapter does, or for a test whose subject is a rule the schema holds. A request builder, an HTTP read or a named scenario moves there when two files share it. The only exemption is the schema tests, `crates/api/tests/schema.rs`, whose subject is the SQL |
| A backend test of an endpoint, a query or a schema rule of a feature | `crates/api/tests/<feature>.rs` |
| A call to the API from the frontend | A named function in `frontend/lib/api/<feature>.ts` |
| A frontend helper with no UI | `frontend/lib/` |
| A page, layout or error boundary | `frontend/app/<route>/` |
| A page's own Open Graph fields | Its `generateMetadata`, spreading `siteOpenGraph()` of `frontend/lib/open-graph.ts` first: a page's `openGraph` replaces the layout's, so without it the link previews with no image |
| A page that renders for a logged-in **Member** | It asks who is logged in with `currentMemberWithCurrentConsent()` of `frontend/lib/consent.ts`, not `currentMember()`, so a **Member** whose consent is to an older **Privacy notice** is sent to the re-consent page. Only that page, the Privacy notice, the leave confirmation and the removal confirmation of a **Problem**, a **Solution** or a **Comment**, and the list of the **Member's** own **Comments**, `/perfil/comentarios`, show to such a Member, and `requireCurrentConsentUnlessTheirs()` also lets them read their own **Public page** and the page of a **Problem** or a **Solution** they posted, the way from the leave confirmation to "Eliminar", and the home page lets them read the notice that a removal worked (`?aviso=problema-eliminado` or `?aviso=solucion-eliminada`), its only other path still sending them to re-consent; the header, and a page that sends every logged-in Member elsewhere, as the login pages do, still ask `currentMember()` |
| A component only one route's files import (the root route's are `app/layout.tsx`, `app/page.tsx` and the error boundaries) | `frontend/app/<route>/_components/` |
| A component the files of several routes import | `frontend/components/` |
| User-facing copy | `frontend/messages/es.json`, in Spanish; the email that carries a **Login code** is written by the adapter that sends it (`login_email.rs`) |

After changing a query, a route or a migration, run `just gen` and commit what it rewrites.

## The rules and what holds them

`just check` holds every rule a machine can check.
Never silence a check to get past it: move the code to where it belongs.

| Rule | Held by |
|---|---|
| The `domain` crate depends on no framework | `[[bans.deny]]` in `backend/deny.toml`: each framework crate it lists (`axum`, `sqlx`, `serde`, `utoipa`, `tower`, `tokio` and their siblings) may only be depended on by the crates its `wrappers` names, never by `domain` |
| The `domain` crate never imports from `api` | The crate graph: `domain` does not depend on `api`, so the compiler refuses it |
| `infrastructure` cannot name a DTO | The compiler: `http/responses` is a private module of the feature's `http` |
| `infrastructure`, and an adapter piece several features share, import nothing from `http`, the feature's or the shared one, and derive no `serde` or `utoipa` trait | Review |
| `http` uses `infrastructure` only to call its queries and adapters, and to map with `From` | Review |
| A feature imports from another feature only what its `mod.rs` re-exports, never its layers | Review |
| Inside the `domain` crate, entities import nothing from `application` | Review |
| Functions stay short, with one level of abstraction | Clippy's `too_many_lines` and `cognitive_complexity` at their default thresholds, in the workspace lints |
| No `unwrap`, `expect`, `todo!`, `unimplemented!`, `dbg!` or printing; no `unsafe` | The workspace lints in `backend/Cargo.toml`, with clippy at `-D warnings`; test code opts out of `unwrap` and `expect` with an `allow` at the top of the file or the test module |
| No test file of `api` writes a table with SQL outside `crates/api/tests/common/`, but the schema tests | `backend/scripts/write-sql-check.sh`, which `just check-backend` runs, against `backend/scripts/write-sql-allowlist.txt`, which names `schema.rs` alone |
| The tests run on production's database locale | `crates/server/src/bin/check-database-locale.rs`, which `just check-backend` runs before them, locally and in CI |
| The API contract is what the code generates | `crates/api/tests/openapi.rs` against `backend/openapi.json`, and `pnpm check:api` against `frontend/lib/api-types.ts` |
| A page has an entry for each outcome code of its set and no other | TypeScript: the page's map is written `satisfies OutcomeCopy<...>` against the generated type |
| No outcome code is stated twice within one page's set | `crates/api/tests/openapi.rs`, which finds the sets by the names `*PageError` and `*PageNotice` |
| No source file of `api` writes `error=` or `aviso=` by hand but the redirect helper, `http/redirect.rs`, outside comments and `#[cfg(test)]` items | `backend/scripts/outcome-code-check.sh`, which `just check-backend` runs, with no allowlist |
| Only `frontend/lib/api/` imports the raw client | ESLint `no-restricted-imports` in `frontend/eslint.config.mjs` |
| `frontend/components/` never imports from `app/` | ESLint `no-restricted-imports` |
| No bare `fetch` in the frontend | ESLint `no-restricted-globals` and `no-restricted-properties` |
| No Server Functions or extra Route Handlers | ESLint `no-restricted-syntax` and `pnpm check:render-only` |

The bans in `deny.toml` are a list, not an allowlist: a framework crate missing from it (`hyper`, `sqlx-core`) is caught in review and then added.
The check on the tests' SQL sees `INSERT INTO`, `UPDATE ` and `DELETE FROM` in capitals, each on one line; a statement written any other way is caught in review.
The check on outcome codes sees the two words with their `=`; an address that puts a parameter's name together from parts, `{name}={code}`, or code after a string that holds a space and then `/*` or `//`, which it takes for a comment, is caught in review.
ESLint's import rule sees static imports by path; a dynamic `import()` of the raw client, or an API module re-exporting it, is caught in review.

## Clean Code

- **Names reveal intent and use the glossary.**
  A **Problem** is a `Problem`, never an `Item` or a `Request`; a function is named for what it answers (`listProblems`, `count`), not for how.
  If a name needs a comment to explain it, rename it.
- **One level of abstraction per function.**
  A handler reads as its steps (parse, call, map) and leaves the SQL and the JSON to the functions it calls.
  A function that mixes levels is split before it grows.
- **No flag arguments.**
  A `bool` that selects between two behaviours is two functions with two names.
- **Errors are types.**
  Each rule set has a `thiserror` enum (`ProblemError`), a fallible function returns `Result`, and a caller matches on variants, never on message text.
  Nothing panics in production code.
- **Comments say why, never what.**
  Keep the comment that records a decision, a constraint or a trap (`// Aliased because the macros need a valid column name`).
  Delete the comment that repeats the code; improve the name instead.
- **Public items carry a doc comment** saying what the item is in the domain's words, and what a function's errors mean.
  The `domain` crate does this throughout; some older items in `api` do not yet, so add the comment when you touch one.
- **Tests are specifications.**
  A test's name is a sentence about behaviour (`a_problem_whose_title_is_only_whitespace_is_rejected`), it tests through the public interface, and it reads as arrange, act, assert.

## Testing

| Layer | How it is tested | Where |
|---|---|---|
| `domain` | Pure unit tests through the constructors and accessors: no database, no async | The entity's own file, in `#[cfg(test)] mod tests` |
| `application` | Unit tests of each use case against a handwritten in-memory fake of its port, with the time passed in; no mocking crate, and `pollster::block_on` instead of an async runtime | The use case's own file in `crates/domain`; the fakes are in the feature's `application/fakes.rs` |
| `infrastructure` and `http` | The router driven in process against a freshly migrated Postgres per test (`#[sqlx::test(migrator = "api::MIGRATOR")]`), asserting on the HTTP response, and on the database itself where the schema holds the rule. A test that needs a logged-in **Member** takes the cookie from `common::logged_in_member`, and one that needs a **Pending login** from `common::pending_login`; it reads a **Login code**, or an email to the **Operator**, from `common::Site`'s `Recording` sender, never from a log, and moves time with the functions of `common/time.rs`, which rewrite a row's timestamps, never by sleeping. What else it arranges comes from the helpers of `common/` too, never from SQL of its own that writes | `crates/api/tests/<feature>.rs`; asking for a **Login code** is in `tests/login.rs`, logging in with one in `tests/login_code.rs`, landing where a login on the way somewhere was going in `tests/login_destination.rs`, becoming a **Member** in `tests/become_member.rs`, accepting a changed **Privacy notice** in `tests/consent.rs`, leaving the site in `tests/leave.rs`, what that does to **Solutions** and to who said what they address in `tests/leaving_solutions.rs`, and to **Comments**, with the box that removes them and without, in `tests/leaving_comments.rs`, sending, listing and cleaning up **Reports** in `tests/reports.rs`, sending one about a **Solution**, the caps both kinds share and what `backend report list` says of each in `tests/reporting_solutions.rs`, sending one about a **Comment** in `tests/reporting_comments.rs`, proposing a **Solution** for a **Problem**, with the checks of **Repositories** and their cleanup, in `tests/proposing.rs`, posting it, its caps, and the reads of one **Solution** and of a **Problem's** in `tests/posting_solutions.rs`, both steps when they start from the **Repository** and the reads its pages ask in `tests/standalone_solutions.rs`, posting one with the new **Problem** it addresses, both or neither, in `tests/posting_with_a_new_problem.rs`, its poster editing one in `tests/editing_solutions.rs`, its own **Categories** and **Tags**, on both routes, an edit and a removal, the words they add to search, and the cap on new **Tags** both kinds share in `tests/filing_solutions.rs`, removing one, what a **Problem's** removal does to its **Solutions**, the count each kind's read gives of the other, and that the cleanup of one kind's records leaves the other's alone in `tests/removing_solutions.rs`, the commands that hide a **Post** of either kind and show it again, one suite run for each, in `tests/hiding_posts.rs`, what a hide does to a **Solution's** page and lists, and what one of either kind does to the other's page in `tests/hiding_solutions.rs`, what the sitemap lists from the **Solutions** in `tests/solutions_sitemap.rs`, the list of every **Solution**, narrowed by a **Category**, a **Tag** or both, ordered by **Votes**, and the sitemap's **Categories** for it in `tests/listing_solutions.rs`, what the card of each kind says of the other, the **Problem** a **Solution's** names and the counts of both, in `tests/pairing_on_cards.rs`, how many **Comments** it says its **Post** has, as the thread counts them, in `tests/comments_on_cards.rs`, saying that one addresses another **Problem**, its cap and log, and undoing it in `tests/addressing.rs`, saying it on the **Solution's** page, and what the read tells the block there, in `tests/addressing_another.rs`, what a hide does to a **Problem's** page, its lists and its **Tags**, and what the schema holds of one, in `tests/hiding.rs`, posting one in `tests/posting.rs`, filing it under **Categories** and the list of them in `tests/categories.rs`, tagging it, and a **Tag's** row going with the last **Problem** that carried it, in `tests/tags.rs`, the cap on new **Tags**, their log and the cleanup's steps for them in `tests/tag_cap.rs`, the list narrowed by a **Category** and a **Tag**, the popular **Tags** and the sitemap's **Categories** in `tests/narrowed_list.rs`, refusing, allowing and merging a **Tag** with the `backend tag` commands, on **Problems** and **Solutions**, the forms honouring them, and a **Tag** only a **Solution** carries in the cleanup and the popular **Tags**, in `tests/tag_commands.rs`, editing one, its **Categories** and **Tags** included, in `tests/editing.rs`, adding an **Image** to one, where each outcome lands, what the store then holds and what the read shows, in `tests/images.rs`, deleting one, a maintainer erasing one with `backend image remove`, and a **Problem's** removal erasing its **Images**, in `tests/image_deleting.rs`, the same for a **Solution's** **Images**, from adding one to its removal, `backend image remove` included, with the caps both kinds share, in `tests/solution_images.rs`, the hourly cleanup deleting the objects no row points at and pruning the upload log in `tests/image_cleanup.rs`, setting and removing an **Avatar**, its address, its caps, the reads that carry it, leaving the site erasing it and a maintainer removing it with `backend member remove-avatar`, in `tests/avatar.rs`, removing one, by its poster or with `backend problem remove`, and what a **Removed** one still counts toward in `tests/removing.rs`, listing the removals and applying them again after a restore in `tests/removals_after_a_restore.rs`, the same for a **Solution**, removing one with `backend solution remove` and deleting the statement that one addresses a **Problem** with `backend solution stop-addressing` in `tests/solution_commands.rs`, dropping the rows whose picture is missing after a restore with `backend image reconcile` in `tests/image_reconcile.rs`, the dev seed's sample pictures, what the reads and addresses then answer and seeding them again, in `tests/seed_pictures.rs`, its sample **Solutions** in every state, their **Repositories** held to the sample adapter's, the second page of their list, the **Categories**, **Tags** and **Votes** they carry, the one posted together with a **Problem** and the words its comments name for the search checks in `tests/seed_solutions.rs`, its threads of **Comments** in every state, read from the rows, the **Votes** on them, read through the thread, and seeding them again, in `tests/seed_comments.rs`, reading a page of a **Post's** thread in `tests/thread.rs`, reading one **Comment** by its number in `tests/one_comment.rs`, writing a **Comment** and a **Reply** by the use case in `tests/commenting.rs`, by the forms, with where each answer leads, in `tests/comment_forms.rs`, editing one in `tests/editing_comments.rs`, removing one from the thread, with where each answer leads, in `tests/removing_comments_from_the_thread.rs`, the private list of a **Member's** own and the removal that returns to it in `tests/own_comments.rs`, the caps on it, the repeat and the state of its form in `tests/commenting_limits.rs`, hiding one with the command and showing it again, alone and with its **Replies**, in `tests/hiding_comments.rs`, removing one, by the use case and by the maintainer's command, in `tests/removing_comments.rs`, what removing a **Post** does to those under it in `tests/removing_posts_with_comments.rs`, listing the removals of **Comments** and applying them again after a restore, alone and with the other three lists, and the cleanup of their records in `tests/comment_removals_after_a_restore.rs`, **Posted by** and whether the reader posted it in `tests/posted_by.rs`, the **Public page's** read in `tests/public_page.rs`, its second list, of the **Solutions** a **Member** posted, and the counts of them in `tests/public_page_solutions.rs`, searching **Problems** by keyword, by their **Tags** and the names of their **Categories** too, and no longer by a refused or merged-away **Tag**, the similar **Problems** a search that matches nothing answers, and the dev seed's words for every state of search, in `tests/search.rs`, the sample of titles and typos that fixes the threshold of similar **Problems** in `tests/similar_problems.rs`, searching **Solutions** by name, **Repository** path, **Category**, **Tag** and description, the count of exact matches and the similar ones in `tests/search_solutions.rs`, that threshold checked against the dev seed's names in `tests/similar_solutions.rs`, casting and withdrawing a **Vote**, the count of **Votes** in the reads, the list ordered by them and removing a **Blocked** **Member's** **Votes** in `tests/votes.rs`, casting and withdrawing one on a **Solution** and what its reads say of them, with the order they put a **Problem's** **Solutions** in, in `tests/solution_votes.rs`, casting and withdrawing one on a **Comment**, by the use cases and at the same moment as a removal or a hide, in `tests/comment_votes.rs`, and by the two forms of its pill, with where each answer leads, in `tests/voting_on_comments.rs`, the counts a thread gives of them and the orders it reads in in `tests/thread.rs`, blocking a **Member** in `tests/blocking.rs`, what a **Blocked** one may do with **Solutions** and hiding theirs with the block in `tests/blocking_solutions.rs`, hiding their **Comments** with it in `tests/blocking_comments.rs`, and the block list, leaving **Blocked** and coming back, in `tests/block_list.rs` |
| The API contract | The committed `backend/openapi.json` equals what the code generates and serves | `crates/api/tests/openapi.rs` |
| The schema and the process | Migrations, and that the release before one still works on the schema it leaves, its statements copied into the test, those that show, hide and remove a **Comment** among them; the dev seed's **Categories** and **Tags** and the searched words of its sample **Problems** and **Solutions** rebuilt from the tables, the statement `docs/maintainers.md` gives for renaming a **Category**, logging, health probes and the CSRF check; what a **Vote**, the removal of a **Blocked** **Member's** **Votes**, `backend member block`, an edit, an upload of an **Image** or of an **Avatar**, a deletion of one with a store that fails, the cleanup of pictures, a post with **Categories** and **Tags**, a **Member's** removal of a **Problem**, `hide` and `unhide` of either kind, `backend problem remove`, the other `backend solution` commands, the `backend comment` commands, `backend image remove`, `backend member remove-avatar`, `backend image reconcile`, the `backend tag` commands, a search, a check of a **Repository**, a post, an edit and a removal of a **Solution**, a check and a post that start from its **Repository**, a post with a new **Problem**, saying that one addresses a **Problem** and undoing it, writing a **Comment**, editing one, removing one and sending a **Report** about one leave in the logs, each captured with `capture_logs()` in a binary of its own, for the reason `common/logging.rs` gives | `crates/api/tests/schema.rs`, `logging.rs`, `comment_logging.rs`, `hiding_comments_logging.rs`, `remove_comment_command_logging.rs`, `leaving_comments_logging.rs`, `reporting_comments_logging.rs`, `vote_logging.rs`, `solution_vote_logging.rs`, `comment_vote_logging.rs`, `comment_vote_form_logging.rs`, `remove_votes_logging.rs`, `blocking_logging.rs`, `edit_logging.rs`, `image_logging.rs`, `avatar_logging.rs`, `image_delete_logging.rs`, `image_cleanup_logging.rs`, `removal_logging.rs`, `remove_command_logging.rs`, `hiding_logging.rs`, `remove_solution_command_logging.rs`, `tag_command_logging.rs`, `picture_command_logging.rs`, `reconcile_command_logging.rs`, `search_logging.rs`, `search_solutions_logging.rs`, `tag_logging.rs`, `proposing_logging.rs`, `solution_logging.rs`, `standalone_solution_logging.rs`, `posting_with_a_new_problem_logging.rs`, `health.rs`, `csrf.rs` |
| The email to the **Operator** | What `backend operator email-test` runs, called with the `Recording` sender, with no router and no database; the SES sender's own unit tests send it to a stand-in for SES on loopback | `crates/api/tests/operator_email.rs` |
| The `backend` binary | The binary run as a process, asserting on its exit status and its log: what `serve` refuses to start with, the image store, each of the bucket's variables and an unknown `REPOSITORY_HOSTS` among it, which adapter for the hosts of **Repositories** it selects, and what `operator email-test` does with the `log` sender or without an address, that `report list` refuses a date it cannot read, that `problem hide`, `problem unhide` and `problem remove` refuse a number or a reason they cannot read, that `problem remove` refuses to run without a reason and `problem removals` a date it cannot read, that an unknown `problem` subcommand prints the usage line, that the `solution` commands refuse a number, a reason or a date they cannot read and an unknown `solution` subcommand prints the usage line, that `comment hide`, `comment unhide` and `comment remove` refuse a number, a reason or an option they cannot read, `comment removals` a date and `comment reapply-removals` any other list, and an unknown `comment` subcommand prints the usage line, that `member block` refuses a reason, a date or an option, and `login unblock` an address, it cannot read, that an unknown `member` subcommand prints the usage line, which names `member remove-votes`, that `member leave` refuses an option it does not know, removes the **Member's** **Comments** when asked and `member departures` says of which leave, that `member remove-votes`, on a database holding the dev seed, removes a **Member's** **Votes** on **Problems**, on **Solutions** and on **Comments** and logs how many on each, and that `image remove` refuses a key it cannot read, and it and `member remove-avatar` run without one or without a **Username** print the usage line, as `image reconcile` does given any argument, and that `tag refuse`, `tag allow` and `tag merge` refuse a word that cannot be a **Tag** and print the usage line missing an argument | `crates/server/tests/serve.rs` |
| The database locale check | Unit tests of what it accepts and what its refusal says, on rows written by hand | The binary's own file, `crates/server/src/bin/check-database-locale.rs` |
| An adapter that calls another service | The SES sender against a stand-in for SES on loopback, and its signature against AWS's published examples; the bucket store against a stand-in for the bucket on loopback, its signature against an independent implementation's; the live adapter for the hosts of **Repositories** against a stand-in for them on loopback, which plays back the answers recorded in `crates/api/tests/hosts/` | The adapter's own file (`members/infrastructure/ses.rs`, `images/infrastructure/bucket_store.rs`, `solutions/infrastructure/live_hosts.rs`, the shared `sigv4.rs`) |
| The cleaner | The real files in `crates/api/tests/pictures/` handed to `JpegCleaner` through the `Cleaner` port, asserting on the decoded JPEGs it answers: their sizes, their pixels, and that they hold no EXIF segment; the line files wait in has its own unit tests | `crates/api/tests/cleaning.rs`, `images/infrastructure/decode_queue.rs` |
| The store pictures are kept in | One set of tests run against the memory store and the directory store, through the `ObjectStore` port, so that what the router tests' memory store promises is true of the local stack's directory; and the directory store's refusal of a key that would leave its directory. One more test, ignored, puts, gets, lists and deletes in the real bucket; a maintainer runs it by hand as its comment says, and no check runs it | `crates/api/tests/image_store.rs` |
| `frontend` | No test runner yet: the generated types make contract drift a type error, and ESLint, `tsc` and `next build` run in `just check` | - |
| The running site | `just e2e` presses the forms of the production image as a browser would, with bash and `curl`, against the stack `just prod-local --seed` started: it reads a form's `action` and fields out of the rendered page, posts exactly those with the site's `Origin`, follows the `303` and checks what the page it names shows. The posting form is read for its twelve **Categories** in order and its popular **Tags**, refused with no box ticked and back empty, then posts the run's **Problem** under two **Categories** with **Tags**, which its read then holds, its page links in order, its card on the list and its row in `/buscar` link on the meta line, and its **Public page** card leaves out; a seeded **Problem** with neither shows no such line, and one with **Categories** only links those, a **Tag** with an accent percent-encoded. Narrowing: the row of **Categories** on `/problemas` keeps the order and drops the page; following a **Category's** link shows the run's **Problem** under its name and not a seeded one of another **Category**, indexable, canonical to itself and in the sitemap; following the run's **Tag** from its page shows it alone, `noindex`, with "Quitar", in any spelling; a **Category** and a **Tag** combine by Votes; an empty **Category** shows its sentence; `/problemas` bare is the whole list, indexed and in the sitemap once, as `/` is, and each address the list had at `/` redirects to it; an unknown **Category** and a **Tag** no visible **Problem** carries are the `404` page. **Comments**: the seed's threads are read in their place on a **Problem** and a **Solution**, each **Comment** for its **Member**, its **Avatar** or letter, its label, its dates and its links; the second page is followed from its link, a page past the last leads to it, a **Comment's** address leads to its page, or to the right **Post**, or is the `404` page, both orders are read from the links at the head of a **Problem's** and a **Solution's** thread, the page links and the dates keeping theirs, a removed one and a **Hidden** one leave their line in its place, one is hidden for a moment with `backend comment hide`, `vecina` reads her own **Hidden** ones marked "Oculto", in the thread and on the list of all of hers, each that anyone may see offers "Reportar" and the others do not, the edit page of one is its own **Member's**, with a sentence in place of the form of a **Hidden** one, the page that confirms removing one is its own **Member's** too, a **Hidden** one included, and says how many **Replies** stay and, once some are stored with `psql`, how many **Votes** go, the page that reports one is opened by a **Member** and is the `404` page for one that takes no **Report**, nobody logged in reports one, refused with no reason first and with what was typed kept, and a **Post** with no **Comments** shows its thread empty. Nobody logged in finds "Entra para comentar" in place of the form and "Responder" as a link, but the sentence under a **Comment** with 100 **Replies**, and two people log in from them, each becoming a **Member** from a **Problem** and logging in again from a **Solution**, to land on the form, or on the **Comment** on its page of the thread. Logged out, the pill of each **Comment** and **Reply** of the seed's threads is a link to log in with its count, one of the two people logs in from that of a **Reply** and lands at it with nothing cast, and the line in the place of a **Hidden** or removed one, a **Hidden** one to its own **Member** and a thread under a **Hidden** **Solution** have none; the run's **Member** casts a **Vote** on a **Comment** and on a **Reply** and withdraws each, one of them moving its **Comment** to another page of its thread, and from a thread read newest first, which each comes back to, as a **Comment**, a **Reply** and the refusal of each do, finds the pills still there where the forms are closed, and, once **Blocked**, reads once at the head of the thread that theirs was not counted. The run's **Member** writes a **Comment**, a **Reply** and a **Reply** to a **Reply** on the run's **Problem**, each refused first with its text kept and its form open, edits the first two from the page "Editar" leads to, refused first too, one saved unchanged showing no "editado", removes one under a **Solution** from the page "Eliminar" leads to, whose **Reply** stays under its line until it is removed too, removes two more once **Blocked** and on an older consent, one from the list of their own under somebody else's **Hidden** **Solution**, returning to that list from both, and then accepts the **Privacy notice** in force, refused first with the box unticked, and is asked no more, answers one that is gone, and reads what stands in the place of the forms at the first day's limit, under a **Comment** with 100 **Replies**, once **Blocked** and once the **Problem** is **Hidden**, and, on an older consent, under the **Problem** and the **Solution** they posted, until they accept the notice. It logs in a fresh **Member** through `/entrar` each run, a second one to see a **Problem** it did not post, two who only log in from a thread, and the seed's `vecina` and `tendera`, each with a **Login code** read from the `prod` container's log, so it cannot run against production, the first of them after the login, code and **Username** pages are read with an `error` they do not know, which shows one generic line at their top, and a code and a **Username** are refused, as the re-consent page is read later; the pill's checks read the seed's sample **Problems**, the login goes through the pill of the seed's most voted **Problem's** page and lands back on it, the poster edits the run's **Problem** from its page, its title and then one of its **Categories**, the form opening with them ticked and its **Tags** in the field, reads its edit page and `/publicar` with an `error` they do not know, a posting cap on the edit page, which show the same generic line, then adds its **Images** from the form its page links to, a text file and a file over 8 MB refused first, until it holds three, then deletes the third from its confirmation page, reads `/perfil` with an unknown `error`, which shows one generic line at its top, and an unknown `aviso`, which shows nothing, sets an **Avatar** from it with a text file refused first, which the **Public page** then shows, changes it, removes it and sets it again, the third of the day, so `/perfil` says the daily cap, the **Username** on its card leads to the poster's **Public page**, which the second **Member** and nobody read too, the **Blocked** case blocks that **Member** near the end with `backend member block`, who still removes their **Avatar** from `/perfil`, and, once the second **Member** has cast the **Vote** the confirmation page counts, from the card on the **Public page**, the last checks hide the run's **Problem** with `backend problem hide`, and its poster searches for it before and after, both commands run in the `prod` container, read the **Public page** as its own **Member** and as the second **Member**, and its poster removes it from its confirmation page, its consent moved back to an older **Privacy notice** with `psql` in the `prod-db` container, so the home page and the list must send it to re-consent before the removal and the home page show it the removal's notice after; a **Member** of the run with two **Comments** leaves the site with the box that removes them ticked, which was not there before they had any; `/perfil` and the leave confirmation are read for the counts of the run's **Problem**, shown, **Hidden** and removed, and of its **Solution**, each a link, and as the second **Member**, who posted nothing. The **Privacy notice** and the **Posting rules** are read logged out, for what they say of **Comments** and, the first, of what has not arrived yet. The **Public page's** list of **Solutions** is read from the seed's, logged out and as `vecina`, whose **Hidden** one only she finds there, marked "Oculto", and from the run's poster's, who reaches it on an older consent; the sentence of each empty list is read in the second person and in the third. The home page is read logged out for its two sections, each with the first six cards of its list by **Votes**, its link and its post button; a **Member** votes and withdraws on the first card of each and lands back at it, as on a later page and a narrowed list of `/problemas`, and the **Blocked** **Member** is refused there. **Solutions**: the seed's **Problem** 1 lists its three in order, each row read for its licence, its outside links' `rel`, **Where to use it** and who posted it, and 5 says nobody proposed one; the second **Member** logs in through the block "Proponer una Solución" and lands back on it, is refused there with the sentence of each sample **Repository** that cannot be proposed, is sent to the second step with a new one, reads a **Problem's** page with an unknown `error`, which shows one generic line at its top, and with an unknown `aviso` or a block that is not theirs, which show nothing, and at the end spends the day's 20 checks, so the limit takes the field's place; the **Blocked** **Member** reads the block's sentence there, and at `/publicar/solucion`, which `tendera` reaches by logging in from "Publicar una Solución" on the list, and where the second **Member** is refused with the same sentences, is led to the page of a sample **Solution** by its **Repository** and to the form by a new one, which `tendera` fills in, searching the **Problems** in it and choosing one, whose **Categories** and **Tags** fill in the fields until `tendera` changes them, sent back to the first step once the check lapsed, and to the form with what was typed when none is picked, when the one picked is **Hidden** since, with no name and for each rule of the **Categories** and the **Tags**, no **Category** ticked included, until the **Solution** is posted for the one picked and removed again, then opens and closes the fields of a new **Problem** with everything typed kept, two descriptions of 5,000 characters too, is refused with a blank title, no description, a **Problem** `tendera` already posted, which is taken in its place, for every refusal of one in a request that does not say which part of the form it shows, and at a limit on **Problems**, and posts a **Solution** with a new **Problem**, both removed again, and reads the limit of checks, as the poster reads the posting cap just after posting; and the **Hidden** **Problem** shows its poster no block. A **Solution's** page is read from the seed's, and from the one the run posts: its facts, its **Problems** with their counts of **Votes** or that they are gone, its metadata, the redirect of an outdated slug and its line of links, which offers its poster alone the edit and the removal; its line of **Categories** and **Tags**, as on its card, which the sample **Solution** under none leaves out; its poster edits the run's, refused with no name and with no **Category** first and with its **Category** and **Tag** changed, adds its **Images** from the form its page links to, once the day's uploads to its **Problem** are forgotten with `psql` in the `prod-db` container, a text file and a file over 8 MB refused first, until it holds three, which nobody else is offered to add or delete and which, **Hidden** with `backend solution hide`, its poster still sees with no way to add, then deletes the third from its confirmation page, and removes it near the end, **Blocked** and on an older consent, which takes it off its **Problem**; nobody else opens either page; nobody logged in reports the run's **Problem** and its **Solution**, refused with no reason first; the confirmations that count two **Problems**, or **Votes** and **Solutions**, are read as `vecina`; the **Hidden** sample answers `404` until its poster, the seed's `vecina`, logs in on the way to it; and the sitemap lists every other. The **Votes** on **Solutions** are cast and withdrawn from both orders of `/soluciones`, a list narrowed by a **Category** and a **Tag**, a later page, a search and the **Solution's** own page, each coming back where it was pressed, one **Solution** under no **Category** among them; the **Blocked** **Member's** is refused on a list and on the page; and the seed's `ciclista` logs in through the pill of a card. Logged out, the header is read on the lists of **Problems** and **Solutions**, narrowed and paged, and on other pages, for its links and form in order, the site's name absent from it and the list being read alone marked `aria-current="page"`, and each of those pages for the site's name in its title and its footer; logged out, both lists offer "Publicar un Problema" and "Publicar una Solución" in their own header and the site header does not; logged in, the header is read for the Member menu after the search box and nothing outside it: its control, named with the **Username** and drawn as the letter circle, then as the **Avatar** the run sets and again as the letter once it is removed, the second **Member** seeing their own letter and not the poster's **Avatar**, and the same menu for the **Blocked** **Member** on an older consent; its entries in order, the **Username**, "Publicar un Problema", "Publicar una Solución", "Mi perfil", "Mi página pública", a rule and the log-out form, which the run's last check presses, landing on `/` with "Entrar". The cards of both kinds are read from the seed's on the lists, in `/buscar` and on `vecina`'s **Public page**: a **Solution's** names its first **Problem**, alone or with "y N más", or has no such line, and a **Problem's** counts its **Solutions**, a **Hidden** one left out; the cards of both kinds, on the home page too, count the **Comments** of the thread, fewer while one is **Hidden**, and one more once the run writes a **Comment**; for the first two the run stores with `psql` that the **Solution** 2 addresses a third **Problem** and hides the **Problem** 1 and the **Solution** 3 for a moment. No **Avatar** shows outside the site header on the lists, the page of a **Problem** with no **Comments** or `/buscar`. `/soluciones` is opened logged out from the header's link: the seed's **Solutions** newest first on two pages, the row of the **Categories** that hold one keeping its links within `/soluciones`, a **Category's** list indexed, canonical to itself and in the sitemap, an empty one's sentence, `noindex`, a **Category** and a **Tag** followed from a card to exactly the **Solutions** each narrows to, a **Tag's** list `noindex` with "Quitar", in any spelling, both combined, and the `404` of an unknown slug, of a **Tag** no visible **Solution** carries and of a page past the last; the run's **Solution** leads it, logged in, and is found under its own **Category**, and a **Solution's** page leads back with "← Soluciones". Before any **Member** logs in, it presses the header's search box, a `GET` form, and reads `/buscar` with results, similar **Problems**, a fruitless search, no words and two pages, then both kinds: a word both hold, opening on the **Problems** with `tipo=soluciones` showing the **Solutions'** cards, a word only **Solutions** hold, opening on them with the **Problems'** side empty, linking to them and inviting to post, a word only **Problems** hold, whose **Solutions'** side links back with no invitation, a **Solution** found by its description and its **Repository's** name, similar **Solutions** for a mistyped name, and two pages of **Solutions** whose links keep the words and the `tipo`, on the words the seed's comments name, then reads the `prod` container's log for those words; the **Solution** the run posts is searched for by a word of its name. The standing rule: a change that adds a form the browser posts adds at least one check to `just e2e` that presses it from the rendered page and follows the `303`. Not in `just check`; CI runs it in the `e2e` job | `e2e/run.sh`, the checks; `e2e/lib.sh`, the helpers (log in at an address, a fresh **Member** included, set a session aside, keep one to browse as later, read a form, tick or untick a box among those sharing a name, pick a radio button, attach a file, `POST` urlencoded or multipart or `GET`, narrow the page to one part such as a card, fill and press it, follow the `303`) |

A sqlx adapter is not unit-tested behind mocks: a query is only right against the real schema, so it is tested through the endpoint that uses it, or, for the rows it leaves and two writes at once, as removing a **Comment** as its **Member**, through its use case.

## The read path

The Problems list is the reference, in `crates/api/src/problems/`:

1. `http/routes.rs`: the `list` handler parses the query string into a `PageRequest`, a `ListOrderParams`, `newest` (the default) or `votes`, and a `ListNarrowingParams`, a **Category's** slug and a **Tag** in any spelling, and calls the read queries with `page.limit()`, `page.offset()`, the order, the `ListNarrowing` and the `CurrentMember` if there is one.
   A narrowing is looked up first, by `Narrowed::look_up` of `http/narrowed.rs`, which the list of **Solutions** calls too, and one that names nothing a person can see answers `404`; the **Tag** is cleaned and folded by `domain::problems::Tag`, since SQL never folds one.
2. `infrastructure/queries.rs`: `list` and `count` run compile-checked SQL; `list` fills `ProblemReadModel`, a plain struct with no `serde` or `utoipa` derive, and `count` answers a number.
   Each **Problem's** `votes` is a count of the rows of `votes`, a **Blocked** **Member's** included, with no counter column, and `votedByMe` says whether the reader holds one; ordered by **Votes**, equal counts go newest first.
3. `http/responses.rs`: `ProblemSummaryResponse` is built from a `ProblemReadModel` and the **Problem's** counts in `ProblemCounts`: of **Solutions**, read by the Solutions feature's `count_of_each_problem`, and of **Comments**, by the Comments feature's `count_of_each_post`, each in one query for the page, and `ProblemListItemResponse::each` adds each **Problem's** **Categories**, read by `categories_of` the same way; the read of one **Problem** builds `ProblemResponse` with `ProblemResponse::new`, from its read model and its **Images**.
   It is named `Problem` in the contract (`#[schema(as = Problem)]`) and `ProblemResponse` in Rust, so it cannot be confused with the entity.
   The list answers `ProblemListItemResponse` instead (`ProblemListItem` in the contract): the same **Problem** with its excerpt and without its description, which only the read of one **Problem** returns.
   The slug and the excerpt are rules, so building it calls `domain::text::slug` and `domain::text::excerpt`: with the folding of a **Tag** in step 1, the only places a read of **Problems** touches the `domain` crate.
4. A `sqlx::Error` becomes `AppError::Database` with `?`, which logs the detail and answers a generic 500.

Every read of a **Problem** goes through `visible_problems!` in `queries.rs`, which writes `FROM problems WHERE <visible>` into the query: which **Problems** anyone may see is decided there, and written out again only where the exceptions below say.
Today that is every **Problem** that is not **Hidden**; **Removed** is added there.
Written `visible_problems!(to reader, ...)`, it is what one reader sees, with the **Member** asking bound to `$1`: a **Hidden** **Problem** too when it is **posted by** them, so only `by_number`, the read of one **Problem**, which `read` calls with the `CurrentMember` if there is one, `posted_by_member` with its count, the list of a **Public page**, and `titles_of`, which names the **Posts** a **Member's** own **Comments** are under, show its poster a **Hidden** **Problem**, marked `hidden`, and never why.
The list, its count, the search, its count and its similar **Problems**, and the sitemap use the plain form, and a **Report** calls `by_number` as nobody, so a **Hidden** **Problem** is in none of them, for its poster too.
A **Report** about a **Comment** calls `comment_seen_by` of the Comments feature as nobody too, so a **Hidden** one takes none, from its own **Member** either; only the page it sends the browser back to is worked out for the **Member** asking.
A **Report** about a **Solution** calls the Solutions feature's `by_number` the same way, and the list of every **Solution**, its count, the search of **Solutions**, its count and its similar ones use the plain form too.
A **Solution** is read the same way, through `visible_solutions!` of the Solutions feature, and each kind leaves the other's read while it is **Hidden**, for its poster too: the **Problems** a **Solution** addresses are read as nobody, and so are a **Problem's** **Solutions**, on a page and on a card alike: `addressed_by_each` and `count_of_each_problem` read what the cards of a whole page say of the other kind, each through its own feature's macro.
Five places read `solutions` directly: the Operator's list of **Reports**, as it reads `problems`; the adapter a post of either kind is hidden and shown again through, below; two since a **Hidden** one still holds its **Repository**, the adapter **Solutions** are posted, edited and removed through, which also tells a poster that theirs is **Hidden** and removes it all the same, and `proposed_solution`, which tells the second step of proposing that it is not available; and the adapter of the **Tags**, below.
Five exceptions read `problems` directly: the Operator's list of **Reports** (`reports/infrastructure/queries.rs`), since a **Problem** nobody may see any more still has **Reports** the Operator must read, as a **Comment** does, which that list reads from `comments` directly; the adapter the hide and unhide commands of either kind write through (`problems/infrastructure/post_repository.rs`), since it must find a **Hidden** one; the adapter posting writes through (`problems/infrastructure/problem_repository.rs`), since a **Hidden** one still counts when its **Member** posts it again; the adapter **Solutions** are posted through (`solutions/infrastructure/solution_repository.rs`), which asks whether an existing one addresses the **Problem**, to post one, to withdraw that it does or to delete that statement for a maintainer, locks the **Problem** of a post or of a new statement through `lock_visible_problem`, and judges and stores a new **Problem** posted with a **Solution** through the parts of that adapter's own post; and the adapter a maintainer refuses and merges **Tags** through (`problems/infrastructure/tag_repository.rs`), which locks the posts of both kinds that carry one, **Hidden** ones included.
A **Post's** thread is read only once `by_number` of the feature that owns the **Post** found it for the reader, so that of a **Hidden** one is read by its poster alone; which **Comments** it then shows that reader is decided by `visible_comments!` of the Comments feature, as [ADR 0022](docs/adr/0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md) says, and its pages and its count both go through it, as does the count on a card, read as nobody.
A **Hidden** one is read by its own **Member** alone; to anyone else it is a line in its place while a **Reply** under it is in view for them, as a placeholder is to everyone, and none of its text, name, **Avatar** or dates leaves the database.
Each **Comment** and **Reply** of a page carries its `votes`, a count of the rows of `comment_votes` with no counter column, and `votedByMe`; `votes` is null, and not 0, for a **Hidden** one as its own **Member** reads it and for every one under a **Hidden** **Post**, which the handler tells `thread_page` of, and a line in the place of one has neither field.
What a removal's confirmation says is another count, `storedVotes`, of the **Votes** stored whatever is **Hidden**: `read_own_comment` answers it, and `read_comment` to the **Comment's** own **Member** alone, null to anyone else; the list `read_own_comments` answers does not have it.
A thread reads most voted first, equal counts oldest first, or newest first with `orden=recientes`, and names the order in its answer, by the word the address and the forms of the site carry, so the site hands it back as it came; **Replies** read oldest first in both ([ADR 0029](docs/adr/0029-a-reply-hangs-under-a-comment-and-a-comments-address-redirects-into-its-posts-page.md)).
`places_in_order!` alone says what each order is, by the **Votes** `visible_comments!` counts, so a placeholder and a **Hidden** **Comment** are ordered as having none for every reader; the thread of a **Hidden** **Post**, which its poster reads with no counts, keeps its order.
Either line takes a place on its page, so pages are counted for the reader asking, while the count of **Comments** is the same for everyone and holds no **Hidden** one and no placeholder.
Building its answer calls the `domain` crate twice: `text_pieces` splits each text, and `AnsweredComment::judge` says whether a **Comment** takes one more **Reply**.
One **Comment** is read by its number through `visible_comments!` and that `by_number` too, so it answers `404` (`AppError::NoComment`) whenever its thread would not show that reader its text, and its page counts the places the thread shows them before it, in the default order, as wherever else the browser is led back to one but after a **Vote** and after writing a **Comment** or a **Reply**, refused or not, whose forms carry the order the thread was being read in (`orden`).
A **Member's** own **Comments** are read through `visible_comments!` as that **Member**, all of them, and what is told of the **Post** of each is asked of the feature that owns it, `titles_of`, in one query for each kind through its own macro, so under a **Hidden** one somebody else posted neither its title nor its number is answered; their count in `/api/v1/me` is the total of that list.
The Comments feature reads `problems` and `solutions` directly in six places, none of which shows anything of a **Post**: `single_comment` takes only the number of the **Post** a **Comment** is under, which `by_number` is then asked for, `PgCommentRepository` locks the **Post** a **Comment** is written, edited, removed, hidden or shown again under, a **Hidden** one told apart from one that is not there, `PgCommentVoteRepository` asks whether the **Post** of a **Comment** voted for is **Hidden**, `lock_posts_of` locks those of a **Member** being **Blocked** or leaving, `erase_comments_of` reads the numbers of those a leaving **Member** commented under, for the records, and `lock_members_recorded_with` reads who posted a **Post** about to be **Removed**.
Two writes of the Members feature also touch `problems`, without reading it, inside their own transaction: erasing a **Member** clears the poster of what they posted, of both kinds (`members/infrastructure/member_erasure.rs`), and blocking one with `--hide-posts` hides it, and their **Solutions** in `solutions` with it (`members/infrastructure/member_repository.rs`).
That block hides their **Comments** in the same transaction too, through what the Comments feature re-exports (`comments/infrastructure/by_member.rs`), which first locks the **Posts** they posted or commented under, reading `problems` and `solutions` for nothing else.
The erasure takes the same locks and leaves their **Comments** posted by nobody through that file too, or removes them first through `erase_comments_of` when the **Member** chose so, and removing a **Post** erases those under it through `comments/infrastructure/erasure.rs`, each in the transaction of the feature that owns it.
The **Votes** a **Member** cast on **Comments** go through `by_member.rs` as well, in the erasure and in `PgVoteRepository::remove_every_vote_of` of the Problems feature.
The read of one **Problem**, `read` and `by_number`, answers `404` (`AppError::NoProblem`) for a number no visible **Problem** has and for anything that cannot be one, never `400`.

On the frontend, `lib/api/problems.ts` exports `listProblems()`, which takes the order, the page and what narrows the list, and answers null for the API's `404` only, and the `ProblemListItem` type, and `app/page.tsx` and `app/problemas/page.tsx` call it through `listAt()` of `lib/list-address.ts`, which renders the `404` page for null, and hand the result, the home page its first six by **Votes**, to `components/problem-list.tsx`, whose titles link to each **Problem's** page through `problemPath()`, and whose **Usernames** link to each poster's **Public page** through `publicPagePath()`, and whose pills, `components/vote-pill.tsx`, show each count of **Votes** and whether the **Member** reading holds one.
A failed call throws, so the error page renders rather than an empty list.
`readProblem()` answers null for the API's `404` only, so `problemAt()` of `lib/problem-address.ts`, which `app/problemas/[address]/page.tsx`, its Report form and its edit page call, renders the `404` page for that and the error page for any other failure.
`app/miembros/[username]/page.tsx` reads one page of a **Member's** **Public page** through `readPublicPage()`, which answers null for the API's `404` only, and hands its items to the same cards; whether the notice explains "Oculto" comes from the read's `anyHidden`, which is true only to the **Member** themselves while any of their **Problems** is **Hidden**, whatever page is read.
`app/buscar/page.tsx` reads the first page of both kinds through `searchProblems()`, which reads `GET /api/v1/problems/search`, and `searchSolutions()`, which reads `GET /api/v1/solutions/search`, for the line of counts and the kind to open on, then the page asked of the shown kind, and hands its items, exact matches or similar ones, to the same cards, a **Solution's** to `components/solution-list.tsx`; any failure throws, a search that ran out of time included.
`app/miembros/[username]/soluciones/page.tsx` does the same with their **Solutions** through `readPublicPageSolutions()`, and hands its items to `components/solution-list.tsx`; each of the two reads carries the other list's count.
`app/soluciones/page.tsx` reads the list of every **Solution**, newest first or by **Votes**, whole or narrowed by a **Category**, a **Tag** or both, through `listSolutions()`, which reads `GET /api/v1/solutions` and answers null for the API's `404` only, called through `solutionListOf()` of `lib/solution-list-address.ts`, which renders the `404` page for null and for a page past the last, and hands its items to `components/solution-list.tsx`; `app/page.tsx` shows the first six by **Votes** through `solutionListAt()` of the same module; the **Categories** of its row come from `listSolutionCategories()`, which reads `GET /api/v1/solutions/categories`.
`/perfil` and the leave confirmation count the **Member's** **Problems** through `countOwnProblems()`, the total of the same read asked as its own **Member**, **Hidden** ones included, so the three numbers cannot disagree; any failure throws.
Their **Solutions** they count from the `solutionCount` of `currentMember()`, which the API counts as that page does.
`readSolution()` and `solutionAt()` of `lib/solution-address.ts` do the same for a **Solution's** page, its Report form, its edit page and its removal confirmation.
`problemAt()` and `solutionAt()` are each built by `postAddressResolver()` of `lib/post-address.ts`, where the rules are written once, from how a post of that kind is read and what its path is.
Each is built once, when its module loads, since React's per-request cache belongs to the function built and is what lets a page and its metadata share one read.
`app/sitemap.ts` lists every visible **Problem's** address through `readProblemSitemap()`, which reads `GET /api/v1/problems/sitemap`, and `problemPath()`, every visible **Solution's** through `readSolutionSitemap()`, which reads `GET /api/v1/solutions/sitemap`, and `solutionPath()`, the list of each **Category** that holds a **Problem** through `listPath()`, `/`, `/problemas`, `/soluciones`, and the list of **Solutions** of each **Category** that holds one, from the same read's `categories`, through `solutionListPath()`; a failed read fails the sitemap rather than answering a short one.

## The write path

Logging out is the reference, in `crates/domain/src/members/` and `crates/api/src/members/`.
It shows each step's code at its smallest; posting a **Problem** runs every step from a form, and [is the write to copy](#posting-a-problem-the-write-to-copy) for the next one a **Member** makes.
When the code and this section disagree, fix whichever is wrong in the same pull request.

**1. The entity** enforces the rule.
`Session` (`crates/domain/src/members/session.rs`) knows how long it lasts: `is_live(now)` answers whether it still logs its **Member** in.
An entity has a constructor that applies its rules (`Session::start`, `Problem::new`, which rejects a blank title with `ProblemError::BlankTitle`) and a `from_storage` that rebuilds one without validating, for adapters.

**2. The port** is a native `async fn` trait the use case needs, with an opaque error: the use case must not know what storage is behind it.

```rust
// crates/domain/src/members/application/ports.rs

/// Storage failed. The adapter has already logged why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the repository failed")]
pub struct RepositoryError;

#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait SessionRepository {
    async fn delete(&self, token_hash: SessionTokenHash)
    -> Result<Option<Session>, RepositoryError>;
    // ...
}
```

`rustc`'s `async_fn_in_trait` lint warns about a public trait with an `async fn`, because a caller cannot name the future's `Send` bound.
The use cases are generic, so that bound is resolved at each call site and the concern does not arise: every port carries the `#[expect]` above, with that reason.

**3. The use case** is a function generic over the port, handed the current time, so it knows nothing of cookies, HTTP or the clock.
There is no `async-trait` and no `dyn`.
A use case that can break a domain rule has its own `thiserror` enum wrapping the domain error and the port's; one that can only fail in storage, like this one, answers the port's error.

```rust
// crates/domain/src/members/application/log_out.rs

pub async fn log_out<R: SessionRepository>(
    sessions: &R,
    token_hash: SessionTokenHash,
    now: OffsetDateTime,
) -> Result<Option<MemberId>, RepositoryError> {
    let ended = sessions.delete(token_hash).await?;
    Ok(ended
        .filter(|session| session.is_live(now))
        .map(|session| session.member_id()))
}
```

Its unit tests, in the same file, pass a handwritten fake from `application/fakes.rs`: a struct that keeps the sessions in memory and can be told to fail.
They block on the use case with `pollster::block_on`, since `tokio` is banned from the `domain` crate.

**4. The sqlx adapter** implements the port in `crates/api/src/members/infrastructure/`, maps `sqlx::Error` into `RepositoryError` and logs the detail there.

```rust
impl SessionRepository for PgSessionRepository<'_> {
    async fn delete(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<Session>, RepositoryError> {
        let row = sqlx::query!(
            "DELETE FROM sessions WHERE token_hash = $1
             RETURNING member_id, created_at, last_seen_at",
            token_hash.as_bytes().as_slice(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("end the session"))?;
        Ok(row.map(|row| /* Session::from_storage(...) */))
    }
}
```

**5. The handler** builds the adapter from `AppState`, reads the clock, calls the use case and maps the result to the response.

```rust
async fn log_out(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    if let Some(token) = session_token(&headers) {
        let sessions = PgSessionRepository::new(&state.pool);
        let now = OffsetDateTime::now_utc();
        if let Some(member_id) = application::log_out(&sessions, token.hash(), now).await? {
            tracing::info!(%member_id, "a Member logged out");
        }
    }
    // 303 to `/`, clearing the cookie
}
```

A use case need not be driven by a handler: `members::clean_up`, which the hourly cleanup of `backend serve` calls, drives `delete_ended_sessions` the same way, as `reports::clean_up` drives `forget_old_reports`, `problems::clean_up` drives `forget_old_posters` for the **Problems** and `clean_up_tags`, `solutions::clean_up` drives `forget_old_checks`, `forget_old_statements` and the same `forget_old_posters` for the **Solutions**, `comments::clean_up` drives the Comments feature's use case of that name and `delete_votes_on_placeholders`, and `images::clean_up` drives `clean_up_pictures`, and `members::leave_by_username`, the Operator's command, drives `leave_the_site`, the use case the "Sí, dejar el sitio" button calls, and `members::reapply_leaves`, which the Operator runs after restoring a database backup, drives `reapply_leave` once per departure of its list, as `comments::reapply_comment_removals`, run after the leaves, drives the Comments feature's `reapply_removals` once for its whole list, then `problems::reapply_removals` and `solutions::reapply_solution_removals` the use case of that name of each feature, and `images::reconcile_images`, run last, drives `reconcile_pictures`.
The moderation commands a maintainer runs do the same: `problems::hide_post_by_number` and `problems::unhide_post_by_number` drive `hide_post` and `unhide_post` for a post of either kind, `problems::remove_problem_by_number` drives `remove_problem`, the use case the "Sí, eliminar" button calls, as a maintainer with a reason, `solutions::remove_solution_by_number` drives `remove_solution` as a maintainer, `solutions::stop_addressing` the use case of that name, and `members::block_by_username`, `members::unblock_by_username` and `members::unblock_login_by_email` drive `block_member` (or `block_member_hiding_posts` with `--hide-posts`), `unblock_member` and `unblock_login`.
`members::remove_votes_by_username` drives `remove_votes` of the Problems feature, with `problems::PgVoteRepository` from its surface, since it reads the **Username** as the Members feature does.
A use case may need the ports of two features: `post_problem` and `edit_problem` take a `MemberRepository` beside their `ProblemRepository` and `TagRepository`, and `cast_vote`, `withdraw_vote` and `remove_votes` take a `MemberRepository` beside their `VoteRepository`, or, for a **Vote** on a **Solution**, beside a `SolutionVoteRepository`, or, on a **Comment**, beside a `CommentVoteRepository`, and `check_repository` and `check_standalone_repository` one beside their `RepositoryCheckRepository`, `SolutionRepository` and `RepositoryHosts`, and `post_solution`, `post_solution_with_new_problem` and `say_it_addresses` one beside their `RepositoryCheckRepository` and `SolutionRepository`, `edit_solution` one beside its `SolutionRepository`, and `write_comment` and `edit_comment` one beside their `CommentRepository`, to ask `may_write`; `post_solution`, `post_solution_with_new_problem` and `edit_solution` take the Problems feature's `TagRepository` too, with `problems::PgTagRepository` from its surface, since the pool of **Tags** is one, and `stop_addressing` its `PostRepository` beside a `SolutionRepository`, with `problems::PgPostRepository`, which the Solutions' cleanup hands to `forget_old_posters` too; the Problems feature's handlers build `members::PgMemberRepository` from the Members feature's surface.
A read may go through a use case too, when what it answers is a rule: `posting_state`, which the form at `/publicar` reads through `GET /api/v1/problems/posting`, asks `may_write` and has `CapsInForce::judge` weigh the counted posts, as `post_problem` does, so the form and the post cannot disagree on who may post.
`proposing_state`, which the read of a **Problem's** **Solutions** asks for the **Member** reading, does the same with the cap on checks, as `check_repository` does; a posting cap reached does not close the block, since the **Repository** may be a **Solution** already, nor does the cap on statements, since it may not: only both do, until the first opens.
`commenting_state`, which the read of a thread asks for a **Member**, does the same for a **Comment**, leaving out the cap by the minute, which is judged only when one is sent.
It judges the **Member's** consent too, before the block, as `write_comment` does, since the page of a **Post** opens on an older one to whoever posted it: the thread then asks them to accept the **Privacy notice** in force in place of the form at its end, with a link to `/privacidad/aceptar`, and offers no form under any **Comment**, while reading, "Editar", "Eliminar" and "Reportar" stay.
`solution_posting_state`, which the pages that start from a **Repository** read through `GET /api/v1/solutions/posting`, tells the posting cap and the cap on checks apart, since the second closes the first step alone.

**6. The errors** map to statuses in the feature's `http` (`errors.rs`), with a `From` into `AppError`:

| What happened | Status | Built |
|---|---|---|
| Nobody is logged in and the route needs a **Member** (`AppError::Unauthorized`, answered by the `CurrentMember` extractor) | **401** | Yes |
| The repository failed (`RepositoryError`, into `AppError::Repository`) | **500**, generic; the adapter logged the detail | Yes |
| The body cannot be parsed | **400**, like an invalid query string | Yes, for a form (`From<FormRejection>`); for JSON, with the first route that takes one |
| The request is well formed but breaks a domain rule | **422**, with the rule's message as `detail` | No: every rule broken so far comes from a plain HTML form, answered with a `303` (below) |

A use case's refusal is not always an error status: a plain HTML form is answered `303` to the page that shows it, with a short [outcome code](#outcome-codes) in the query string, as `send_login_code`, `check_login_code`, `become_member` and `accept_privacy_notice` do (`http/login_outcome.rs`), and as posting a **Problem** does for each rule of the entity it breaks and each cap it meets (`problems/http/posting_outcome.rs`).

A write that spans several tables is one method of one port, which the adapter runs as one transaction: `MemberRepository::create` stores the **Member**, their **Login** and their session and deletes the **Pending login**, all or nothing, and answers `MemberCreation::Refused` when a unique key refuses the **Username** or the **Login**, so the use case never sees a transaction.
`MemberRepository::erase`, which leaving the site runs, is the same: one method, one transaction; so is `erase_again`, which applying a leave again runs.
It locks the **Member**, the **Posts** and the **Comments** as the block below does, then removes the **Comments** when the **Member** chose so, and clears who posted each and each record of a **Removed** one.
So is `MemberRepository::block_hiding_posts`, which `--hide-posts` runs: it blocks the **Member** and hides every **Problem**, every **Solution** and every **Comment** they posted in one transaction, locking the **Member**, then the **Posts** they posted or commented under, the **Problems** first and each by number, then their **Comments** by number.
An erasure locks the statements the **Member** made in the order of their key, as removing a **Solution** or a **Problem** locks those it deletes, so a leave and a removal at once wait for each other and never deadlock over them.
`VoteRepository::cast` and `withdraw` need no transaction: each is one statement that finds the **Problem** among those anyone can see and inserts or deletes, so a **Hidden** one answers `Voting::NotFound`, and those of `SolutionVoteRepository` do the same with a **Solution**; `CommentVoteRepository::cast` is one transaction, which locks what it finds, since a removed **Comment** may leave its row as a placeholder; `remove_every_vote_of` is one transaction, which deletes the **Member's** on **Comments**, then those on **Problems** and then those on **Solutions**, as their leaving does.
So is `ProblemRepository::post`: it locks the **Member**'s row, so two posts of theirs at once run one after the other, looks for the same **Problem** posted before, reads when each **Problem** of the last day was posted, across the site and by the **Member**, has `CapsInForce::judge` of the `domain` crate weigh them against the posting caps (ADR 0019), and inserts the **Problem**, the **Categories** it is filed under and its **Tags**, creating each **Tag** nobody has used yet, unique on its folded form, and answers `Posting::AlreadyPosted`, `Posting::CapReached` or `Posting::NoMember` by name; the counts read the records of **Removed** **Problems** with the rows.
So is `SolutionRepository::post`: it locks the **Member's** row, then the **Problem's** while anyone can see it, so a hide or a removal waits, looks for the **Solution** the **Repository** already is, has the posting caps judged as a **Problem's** post does, from the **Solutions** and the records of **Removed** ones, and inserts the **Solution**, its **Categories**, its **Tags**, each new one created and logged as a **Problem's** is unless the cap on them answers `SolutionPosting::TagCapReached`, and the statement that it addresses the **Problem**; the unique host and numeric id settle two posts of one **Repository** at once, and the other answers `SolutionPosting::AlreadyASolution`.
So is `SolutionRepository::post_with_new_problem`, which posts a **Solution** and the new **Problem** it addresses, both or neither: it locks the **Member's** row, which every post of theirs of either kind takes, looks for the **Solution** the **Repository** already is, beside the **Problem** the **Member** already posted with that text, has the caps on **Solutions** judged and then the **Problem**, as its own post judges one, claims the **Tags** once for both, and inserts both and the statement; a refusal at any step leaves the transaction uncommitted.
So are `SolutionRepository::say_it_addresses` and `withdraw_statement`: the first locks the **Member's** row, the **Problem's** and the **Solution's**, in that order, has the cap judged from the log `address_statements`, and inserts the statement and its row of the log; the second locks the **Member's** and the **Solution's**, counts the **Solution's** statements, those about a **Hidden** **Problem** included, and deletes the one, so two withdrawn at once never leave it with none.
`delete_statement`, for a maintainer, locks the **Solution's** too, **Hidden** or not, and deletes the one even when it is the last.
So is `SolutionRepository::edit`: it locks the **Member's** row, then the **Solution's** when it is theirs, and answers `SolutionEditing::Hidden`, `Refused`, `Unchanged` or `TagCapReached` by name before it writes the text, the **Categories**, the **Tags**, `edited_at` and `updated_at`, and no column of the **Repository**.
So is `SolutionRepository::remove`: it locks the rows of the **Members** its records will name, who posted it and who wrote a **Comment** under it, for a maintainer too, so that a removal and their leaving never deadlock, then locks the **Solution's**, inserts the record of the removal, erases the **Comments** under it, and deletes its **Votes** and then every statement about it, in the order a **Member's** leaving takes them, its **Reports**, its links to its **Categories** and **Tags**, each **Tag** no post carries any more, and the row, which frees its **Repository**; `remove_again` is the same transaction.
So is `ProblemRepository::remove`: for a poster it locks the **Member's** row, then those its records will name, as a **Solution's** does, then locks the **Problem's**, erases the **Comments** under it, deletes its **Votes**, its **Reports**, every statement that a **Solution** addresses it and the row, and inserts the record of the removal, all or nothing; `remove_again`, which applying a removal again runs, is the same transaction.
So is `CommentRepository::write`: it locks the **Member's** row, then the **Post's**, shared, so that a hide or a removal of it waits while other **Members** write there, then the **Comment** answered and the one above it by ascending number, a **Reply's** number being always higher than its **Comment's**; once it holds those, so that no **Reply** is left with nothing above it, it looks for the same text by the **Member** in the same place, then counts the **Replies**, so two at once never pass the cap of 100 and that last one sent twice is a repeat, and has the caps on commenting judge, and answers `NotWritten` by name.
So is `CommentRepository::edit`: it takes the same locks in the same order, but of the **Comments** only that of the one edited, then judges whose it is, the **Post**, the hide and the text, and writes the new text over the old one.
So is `CommentRepository::remove`: it takes the same locks in the same order, for a maintainer those of the **Members** its records will name, then the **Post's**, **Hidden** or not, the **Comment** directly under it and, by a statement of its own so that a **Reply** stored meanwhile is seen, every **Reply** under that; then `erase` stores a record of each one removed, deletes their **Votes** and their **Reports**, and leaves a placeholder or no row as `CommentWithReplies::after_removing` says; `remove_again` is the same transaction, as a maintainer's of one **Comment** alone.
So are `CommentRepository::hide` and `unhide`: they take the locks of a removal but the **Member's**, since they name nobody and count toward no cap, and write the columns of the hide on the rows that `CommentWithStates` of the `domain` crate says; a **Reply** that an `unhide` leaves **Hidden** loses its mark of having been **Hidden** with the **Comment**.
Removing a **Post** calls `erase` for every **Comment** under it at once, by `erase_comments_under`, and so does leaving the site with the box ticked, by `erase_comments_of`, for every one of the **Member's**, so what a removed one leaves is decided by that rule and `CommentRemovalRecord` of the `domain` crate alone.
Those locks, in that order, are what every other write on **Comments** must take too (spec #480, "Locks"), as a block, a **Member's** leaving and the removal of a **Post** do.
`erase` locks the **Votes** it deletes in the order of their key first, and a leave with the box ticked locks at once, in that order and before it erases any **Comment**, those on every row it may erase, a placeholder included, and those the **Member** cast, so that such a leave and a removal at once never deadlock over them.
Whatever deletes every **Vote** a **Member** cast on **Comments**, a leave of either choice or `remove_every_vote_of`, does it through `delete_votes_cast_by`, which locks them in that order too, and before it deletes those on **Posts**, as the removal of a **Post** does.
So is `ProblemRepository::edit`: it locks the **Member's** row, so an edit and a post of theirs run one after the other for the duplicate check, then the **Problem's** row when it is theirs, and answers `Editing::Hidden`, `Refused`, `Unchanged` or `Duplicate` by name before it writes; a saved edit sets `edited_at` and `updated_at` to the same instant.

What the first feature that takes a JSON body or answers a broken domain rule as an error still has to add, because nothing needed it before: an `AppError` variant for 422 and a `From<JsonRejection>` that answers 400 (axum's own answer to a body of the wrong shape is 422), with their Problem Details responses.

Who issues an id: the handler that writes, never the database.
The handler that creates a **Member**, and the ones that post a **Problem** and a **Solution**, issue the id (`Uuid::now_v7()`, the `v7` feature of `uuid` in `api`) and read the clock, and hand both to the use case, so the `domain` crate draws nothing at random.
The `problems` column defaults (`DEFAULT uuidv7()`, `DEFAULT now()`) stay as a backstop no insert relies on.
A **Problem**'s public number ([ADR 0018](docs/adr/0018-a-posts-address-is-a-number-with-a-decorative-slug.md)) is not part of that choice: its column's default draws it from `problems_number_seq`, the posting feature's inserts included, so the database alone keeps it from being given twice.

### Outcome codes

An **outcome code** is the short word in the query string of that `303`, `error=pesada` or `aviso=foto-guardada`, which tells the page what became of the form; the page picks the Spanish copy.
`error` says what was sent was refused, `aviso` that what was asked for was done.
The codes a page can receive are stated once, in the API, and reach the site through the generated types ([ADR 0028](docs/adr/0028-the-outcome-codes-of-a-page-are-stated-once-in-the-api.md)): those of the profile page, the login, code, **Username** and consent pages, the home page, both lists, a **Problem's** page and a **Solution's**, the pages that post and edit a **Problem**, the second step of proposing a **Solution**, its edit page and the two that post one from its **Repository**, the edit page of a **Comment**, the list of a **Member's** own, and the forms that add an **Image** and send a **Report**.

- **The set** belongs to the page that reads it, not to the form that was sent: `ProfilePageError` and `ProfilePageNotice` (`members/http/outcome_codes.rs`), each an `OutcomeCode`.
  A set may nest smaller enums, `#[serde(untagged)]`, such as `PictureCode`, which pages of several features can share from `http/`, or `TagsCode` (`problems/http/outcome_codes.rs`), which the sets of posting and of editing a **Problem** both nest; only posting's nests `PostingCapCode`, since an edit fills no posting cap.
  `ProposalPageError` and `SolutionEditPageError` both nest `SolutionFieldsCode`, all that the fields of a **Solution's** form are refused with, `SolutionTextCode`, `CategoriesCode` and `TagsCode`; only the edit page's nests `SolutionFormCode`, since a **Blocked** **Member** who posts is led to the **Problem's** page.
  `SolutionPostingFormPageError` nests it too, beside `ProblemChoiceCode` and `NewProblemCode`, which states the codes of a new **Problem** in full, `problema-titulo` and not `titulo`, since the form has a description and caps of the **Solution's** too: no side adds or strips the prefix.
  A page with several blocks nests one enum per block, since the browser does not send the fragment and every block reads the same `error`: `ProblemPageError` nests `ProposingCode`, `VoteCode`, `WithdrawalCode`, `HiddenPostCode` and `CommentCode`, and `SolutionPageError` nests `AddressingCode`, `VoteCode`, `HiddenPostCode` and `CommentCode`.
  Both notices nest `CommentNoticeCode` beside an enum of their own, `ProblemNoticeCode` and `SolutionNoticeCode`; the two groups about **Comments** are in the Comments feature (`comments/http/outcome_codes.rs`).
  A page more than one feature leads to has its set in one of them, which re-exports it: `HomePageNotice` is of the Problems feature, and joining, **Leaving the site** and removing a **Solution** send its codes too; so are `ProblemPageError` and `ProblemPageNotice`, which the Images, the Reports and the Solutions features send, and the groups about a **Solution** stay in that feature (`solutions/http/outcome_codes.rs`), beside `SolutionPageError` and `SolutionPageNotice`, which the Images, the Reports and, for a refused **Vote**, the Problems features send, and `SolutionEditPageError`, which the Images feature sends for a **Blocked** **Member**.
  The two lists are one page over two kinds of post, so they share `PostListPageError`; so are the two forms that add an **Image**, with `ImagePageError`, and the forms that send a **Report**, about either kind or about a **Comment**, with `ReportPageError`.
- **When a code is sent** is the comment on its variant; the handler's documentation gives the order of the checks and names the enum.
- **The contract** carries the set as a schema no route returns, registered beside the feature's routes (`OutcomeCodes` in `members/http/routes.rs`).
- **The redirect** is built with `see_other_with_code()`, or `with_code()` when only the address is needed, or when something follows the code, such as the wait or a fragment.
  Nothing else in the API writes `error=` or `aviso=`, so every code sent is a variant of a set; that the set is that page's is for review.
  `just check-backend` fails on either word written by hand, except in a comment or a test, whose addresses stay written out so that a renamed code fails one.
- **What travels beside a code**, `minutos`, `horas`, `numero`, `etiqueta`, `solucion`, `problema`, `nombre`, `responder` or `comentario`, is not in the contract: each name is written once in the API, in `http/wait.rs`, `members/http/login_outcome.rs`, `problems/http/posting_outcome.rs`, `comments/http/writing_outcome.rs`, or `solutions/http/proposing_outcome.rs` and `addressing_outcome.rs`, and once on the site, in `lib/outcome-parameters.ts`, whose readers validate it, since anyone can edit an address.
  The `etiqueta` that narrows a list is another parameter, which belongs to the list's address, as `destino`, where a login returns to, belongs to the login page's, with a refusal or without one.
- **The page** keeps one map per set, `as const satisfies OutcomeCopy<ProfilePageError>`, and reads the code with `readOutcome()`.
  A group that pages share has a map of its own, checked against the group's type, which each page's map spreads (`SOLUTION_FIELDS_ERRORS`, `FILING_ERRORS`, `POSTING_CAP_ERRORS`, `VOTE_ERRORS`, `REPOSITORY_ERRORS`, `COMMENT_ERRORS`).
  Each block of a **Problem's** page, or of a **Solution's**, reads the code against its own part of the map, and the page against the whole, so that it alone tells an unknown code, once.
  A code has its copy, or `SHOWN_FROM_STATE` when the page shows it from the API's current answer, as `/perfil` does a block and the caps, the form that adds an **Image** the caps, the first step of posting a **Solution** from its **Repository** a block and the caps, and the block of a **Solution's** page that says it addresses another **Problem** a block and the caps on that.
  The forms of a thread say those too from the API's current answer, but a code that no longer holds has copy of its own there, since the text that came back is still unpublished.
  The code page shows a code only where its map says it belongs, over the form or in its place, by whether the browser has a login attempt.
  An `error` the page does not know shows `<UnknownRefusal>` at its top, and an unknown `aviso` nothing.

To add a code: add the variant, send it, run `just gen`, and give it its entry in the page's map, which the type check asks for.

### Posting a Problem: the write to copy

A **Member's** next write from a form, such as a **Solution**, copies posting a **Problem**, as casting a **Vote** did, in `crates/domain/src/problems/` and `crates/api/src/problems/`:

1. **The entity**: `Problem::new` (`problem.rs`) cleans what was typed and answers a `ProblemError` for each rule it breaks.
2. **The use case**: `post_problem` (`application/post_problem.rs`) runs the checks in order, and the first that fails answers: the **Member's** consent is to the **Privacy notice** in force, `may_write` lets them, the entity's rules hold, the **Categories** ticked are a `CategoryChoice` of those the port's `category_slugs` lists and the **Tags** typed are `Tags` (ADR 0026) judged against what `TagRepository`, the port of the pool, answers of them, then one call to the port's `post` does the rest.
3. **The port**: `ProblemRepository::post`, the one transaction described above, which answers what became of the post by name (`Posting`).
4. **The handler**: `post_problem` in `http/routes.rs` takes an `Option<CurrentMember>`, so a logged-out browser is answered before the body is read; it issues the id, reads the clock, builds `members::PgMemberRepository` beside `PgProblemRepository` and `PgTagRepository`, and calls the use case.
5. **The answer**: `http/posting_outcome.rs` turns each outcome but a failed repository into a `303`: a success to the **Problem's** address with `?aviso=publicado`; a consent to an older **Privacy notice** to the re-consent page, and nobody logged in to the login page, remembering the form; and every other refusal to `/publicar` with an outcome code and, where it helps, the wait, the number of the **Problem** already posted or the first **Tag** out of shape, never anything else the **Member** typed.

It settles two questions every such write meets:

- **The handler issues the id**, never the database, as the paragraph above on who issues an id says.
- **A broken rule answers `303`, not an error status**: the form is a plain HTML form ([ADR 0001](docs/adr/0001-nextjs-as-thin-ssr-frontend.md)), so the page it is sent back to shows why.
  The `422` and `From<JsonRejection>` above stay unbuilt until a write needs them.

**May this Member write?** `may_write` (`crates/domain/src/members/application/may_write.rs`) is the one place that answers it: not while a block on one of the **Member's** **Logins** is in force ([ADR 0020](docs/adr/0020-a-block-follows-the-login-and-outlives-leaving-the-site.md)).
Posting asks it from its use case, through the Members feature's `MemberRepository`, after the consent and before the entity's rules; editing a **Problem** or a **Solution** asks it from `edit_problem` and `edit_solution`, after the consent and before the port; casting and withdrawing a **Vote** ask it from the `cast_vote` and `withdraw_vote` of either kind and of the Comments feature, after the consent and before the port; and checking a **Repository** to propose a **Solution**, posting it, and saying that one addresses a **Problem**, ask it from `check_repository`, `check_standalone_repository`, `post_solution`, `post_solution_with_new_problem` and `say_it_addresses`, after the consent and before the **Problem**, where there is one, is looked for.
Writing a **Comment** or a **Reply** asks it from `write_comment`, and editing one from `edit_comment`, after the consent and before the text's rules.
Removing does not ask it, nor for current consent: `remove_problem` takes only the `ProblemRepository` and the store, `remove_solution` only the `SolutionRepository` and the store, `remove_comment` only the `CommentRepository`, and `delete_image` only the `ImageRepository` and the store, since removing and deleting only take content off the site, so a **Blocked** **Member** still removes what they posted and deletes its **Images**, and `withdraw_statement` takes no `MemberRepository` either, so they still undo what they said a **Solution** addresses ([ADR 0020](docs/adr/0020-a-block-follows-the-login-and-outlives-leaving-the-site.md)).
The form's read, `posting_state`, asks it too, so `/publicar` shows the block in place of the form, and so do `proposing_state`, for the block that proposes a **Solution**, `addressing_state`, for the one on a **Solution's** page, and `solution_posting_state`, for the pages that start from its **Repository**, and `commenting_state`, for the forms of a thread.
`remove_votes` asks it the other way round: the maintainer's command removes a **Member's** **Votes** only when `may_write` refuses them.
Nothing else asks: a **Blocked** **Member** still logs in, accepts a changed **Privacy notice**, sends a **Report**, removes a **Problem**, a **Solution** or a **Comment** they posted and leaves the site, and `GET /api/v1/me` does not say they are **Blocked**.

**The caps** live beside the entity, in `crates/domain/src/problems/posting_cap.rs` ([ADR 0019](docs/adr/0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
`PostingCaps::POSTS` holds the numbers, `in_force` picks the **Member's** daily cap from when they consented, and `CapsInForce::judge` is pure: handed when each stored post was posted after `counted_after()`, across the site and by the **Member**, it answers the site-wide cap one more post fills, or the `CapReached` and its `Wait`.
The adapter reads those times inside the post's transaction and asks `judge`; `posting_state` has the same `judge` weigh `counted_posts` without a lock, so the form and the post cannot disagree.
Other features take the shape: a **Solution** takes `PostingCaps::POSTS`, counted apart from **Problems**, which `check_repository` and `check_standalone_repository` ask for a new **Repository** and `SolutionRepository::post` and `post_with_new_problem` ask again, the second with those on **Problems** too, and the statements that a **Solution** addresses a **Problem** take `ADDRESS_STATEMENT_CAPS`, counted from a log since undoing one deletes it, which `check_repository` asks for a **Repository** that is a **Solution** already, `addressing_state` for the block on a **Solution's** page, and `SolutionRepository::say_it_addresses` asks again, built with `PostingCaps::per_member`, which has no cap across the site, so `judge` never answers one filled or reached; a **Comment**, a **Reply** included, takes `COMMENT_CAPS`, counted from `comments` and `removed_comments` under **Posts** of both kinds together, and the one that fills a site-wide cap tells the **Operator** through `OperatorEmail::CommentingCapFilled`; a **Vote** takes no cap, as [ADR 0019](docs/adr/0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md) was amended to say.
`posting_outcome.rs` answers a `CapReached` as a `PostingCapCode` with its `Wait` as `minutos=<n>` or `horas=<n>`, which `proposing_outcome.rs` nests in its `ProposingCode` beside a `StatementCapCode` of its own, which `addressing_outcome.rs` nests in its `AddressingCode` too, and which `standalone_outcome.rs` nests in its `SolutionPostingPageError`, or answers as a `NewProblemCode` when the cap is on **Problems**, and the post that fills a site-wide cap tells the **Operator** through `OperatorEmail::PostingCapFilled`, which names the `PostKind` that closed.
New **Tags** take a cap of their own beside it, `new_tag_cap.rs`'s `NewTagCap`, counted from the log `tag_creations` rather than the **Tags**, whose rows go with the last post that carries them, and it counts both kinds of post: `claim_tags`, which the adapters of **Problems** and **Solutions** share, locks the form's **Tags** that exist, counts the rest as new, asks `judge` after the posting caps, and logs each **Tag** its insert created, on a post and on an edit alike.

**The read of one Problem knows who asks**: `read` passes the id of the `CurrentMember`, if there is one, to `by_number`, so the **Member** a **Hidden** **Problem** is **posted by** still reads it at its address, marked `hidden`, as [the read path](#the-read-path) says.
