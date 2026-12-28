# Research: comment threads without JavaScript

Ticket: [#462](https://github.com/redplanettribe/problem_repo/issues/462).
Parent map: [#460](https://github.com/redplanettribe/problem_repo/issues/460).
Researched on 2026-12-28 against primary sources: source code read at a pinned commit, pages fetched from the live sites, and first-party documentation.
Every claim below links to its source.
Items I could not verify are collected in [Unverified or open](#unverified-or-open).
This file reports what each site does and what it costs; it chooses nothing for this site.

## Question

How do sites that work without JavaScript handle the reply form, the paging and addressing of a thread, **Mentions**, and spam in **Comments**?

The words in bold are this site's ([`GLOSSARY.md`](../../GLOSSARY.md) and the map's Notes); the other sites' own words ("story", "user", "flag", "karma") are kept when describing them.

## Sources

| Site | What was read | Pinned at |
| --- | --- | --- |
| Lobsters | [`lobsters/lobsters`](https://github.com/lobsters/lobsters) | commit [`3e3dd89`](https://github.com/lobsters/lobsters/tree/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9) (2026-12-27) |
| Hacker News | The published Arc source, `news.arc` in [`arc3.2.tar`](http://www.arclanguage.org/arc3.2.tar); the [FAQ](https://news.ycombinator.com/newsfaq.html); the [formatting page](https://news.ycombinator.com/formatdoc); thread pages fetched logged out on 2026-12-28 | Arc 3.2 (2009); the live site has moved on from it, so each claim says which of the two it comes from |
| Old Reddit | [`reddit-archive/reddit`](https://github.com/reddit-archive/reddit) | commit [`753b174`](https://github.com/reddit-archive/reddit/tree/753b17407e9a9dca09558526805922de24133d53) (2017-10-16, the last one) |
| Discourse | [`discourse/discourse`](https://github.com/discourse/discourse) | commit [`bc4f124`](https://github.com/discourse/discourse/tree/bc4f124a796de19a9f7cb7d450c0c119ceff82d2) (2026-12-28) |
| GitHub | [docs.github.com](https://docs.github.com) | fetched 2026-12-28 |

Which of them work without JavaScript, for writing:

- Lobsters and Hacker News do: every action is a link or a form POST, and JavaScript only saves a page load.
- Old Reddit does not: its reply button is `href="javascript:void(0)"` with an `onclick` ([`printablebuttons.html` L720-L726](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/templates/printablebuttons.html#L720-L726)), the comment form is `action="#"` with `onsubmit="return post_form(...)"` ([`usertext.html` L115-L117](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/templates/usertext.html#L115-L117)), and the endpoint answers with instructions for jQuery, not a redirect ([`api.py` `POST_comment`, L2034-L2180](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/controllers/api.py#L2034-L2180)).
  Its rules (limits, ordering, mentions) are still useful; its forms are not a model.
- Discourse does not: without JavaScript it serves a read-only view inside `<noscript>` ([`application.html.erb` L124-L136](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/app/views/layouts/application.html.erb#L124-L136)) whose topic template has no form at all ([`topics/show.html.erb`](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/app/views/topics/show.html.erb)).
- GitHub's documentation says nothing about working without JavaScript; it was read only for **Mentions**.

## 1. Where the reply form lives, and how the reader lands on the new Comment

### Lobsters

- The form for a top-level comment is on the story page itself, above the thread, when the story still accepts comments ([`stories/show.html.erb` L180-L184](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/stories/show.html.erb#L180-L184)).
- Under each comment "reply" is a real link to `/comments/<short id>/reply` ([`_comment.html.erb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/comments/_comment.html.erb), [`routes.rb` L130-L141](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/config/routes.rb#L130-L141)).
  Without JavaScript that address is a page of its own, titled "Reply to comment", that shows the chain of parent comments and the form under it; with JavaScript the same address is fetched and the form dropped in place ([`comments_controller.rb` `reply`, L121-L155](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L121-L155), [`_wrappedcommentbox.html.erb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/comments/_wrappedcommentbox.html.erb)).
  Editing works the same way, at `/comments/<short id>/edit`.
- After the POST the server redirects to the story's address with the fragment `#c_<short id>`, and each comment is rendered as `<div id="c_<short id>">`, so the browser scrolls to the new comment with no script ([`render_created_comment`, L444-L451](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L444-L451), [`extras/routes.rb` L14-L19](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/extras/routes.rb#L14-L19)).
- A vote without JavaScript is a small form around the arrow that POSTs to `/comments/<short id>/upvote` or `/unvote` and is redirected to the same `#c_` address ([`_comment.html.erb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/comments/_comment.html.erb), [`upvote`, L248-L260](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L248-L260)).
- The same text posted twice by the same user under the same parent is accepted silently and leads to the comment already there ("sometimes on slow connections people resubmit") ([`create`, L38-L45](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L18-L66)).
- A refused comment is answered with the form or the preview partial, holding the text and the errors, rendered with `layout: false`: made for the script to drop in place, so without JavaScript a refusal is a bare fragment, not a page ([`create`, L47-L65](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L18-L66)).
  The "Preview" button is `type="button"`, so previewing needs JavaScript ([`_commentbox.html.erb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/comments/_commentbox.html.erb)).

### Hacker News

- In the Arc source the form for a top-level comment is on the item's page, under the story and above the thread ([`news.arc` `item-page`, L1804-L1822](http://www.arclanguage.org/arc3.2.tar)).
- Under each comment "reply" links to `reply?id=<id>&whence=<where the reader was>`, a small page that shows the parent comment and the form (`replylink`, `newsop reply`, `addcomment-page`, L1959-L1966 and L2134-L2148 of `news.arc`).
  The live site still does this: a comment's link read `reply?id=50920663&goto=item%3Fid%3D50716605%2350920663` on 2026-12-28, and the page it leads to, logged out, is a login form.
- In the Arc source, after the POST the reader is sent back to `whence`, the page they came from, with no fragment (`process-comment`, L1991-L2002).
  On the live site the `goto` value carries the fragment of the comment replied to (`#50920663`), and each comment row has that number as its `id`, so the reader lands on the parent, with the new reply somewhere beneath it.
- The reply link is withheld for a time that grows with depth, to slow deep exchanges: `(expt (- indent 1) 1.8)` minutes from the second level down, which the source lists as 0, 0, 1, 3, 7, 12, 18, 25... minutes (`replyable`, L2123-L2132).
  The source notes that entering the reply address by hand beats it.

### Old Reddit, Discourse

- Both put the form inline under the comment or post being answered, with JavaScript, and neither has a form that works without it (see [Sources](#sources)).

### Trade-offs

- **A form on a page of its own** (Lobsters without JavaScript, Hacker News always): the thread page stays light and cacheable however long it is, one form means one draft and one CSRF token, and a refusal has an obvious page to come back to.
  It costs a page load each way and takes the reader out of the thread, so both sites repeat the parent above the form.
- **A form inline under every Comment**: no navigation, but without JavaScript every form is in the HTML at once (hidden behind `<details>` or shown), and the page that answers a refused POST is the whole thread.
  None of the sites studied does this without JavaScript.
- **One form for top-level, a page for a Reply** is what both no-JavaScript sites actually ship.
- **Landing**: a redirect to the thread with a fragment is the whole mechanism, and it needs each **Comment** to have a stable `id` in the HTML.
  It only works if the new **Comment** is on the page the redirect names, which ties this to how the thread is paged and ordered (below): Lobsters can target the new comment because it never pages a thread; Hacker News targets the parent.

## 2. Paging or cutting a long thread, and the address of one Comment

### Lobsters

- A story's thread is never paged: `story_threads` loads every comment of the story in one recursive query, ordered for display, with no limit ([`comment.rb` L604-L625](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/comment.rb#L604-L625)).
- Instead the thread is bounded: a story stops accepting comments 90 days after posting (`COMMENTABLE_DAYS`, [`story.rb` L160 and L273-L277](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/story.rb#L160-L277)), and replies stop at depth 18 "because at this depth, previous discussions have always gone off the rails" ([`comment.rb` L114-L115](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/comment.rb#L114-L115), [`_too_deep.html.erb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/comments/_too_deep.html.erb)).
- A subtree folds without JavaScript: each comment is preceded by a checkbox and a `<label>`, and CSS hides what follows a checked one; a comment scored below -5 starts folded ([`_comment.html.erb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/views/comments/_comment.html.erb), `COLLAPSE_SCORE` in [`comment.rb` L108-L109](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/comment.rb#L108-L109)).
- A comment has a random short id, apart from its numeric key, and two addresses: `/c/<short id>`, which redirects to `/s/<story short id>/<slug>#c_<short id>`; the timestamp in its byline links to the first ([`routes.rb` L158-L164](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/config/routes.rb#L158-L164), [`redirect_from_short_id`, L86-L98](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L86-L98)).
  There is no page that shows one comment alone; the numeric key is accepted only from an admin, "without generally permitting enumeration".
- Flat lists of comments (newest, a user's) are paged 20 at a time at `/comments/page/<n>` ([`comments_controller.rb` L2 and L280-L302](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/comments_controller.rb#L280-L302)).

### Hacker News

- In the Arc source an item's page prints the whole tree, with no paging (`display-subcomments`, L2029-L2031); lists of stories are paged 30 at a time with a "More" link (`perpage*`, L816).
- On the live site a thread of 920 comments came back as one page of 2.1 MB with no "More" link, and adding `&p=2` returned the same page (item `50716605`, fetched logged out on 2026-12-28).
- Threads are bounded by time: closed to new comments 45 days after posting in the Arc source (`commentable-threshold*`, L1826-L1834) and "after two weeks" on the live site ([FAQ](https://news.ycombinator.com/newsfaq.html)).
- Every comment is an item with a number from the same sequence as stories, and `item?id=<n>` is a page of its own showing that comment, a link to its parent, and its subtree; the timestamp links to it ([FAQ](https://news.ycombinator.com/newsfaq.html): "clicking on its timestamp to go to its page"; `gen-comment-body`, L2088-L2121).
  On the live site each comment also carries "parent", "prev" and "next" links that are plain fragments (`href="#46112841"`), and the fold control is `href="javascript:void(0)"`, so folding needs JavaScript and the rest does not.

### Old Reddit

- A page shows 100 comments by default and at most 500 (`num_comments`, `max_comments`, [`example.ini` L466-L470](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/example.ini#L466-L470)), picked in sort order, and the tree is cut at depth 10 (`MAX_RECURSION`, [`builder.py` L81](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/models/builder.py#L81)).
- What was cut is marked in two ways.
  "continue this thread", at the depth limit, is a plain link to the permalink of the comment where the cut fell, so it works without JavaScript ([`morerecursion.html`](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/templates/morerecursion.html)).
  "load more comments (n replies)", for siblings left out, is `href="javascript:void(0)"` and does not ([`morechildren.html`](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/templates/morechildren.html)).
- A comment's permalink is the post's address plus the comment's id, `/r/<sr>/comments/<post id>/<slug>/<comment id>`; that page shows the comment and its subtree only, `?context=<0..8>` adds that many parents above it, and an optional `#<id>` fragment is supported ([`link.py` `make_permalink`, L1521-L1528](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/models/link.py#L1521-L1528), [`front.py` L216](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/controllers/front.py#L216)).
  Each comment has "permalink", "parent" and, in listings, "context" (`?context=3`) links ([`printablebuttons.html` L440-L474](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/templates/printablebuttons.html#L440-L474)).
- A post is archived after 180 days and takes no more comments (`ARCHIVE_AGE`, [`example.ini` L453-L454](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/example.ini#L453-L454)).

### Discourse

- A topic is flat and chronological; its read-only view is paged 20 posts at a time (`CHUNK_SIZE`, [`topic_view.rb` L84](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/lib/topic_view.rb#L84)) with "previous page" and "next page" links and `<link rel="prev|next">`, and each post is `<div id="post_<n>">`, numbered within its topic ([`topics/show.html.erb` L83 and L154-L199](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/app/views/topics/show.html.erb#L83-L199)).

### Trade-offs

- **No paging, a bounded thread** (Lobsters, Hacker News): any **Comment** is reachable by a fragment on one address, the count in the lists matches what the page shows, and a redirect after posting always finds its target.
  The page grows without limit unless something else bounds it; both sites bound it by closing the thread after a time (90 days, two weeks), and Hacker News still serves megabyte pages.
- **Paging by number** (Discourse's `?page=`): bounded pages, but the page a **Comment** is on changes when the order does, so a link or a redirect must compute the page, and it is only stable when the order is chronological and nothing is removed.
  Ordering by **Votes** and paging pull against each other.
- **Cutting by count and depth** (old Reddit): bounded pages under any order, at the cost of "more" stubs.
  The stub that is a link to a subtree page works without JavaScript; the stub that loads siblings in place does not, and without it those **Comments** are reachable only through a larger `?limit=` or their own permalinks.
- **The address of one Comment**, three shapes:
  the thread's address plus a fragment (Lobsters): no extra page, but the server never sees the fragment, so it cannot answer 404 for a hidden or removed **Comment**, and a short redirecting address (`/c/<id>`) is added to have something stable to share;
  a page per comment (Hacker News, old Reddit): a real address that can 404, show context and carry the reply form, at the cost of one more page to render and keep out of search results or canonicalise;
  a number within the thread (Discourse): readable (`#post_12`) but it reveals gaps when something is removed.
- **Sequential ids** (Hacker News, old Reddit's base-36 ids) can be enumerated; Lobsters uses random short ids and says why.
  [ADR 0018](../adr/0018-a-posts-address-is-a-number-with-a-decorative-slug.md) accepted guessable numbers for a **Post**, where a hidden one answers 404 as if it never existed.
- **Depth**: all three threaded sites needed a cap (18, 10) or a delay that grows with depth.
  With **Replies** one level deep, as the map settled, the depth cut, "continue this thread" and the page of context do not arise; what remains is the count of top-level **Comments** and of **Replies** under one.

## 3. Mentions: parsing, resolving, storing, and limiting floods

### Lobsters

- **Parsing for the link**: the Markdown is parsed first and only text nodes outside links are scanned, so a name inside a code span or a link is left alone; the pattern is `\B([@~]<username>)\b`, with a username of `[A-Za-z0-9][A-Za-z0-9_-]{0,24}` ([`markdowner.rb` L18 and `link_username_mentions`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/extras/markdowner.rb), [`username_attribute.rb` L8](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/concerns/username_attribute.rb#L8)).
- **Resolving**: the name, lowercased, is looked up in a `usernames` table that keeps every name a user has had, with `created_at` and `renamed_away_at`, and the question asked is "was this a username at the time the comment was written" (`as_of`), so re-rendering an old comment later links the same names as on the day it was written.
  A name that matches nobody stays plain text.
- **Storing**: nothing but text.
  The comment keeps its raw text and the rendered HTML, where the mention is a link to `/~<lowercased name>`; there is no table of mentions and no user id.
- **Rename**: a user may rename once a year and a name left behind cannot be taken for 5 years ([`user.rb` `validate_username_timeouts`, L674-L682](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/user.rb#L674-L682)).
  The profile page is looked up by the current name only, so an old mention's link then answers "User not found" with a 404, and the text still shows the old name ([`users_controller.rb` `load_showing_user`, L169-L185](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/users_controller.rb#L169-L185)).
- **Departure**: a user who deletes their account may "disown" what they wrote, which reassigns it to a placeholder user `inactive-user`; mentions of them in other people's comments are untouched ([`inactive_user.rb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/inactive_user.rb), [`settings_controller.rb` L23](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/settings_controller.rb#L23)).
- **The notice** is separate from the link and uses a second, looser pattern on the raw text, `\B[@~]([\w-]+)`: the distinct names, minus the author's own, are looked up among active users, and each gets one `notifications` row per comment (a unique index makes a repeat a no-op), unless they hid the story ([`notify_comment_job.rb` L21-L47](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/jobs/notify_comment_job.rb#L21-L47)).
  Because it scans raw text, a name inside a code span notifies although it is not linked.
  The job runs again when a comment is edited, so a name added by an edit notifies.
  A reply notifies the parent's author and, if they follow the story, its submitter, through the same table and the same once-per-comment rule (L49-L66).
- **Floods**: no cap on mentions per comment was found; the bounds are that sign-up is by invitation ([`signup_controller.rb` L31-L42](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/controllers/signup_controller.rb#L31-L42)) and one notice per user per comment.

### Old Reddit

- **Parsing**: the Markdown renderer auto-links `/u/<name>` and `u/<name>`; the mention detector renders the comment and collects every link whose address starts with `/u/`, lowercased, in a set, so code spans are skipped and repeats collapse ([`utils.py` `extract_user_mentions`, L1618-L1642](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/lib/utils/utils.py#L1618-L1642)).
  The link is made for any well-formed name, whether or not the account exists.
- **Resolving and storing**: a queue worker looks each name up, and stores the mention as a row relating the mentioned account's id to the comment, of kind "mention", in the same inbox relation that holds replies; one row per account and comment, and none if that comment is already in the inbox as a reply ([`butler.py` L32-L122](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/lib/butler.py#L32-L122)).
  The text itself keeps the name as typed.
- **Who is not told**: the author themselves, an account that turned mentions off, one that cannot see the subreddit, and one that blocked the author; nothing is sent for a comment marked as spam or deleted, and the row is taken out of the inbox if the comment is later removed as spam and put back if it is restored (`remove_mention_notification`, `readd_mention_notification`).
- **Floods**: `butler_max_mentions = 3`: "If more than our allowed number of mentions were passed, don't highlight any of them", so a comment naming four accounts notifies none ([`example.ini` L479-L480](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/example.ini#L479-L480), [`butler.py` L82-L85](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/lib/butler.py#L82-L85)).
- **Departure**: a deleted account is flagged, not erased, and its comments show `[deleted]` as author ([`account.py` `delete`, L496-L516](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/models/account.py#L496-L516), [`comment.html` L104](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/templates/comment.html#L104)).

### Discourse

- **Parsing**: a rule in the Markdown engine turns `@name` in text into `<span class="mention">`; the pattern allows up to 60 characters of word characters, `.`, `_` and `-`, or Unicode letters, marks and digits when the site allows Unicode usernames ([`mentions.js`](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/frontend/discourse-markdown-it/src/features/mentions.js), [`mentions.ts`](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/frontend/discourse/pretty-text/mentions.ts)).
- **Resolving**: on the server each span whose lowercased name matches `users.username_lower` (or a group) becomes `<a class="mention" href="/u/<name>">`; the rest stay spans ([`pretty_text.rb` `add_mentions`, L827-L854](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/lib/pretty_text.rb#L827-L854)).
- **Storing**: as text, in the raw post and in the rendered HTML.
- **Rename**: because the name is stored as text, a rename runs a job that rewrites it everywhere: the raw text and rendered HTML of every post that mentions or quotes the user, the post revisions, and the stored notifications.
  The source calls it "an extremely expensive job" and allows one at a time per cluster ([`update_username.rb` L3-L50](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/app/jobs/regular/update_username.rb#L3-L50)).
- **Departure**: anonymising a user is a rename to `anon<random number>` followed by the same rewrite, so old mentions then name the anonymous account ([`user_anonymizer.rb` L26-L28 and L87-L91](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/app/services/user_anonymizer.rb#L26-L91)).
- **Floods**: a post with too many mentions is refused, not silently ignored: 10 per post, 2 for a new user (`max_mentions_per_post`, `newuser_max_mentions_per_post`, [`site_settings.yml` L1609-L1625](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/config/site_settings.yml#L1609-L1625), [`post_validator.rb` `max_mention_validator`, L107-L127](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/lib/validators/post_validator.rb#L107-L127)).
  Mentions that fan out are capped apart: a group mention notifies at most 100 users, and `@here` at most 10 and only from some groups (`max_users_notified_per_group_mention`, `max_here_mentioned`, same file L1616-L1637).

### GitHub

- Typing `@` plus a username mentions a person and "will trigger a notification"; editing a comment to add a mention notifies too; a person is notified only if they can read the repository ([Basic writing and formatting syntax, "Mentioning people and teams"](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#mentioning-people-and-teams)).
- After a rename "your old username becomes available for anyone else to claim", and "links to your previous profile page ... will return a 404 error" ([Username changes](https://docs.github.com/en/account-and-profile/concepts/username-changes)).
  The documentation does not say that old mentions are rewritten.
- Comments whose account is gone "remain intact, but will be associated with the ghost user" (said of an account converted into an organisation, [Personal account reference](https://docs.github.com/en/account-and-profile/reference/personal-account-reference)).

### Hacker News

- There are no mentions: the Arc source has no such parsing, and the [formatting page](https://news.ycombinator.com/formatdoc) lists paragraphs, italics, code and links only.
  Usernames can be changed by writing to the moderators, and accounts are generally not deleted "because that would gut the threads" ([FAQ](https://news.ycombinator.com/newsfaq.html)).

### Trade-offs

- **Where the name is recognised.**
  Scanning the parsed text (Lobsters' link, old Reddit, Discourse) skips code and existing links; scanning the raw text (Lobsters' notice) is one line of code and notifies for names that are not shown as mentions.
  Lobsters runs both and they can disagree.
- **What the pattern must match.**
  All four patterns are ASCII by default; Discourse has a separate Unicode pattern behind a setting.
  This site's **Usernames** use `á é í ó ú ü ñ` and are unique on a folded form ([ADR 0013](../adr/0013-usernames-are-unique-on-a-folded-form-and-never-reused.md)), which none of these sites does: they compare lowercased names only.
  A trailing `.`, `-` or `_` is where the patterns differ most (Lobsters ends at a word boundary, Discourse's rename pattern special-cases a trailing dot or dash), and an email address must not match (`\B` before the `@` in Lobsters, a look-behind in Discourse).
- **Storing the text only** (Lobsters, Discourse): the simplest write, and the **Comment** reads as it was written.
  The link is then either frozen at writing time and breaks on a rename (Lobsters: 404, softened by the 5 years in which nobody else can take the name), or kept true by rewriting every text that holds the name (Discourse: correct, expensive, and it edits what other people wrote).
  GitHub's rule, where a freed name can be claimed, means an old mention can come to point at someone else; [ADR 0013](../adr/0013-usernames-are-unique-on-a-folded-form-and-never-reused.md) already rules that out here by never reusing a **Username**.
- **Storing who was mentioned, by id** (old Reddit's inbox row; Lobsters' `notifications` row plays the same part): the notice survives a rename without touching any text, a unique key gives "once per **Comment**" for free, and the row can be deleted with the account or with the **Comment**.
  It records only that a notice is owed; the name in the text is still text, so the link question above remains.
- **Departure.**
  The sites that keep accounts (old Reddit, Hacker News, GitHub's ghost, Lobsters' `inactive-user`, Discourse's `anon` rename) never have to decide what a mention of nobody means.
  Here leaving erases the **Member** at once and their page answers 404 ([ADR 0017](../adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md), [ADR 0021](../adr/0021-a-members-public-page-lives-at-their-folded-username-and-is-not-indexed.md)), so a **Mention** stored as text would keep showing the **Username** of someone who left inside another **Member's** **Comment**, and a **Mention** stored by id would not.
  That is a question for the legal research and the grilling on **Mentions**, and no site studied answers it, because none erases.
- **Resolving at render or at write.**
  Resolving at write (all four) freezes whether a name was a **Member** then; a name typed before that **Member** joined never becomes a link unless the text is rendered again.
  Lobsters' dated `usernames` table exists to make a re-render reproduce the original answer.
- **Limiting floods**, three designs:
  refuse the **Comment** above a count (Discourse: 10, or 2 for a new user), which is visible and explains itself;
  accept it and notify nobody above a count (old Reddit: 3), which needs no message but is silent;
  no count, and rely on who can sign up (Lobsters).
  All of them also notify at most once per mentioned person per **Comment**, skip the author, and, where a **Reply** already notifies the same person, do not notify twice (old Reddit checks this explicitly).
  Old Reddit and Lobsters also honour the recipient's side: a block, or a setting that turns mentions off.
- **Edits.**
  Lobsters and GitHub notify for a name added by an edit; the once-per-**Comment** key keeps an edit from notifying the same person again.

## 4. Spam: limits on new accounts, links, and ordering by votes

### Limits on how much and how fast

- **Lobsters** has no per-day count on comments.
  It has a "thread speed limit" on replies only: a user who already commented in the same thread within the last `2 + flags on the ancestors + own flags there` minutes is refused with the wait stated; top-level comments and moderators are exempt, and a preview is not limited ([`comment.rb` `breaks_speed_limit?`, L271-L296](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/comment.rb#L271-L296)).
  Requests are also throttled per IP address, 4 a second down to 400 an hour ([`rack_attack.rb` L33-L36](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/config/initializers/rack_attack.rb#L33-L36)).
- **Hacker News**, in the Arc source: an account that is new or has under 2 karma may not have more than 10 items in 180 minutes when commenting (1 when submitting a story), counted over items by that user or from that IP address, and answered with "You're submitting too fast"; the switch is off by default with the note "Turn this on when spam becomes a problem" (`oversubmitting`, L1522-L1537).
  The live site's limits are not published; the FAQ names only "anti-abuse software".
- **Old Reddit**: after each comment a timer of `RL_RESET_MINUTES = 10` is set for the user and the IP address, and the next comment before it expires is refused with the time left.
  The timer does not apply once the user has at least 1 comment karma in that subreddit (`MIN_RATE_LIMIT_COMMENT_KARMA`), nor to the author commenting under their own text post ([`api.py` L2038 and L2104-L2117, L2171-L2173](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/controllers/api.py#L2034-L2180), [`subreddit.py` `should_ratelimit`, L872-L886](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/models/subreddit.py#L872-L886), [`example.ini` L420 and L440-L442](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/example.ini#L411-L442)).
  A comment is at most 10,000 characters.
- **Discourse**, by default: 5 seconds between posts, 30 seconds for a new user; a new user may make 10 replies in their first day and 3 replies in one topic; the same text may not be posted again within 5 minutes (`rate_limit_create_post`, `rate_limit_new_user_create_post`, `max_replies_in_first_day`, `newuser_max_replies_per_topic`, `unique_posts_mins`, [`site_settings.yml` L1620-L1622 and L3484-L3526](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/config/site_settings.yml#L3484-L3526), [`post_validator.rb` L89-L105](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/lib/validators/post_validator.rb#L89-L105)).

### What a new account may not do

- **Lobsters**: sign-up needs an invitation, and each user is shown in a public tree under whoever invited them.
  A user is "new" for 70 days: shown in green, unable to flag, to invite or to suggest edits, and restricted in what stories they may submit; flagging a comment also needs 50 karma ([`user.rb` L180-L195 and L327-L350](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/user.rb#L180-L350)).
  Nothing restricts a new user's comments as such.
- **Hacker News**: "Green indicates a new account"; down arrows and the flag and vouch links appear only above karma thresholds ([FAQ](https://news.ycombinator.com/newsfaq.html)).
  In the Arc source a user is a "noob" for their first day (L634-L635), there are pages listing only the stories and comments of new accounts for others to check (`noobstories`, `noobcomments`, L870-L881), a comment by a user who is ignored or below -20 karma is stored already dead, visible only to its author and to those who opted in (`bad-user`, L2000-L2005; `cansee`, L356-L360), and a comment matching a list of banned strings is killed or gets its author ignored (`comment-ban-test`, L1638-L1642).
- **Discourse**: beyond the limits above, a new user's post may hold 2 links and 2 mentions (`newuser_max_links`, `newuser_max_mentions_per_post`); a setting `newuser_spam_host_threshold`, 3 by default, also counts the hosts a new user links to.

### Links in Comments

- **Lobsters**: every link in a comment gets `rel="ugc"`, images become plain links, headings become bold, and each link is also stored in a `links` table ([`markdowner.rb`](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/extras/markdowner.rb), [`comment.rb` `parsed_links`, L505-L521](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/comment.rb#L505-L521)).
  There is no limit on the number of links.
- **Hacker News**: "Urls become links" in comments ([formatting page](https://news.ycombinator.com/formatdoc)); the links in the comments fetched on 2026-12-28 all carried `rel="nofollow"`, and the Arc source's Markdown adds it to every link (`app.arc` L459).
  In the Arc source a story's own link loses `nofollow` once its score passes a threshold (`news.arc` L1018-L1019); there is no such rule for comments.
- **Old Reddit**: a comment's links are `nofollow` only when the comment, its post or its author is marked as spam, and never for the viewer's own comment ([`link.py` `update_nofollow`, L1581-L1590](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/models/link.py#L1581-L1590)).
- **Discourse**: `add_rel_nofollow_to_user_content` is on by default, a new user is held to 2 links per post, and posting links at all can be reserved to chosen groups, by default open to everyone ([`site_settings.yml` L1654-L1656, L2987-L2993, L3391](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/config/site_settings.yml#L1654-L1656), [`post_validator.rb` L185-L196 and L273-L283](https://github.com/discourse/discourse/blob/bc4f124a796de19a9f7cb7d450c0c119ceff82d2/lib/validators/post_validator.rb#L185-L283)).

### Ordering a thread by votes

- **Old Reddit**'s default order for comments is "confidence", shown as "best": the lower bound of the Wilson score interval, at 80% confidence, on the share of upvotes among all votes; "top" (score), "new", "old", "controversial" and "qa" are the alternatives ([`_sorts.pyx` L70-L85](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/lib/db/_sorts.pyx#L70-L85), [`menus.py` L579-L583](https://github.com/reddit-archive/reddit/blob/753b17407e9a9dca09558526805922de24133d53/r2/r2/lib/menus.py#L579-L583)).
  It ignores time, so an old comment with a few votes is not buried by a new one.
- **Lobsters** copies that formula, citing Reddit's file, with a comment's flags as the downvotes; the value is stored on the comment and recomputed on each vote, and siblings are ordered by `confidence desc, id` in the query, so the order is fixed and has no menu ([`comment.rb` `confidence_for`, L250-L269, and `story_threads`, L604-L625](https://github.com/lobsters/lobsters/blob/3e3dd89f56a794515c5d1ae2d9c62aa621fce9b9/app/models/comment.rb#L250-L269)).
  It hides the score of a comment between -2 and 4 points (`SCORE_RANGE_TO_HIDE`, L117).
- **Hacker News** orders siblings by the formula that ranks stories, `(score - 1)^0.8 / (age in hours + 2)^1.8`, so votes count and a newer comment starts near the top and sinks: "Comments in threads are ranked the same way" ([FAQ](https://news.ycombinator.com/newsfaq.html); `frontpage-rank`, L270-L273, and `display-subcomments`, L2029-L2031).
  A comment's score is shown only to its author on the live site.
- **Discourse** does not order by votes: a topic is chronological.

### Trade-offs

- **A timer between Comments** (old Reddit's 10 minutes, Discourse's 5 or 30 seconds, Lobsters' 2 minutes or more inside one thread) needs only the time of the **Member's** last **Comment**, which the rows already hold ([ADR 0019](../adr/0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
  A long timer stops a conversation; Lobsters applies it to **Replies** in one thread only and lengthens it where there are flags, and old Reddit lifts it after one upvote.
- **A count per window** (Hacker News' 10 in 3 hours, Discourse's 10 in the first day and 3 per topic) bounds a flood to something a person can clean up, which is the purpose ADR 0019 states, and is also countable from the rows as long as a removed **Comment** leaves something to count.
- **A stricter first day** (Discourse, Hacker News' noob, Lobsters' 70 days) matches what ADR 0019 already does for **Posts**.
  The looser rules that reputation buys elsewhere (karma thresholds) were turned down in ADR 0019 as more to build and explain.
- **Limits per IP address** appear on every site (Lobsters' throttle, Reddit's `rate_ip`, the Arc source's `_!ip`); ADR 0019 chose against a per-client cap because many people here share one address.
- **Refusing a repeat** of the same text (Lobsters accepts it silently and shows the first; Discourse refuses within 5 minutes) is the double-click rule ADR 0019 has for **Posts**.
- **Links.**
  `rel="ugc"` or `nofollow` on every link (Lobsters, Hacker News, Discourse) removes the search-ranking reward for link spam at no cost to readers; old Reddit's rule, lifting it for content not marked as spam, needs a spam mark this site does not have.
  A cap on links for new accounts (Discourse) blocks the commonest spam shape and also the newcomer who pastes two sources.
  Not turning addresses into links at all is not something any of these sites does in comments; Hacker News does it for the text of a submission, "to prevent people from submitting a link with their comments in a privileged position".
- **Hiding instead of refusing** (Hacker News' dead comments, visible only to their author) and **votes against** (Reddit, Hacker News, Lobsters' flags, all of which fold or fade low comments) are the sites' main defence once a **Comment** is stored.
  Both are outside this map: a **Vote** is positive only and there is no review queue, so the **Report** and the command line carry that load here.
- **Ordering with positive Votes only.**
  The confidence formula needs votes against to say anything: with none, its value rises with the count alone and gives the same order as the plain count.
  So here the choices reduce to: by count of **Votes**, where the first **Comments** collect **Votes** because they are seen first and stay on top; by count decayed with age (Hacker News), which gives a new **Comment** a turn at the top but makes the order move between visits, breaks stable paging and needs the rank computed at read time; or by time, oldest or newest first (Discourse), which is stable, makes a redirect to a new **Comment** trivial, and leaves **Votes** as a number beside each **Comment**.
  Any order by **Votes** changes on every **Vote**, which matters only if the thread is paged by number (section 2).
- **Showing the count.**
  Lobsters hides low scores and Hacker News hides them all to keep **Votes** from following **Votes**; Reddit shows them.

## Unverified or open

- **Hacker News today.**
  Its current source is not public; everything said of the live site comes from the FAQ, the formatting page and four thread pages fetched logged out on 2026-12-28.
  I could not post, so where the live site sends a **Member** after a reply, and what a refused comment looks like, are inferred from the `goto` value of the reply link and from the Arc source, not observed.
  I did not find a thread that is paged; I believe very large ones get a "More" link, but the largest I fetched (920 comments) was not, so I cannot state the threshold or confirm that it exists.
  The live site's limits on new accounts and its reply delay today are unpublished.
- **Lobsters' old profile links.**
  I read that the profile is looked up by current username and found no redirect for a former one, but I did not test a renamed user's old address on the live site.
  Whether its lookups of usernames are case-insensitive depends on the database collation, which I did not check.
- **Lobsters with JavaScript off, in a browser.**
  The no-JavaScript paths are read from the controller's `request.xhr?` branches and the templates, not exercised in a browser.
- **Old Reddit's `/u/` auto-link** lives in its Markdown library, snudown, outside the repository read; I relied on the docstring of `extract_user_mentions`, which describes it.
  The values in `example.ini` are the defaults shipped with the code, not necessarily what reddit.com ran.
- **Old Reddit renames.**
  I found no rename endpoint but did not prove there is none.
- **Discourse defaults** are those of `site_settings.yml`; a given forum may have changed them.
  That it never orders a topic by votes is stated from its chronological topic view, not from a search of its plugins, and I did not read what `newuser_spam_host_threshold` does when it is reached.
- **GitHub** documents no cap on **Mentions** per comment and does not say what happens to the text of an old mention after a rename or a deleted account; I found no primary source for either, and its code is closed.
- **None of the sites erases a person on departure**, so none is evidence for what a **Mention** of a **Member** who left should show under [ADR 0017](../adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md).
