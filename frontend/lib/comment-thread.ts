import { notFound, permanentRedirect, redirect } from "next/navigation";
import { cache } from "react";
import {
  type Comment,
  type CommentedPost,
  commentEditFormPath,
  commentInThreadPath,
  commentPath,
  commentRemovalFormPath,
  DEFAULT_THREAD_ORDER,
  logInToReplyPath,
  readComment,
  readThread,
  type SingleComment,
  type ThreadOrder,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { currentMember } from "@/lib/api/members";
import { commentReportFormPath } from "@/lib/api/reports";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { pageNumber } from "@/lib/page-number";
import { postNumberIn, publicNumberIn } from "@/lib/post-number";
import { problemAt } from "@/lib/problem-address";
import { solutionAt } from "@/lib/solution-address";
import type { Query } from "@/lib/typed-in-query";

// The order an `orden` in the query names: newest first for `recientes`, and the default for any other.
function threadOrderOf(orden: Query[string]): ThreadOrder {
  return orden === "recientes" ? orden : DEFAULT_THREAD_ORDER;
}

/**
 * The page of the thread of `post` that `query` names, a `pagina` in the order of its `orden`, or the
 * 404 page when it is no page number, as in the lists.
 *
 * A page past the last leads to the last one in the same order instead of the 404 page, since a
 * removal can shorten a thread under a link somebody kept. That redirect names no fragment, so a
 * browser keeps the one it had, which finds its Comment again when it moved to the last page. Both are
 * thrown before anything renders, so they are the response's real status.
 */
export async function threadAt(
  post: CommentedPost,
  query: Query,
): Promise<ThreadPage> {
  const page = pageNumber(query.pagina);
  const thread = await readThread(post, page, threadOrderOf(query.orden));
  // Hidden or Removed since its Post was read a moment ago.
  if (!thread) notFound();
  if (page > thread.totalPages) {
    redirect(threadPath(post, thread.totalPages, thread.order));
  }
  return thread;
}

/**
 * How many Comments, Replies included, go with `post` when it is removed, or the 404 page when it
 * went meanwhile. It is the count its thread shows everyone, so a Hidden one, which goes too, is
 * left out: whoever posted the Post is not told of it.
 */
export async function commentsGoingWith(
  post: Pick<CommentedPost, "kind" | "number">,
): Promise<number> {
  const thread = await readThread(post, 1);
  if (!thread) notFound();
  return thread.commentCount;
}

/**
 * The Comment that the address of the Post of kind `kind` named by `postSegment`, followed by the
 * number `commentSegment` holds, is about, with that number (ADR 0029).
 *
 * An address that names another Post than the Comment's leads for good, as an outdated slug does, to
 * the same one under the right Post, which never changes: `pathOf` builds it. The slug is not looked
 * at. Anything the person asking cannot see is the 404 page, the same as a number never given.
 */
async function commentAt(
  kind: CommentedPost["kind"],
  postSegment: string,
  commentSegment: string,
  pathOf: (post: CommentedPost, number: number) => string,
): Promise<SingleComment & { number: number }> {
  const postNumber = postNumberIn(postSegment);
  const number = publicNumberIn(commentSegment);
  if (postNumber === null || number === null) notFound();
  const comment = await readComment(number);
  if (!comment) notFound();
  const { post } = comment;
  if (post.kind !== kind || post.number !== postNumber) {
    permanentRedirect(pathOf(post, number));
  }
  return { ...comment, number };
}

/**
 * Sends the browser from a Comment's own address, read as `commentAt` does, to where the Comment is
 * read. It never returns.
 *
 * The page of the thread can change, so the redirect to it is temporary, and it writes the current
 * slug whichever the address had.
 */
export async function redirectToComment(
  kind: CommentedPost["kind"],
  postSegment: string,
  commentSegment: string,
): Promise<never> {
  const { post, page, number } = await commentAt(
    kind,
    postSegment,
    commentSegment,
    commentPath,
  );
  redirect(commentInThreadPath(post, page, number));
}

// The title or the name of the Post of kind `kind` that `segment` names, and whether it is Hidden.
async function postAt(
  kind: CommentedPost["kind"],
  segment: string,
  currentPath: () => string,
): Promise<{ title: string; hidden: boolean }> {
  if (kind === "problem") return problemAt(segment, currentPath);
  const { name, hidden } = await solutionAt(segment, currentPath);
  return { title: name, hidden };
}

/** A Comment a page of its own is about, where it is read now, and its Post. */
type CommentShown = {
  post: CommentedPost;
  /** The title of its Problem or the name of its Solution. */
  postTitle: string;
  postHidden: boolean;
  page: number;
  comment: Comment;
  /** How many Replies the person asking reads under it; a Reply has none. */
  replyCount: number;
  /** How many Votes are stored on it, which only its own Member is told: null to anyone else. */
  storedVotes: number | null;
  /** Whether the person asking may write, as the thread says it. */
  commenting: ThreadPage["commenting"];
};

/**
 * The Comment that a page about it is for, at the address `commentAt` reads followed by what `pathOf`
 * adds, as the thread shows it to the person asking. An outdated slug answers 308, as on the pages of
 * a Post.
 */
async function commentShownAt(
  kind: CommentedPost["kind"],
  postSegment: string,
  commentSegment: string,
  pathOf: (post: CommentedPost, number: number) => string,
): Promise<CommentShown> {
  const { post, page, number, storedVotes } = await commentAt(
    kind,
    postSegment,
    commentSegment,
    pathOf,
  );
  const [{ hidden, title }, thread] = await Promise.all([
    postAt(kind, postSegment, () => pathOf(post, number)),
    // The read of one Comment has its text alone; its page has who wrote it and when.
    readThread(post, page),
  ]);
  const place = thread?.comments.find((one) =>
    [one, ...one.replies].some((shown) => shown.number === number),
  );
  const directlyUnderThePost =
    place?.kind === "comment" && place.number === number;
  const comment = directlyUnderThePost
    ? place
    : place?.replies.find((reply) => reply.number === number);
  if (!thread || !comment) notFound();
  return {
    post,
    postTitle: title,
    postHidden: hidden,
    page,
    comment,
    replyCount: directlyUnderThePost ? place.replies.length : 0,
    storedVotes,
    commenting: thread.commenting,
  };
}

/** A Comment anyone may report, where it is read now, and the title or the name of its Post. */
export type ReportableComment = Pick<
  CommentShown,
  "post" | "postTitle" | "page" | "comment"
>;

/**
 * The Comment a Report form is for, at its address followed by /reportar; read once per request for
 * the metadata and the page.
 *
 * It is one anyone may see: a Hidden one, which its own Member reads, and one under a Hidden Post,
 * which whoever posted that reads, have no Report form, as the API takes no Report of either, so
 * they are the 404 page.
 */
export const reportableCommentAt = cache(
  async (
    kind: CommentedPost["kind"],
    postSegment: string,
    commentSegment: string,
  ): Promise<ReportableComment> => {
    const { postHidden, ...reportable } = await commentShownAt(
      kind,
      postSegment,
      commentSegment,
      commentReportFormPath,
    );
    if (postHidden || reportable.comment.hidden) notFound();
    return reportable;
  },
);

/** A Comment of the Member asking, and what closes its edit form, or null when it is open. */
export type EditableComment = Pick<
  CommentShown,
  "post" | "page" | "comment"
> & {
  closed: "blocked" | "hiddenPost" | "hidden" | null;
};

// The first cause in the order the API judges an edit. No limit counts one, so none closes the form.
function whatClosesTheEdit({
  postHidden,
  comment,
  commenting,
}: CommentShown): EditableComment["closed"] {
  if (commenting?.refusal === "blocked") return "blocked";
  if (postHidden) return "hiddenPost";
  return comment.hidden ? "hidden" : null;
}

/**
 * The Comment an edit page is for, at its address followed by /editar; read once per request for the
 * metadata and the page.
 *
 * Only its own Member has one: anybody else's is the 404 page. Nobody logged in is sent to log in and
 * come back to the Comment, which then shows "Editar" if it is theirs. A Hidden one, and one under a
 * Hidden Post its Member still reads, have the page with no form, since a text sent before that comes
 * back to it.
 */
export const editableCommentAt = cache(
  async (
    kind: CommentedPost["kind"],
    postSegment: string,
    commentSegment: string,
  ): Promise<EditableComment> => {
    const [shown, member] = await Promise.all([
      commentShownAt(kind, postSegment, commentSegment, commentEditFormPath),
      currentMemberWithCurrentConsent(),
    ]);
    const { post, page, comment } = shown;
    if (!member) redirect(logInToReplyPath(post, comment.number));
    if (!comment.postedByMe) notFound();
    return { post, page, comment, closed: whatClosesTheEdit(shown) };
  },
);

/** A Comment of the Member asking, and how many Replies stay and Votes go when it is removed. */
export type RemovableComment = Pick<
  CommentShown,
  "post" | "page" | "comment" | "replyCount"
> & { storedVotes: number };

/**
 * The Comment that a confirmation page is for, at its address followed by /eliminar; read once per
 * request for the metadata and the page.
 *
 * Only its own Member has one, Hidden or not and Blocked or not, since removing only takes content off
 * the site (ADR 0020): anybody else's is the 404 page, to whoever posted the Post too. Nobody logged in
 * is sent to log in and come back to the Comment.
 *
 * The Member is read without asking for consent to the Privacy notice in force, as on the page that
 * removes a Post: the API removes for a Member on an older consent too.
 */
export const removableCommentAt = cache(
  async (
    kind: CommentedPost["kind"],
    postSegment: string,
    commentSegment: string,
  ): Promise<RemovableComment> => {
    const [shown, member] = await Promise.all([
      commentShownAt(kind, postSegment, commentSegment, commentRemovalFormPath),
      currentMember(),
    ]);
    const { post, page, comment, replyCount, storedVotes } = shown;
    if (!member) redirect(logInToReplyPath(post, comment.number));
    // The API tells its own Member the count, unless it was removed meanwhile.
    if (!comment.postedByMe || storedVotes === null) notFound();
    return { post, page, comment, replyCount, storedVotes };
  },
);
