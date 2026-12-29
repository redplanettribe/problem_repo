import { notFound, permanentRedirect, redirect } from "next/navigation";
import { cache } from "react";
import {
  type Comment,
  type CommentedPost,
  commentInThreadPath,
  commentPath,
  readComment,
  readThread,
  type SingleComment,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { commentReportFormPath } from "@/lib/api/reports";
import { pageNumber } from "@/lib/page-number";
import { postNumberIn, publicNumberIn } from "@/lib/post-number";
import { problemAt } from "@/lib/problem-address";
import { solutionAt } from "@/lib/solution-address";

/**
 * The page of the thread of `post` that a `pagina` in the query names, or the 404 page when it is
 * no page number, as in the lists.
 *
 * A page past the last leads to the last one instead of the 404 page, since a removal can shorten
 * a thread under a link somebody kept. That redirect names no fragment, so a browser keeps the
 * one it had, which finds its Comment again when it moved to the last page. Both are thrown before
 * anything renders, so they are the response's real status.
 */
export async function threadAt(
  post: CommentedPost,
  pagina: string | string[] | undefined,
): Promise<ThreadPage> {
  const page = pageNumber(pagina);
  const thread = await readThread(post, page);
  // Hidden or Removed since its Post was read a moment ago.
  if (!thread) notFound();
  if (page > thread.totalPages) redirect(threadPath(post, thread.totalPages));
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

/** A Comment anyone may report, where it is read now, and the title or the name of its Post. */
export type ReportableComment = {
  post: CommentedPost;
  postTitle: string;
  page: number;
  comment: Comment;
};

/**
 * The Comment a Report form is for, at the address `commentAt` reads followed by /reportar; read once
 * per request for the metadata and the page.
 *
 * It is one anyone may see: a Hidden one, which its own Member reads, and one under a Hidden Post,
 * which whoever posted that reads, have no Report form, as the API takes no Report of either, so
 * they are the 404 page. An outdated slug answers 308, as on the form of a Post.
 */
export const reportableCommentAt = cache(
  async (
    kind: CommentedPost["kind"],
    postSegment: string,
    commentSegment: string,
  ): Promise<ReportableComment> => {
    const { post, page, number } = await commentAt(
      kind,
      postSegment,
      commentSegment,
      commentReportFormPath,
    );
    const formPath = () => commentReportFormPath(post, number);
    const [{ hidden, title }, thread] = await Promise.all([
      postAt(kind, postSegment, formPath),
      // The read of one Comment has its text alone; its page has who wrote it and when.
      readThread(post, page),
    ]);
    const comment = thread?.comments
      .flatMap((place) =>
        place.kind === "comment" ? [place, ...place.replies] : place.replies,
      )
      .find((shown) => shown.number === number);
    if (hidden || !comment || comment.hidden) notFound();
    return { post, postTitle: title, page, comment };
  },
);
