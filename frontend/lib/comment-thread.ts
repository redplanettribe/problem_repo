import { notFound, permanentRedirect, redirect } from "next/navigation";
import {
  type CommentedPost,
  commentInThreadPath,
  commentPath,
  readComment,
  readThread,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { pageNumber } from "@/lib/page-number";
import { postNumberIn, publicNumberIn } from "@/lib/post-number";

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
 * Sends the browser from a Comment's own address (ADR 0029) to where the Comment is read: the
 * address of the Post of kind `kind` that `postSegment` names, followed by the number
 * `commentSegment` holds. It never returns.
 *
 * The page of the thread can change, so the redirect to it is temporary. An address that names
 * another Post than the Comment's leads for good, as an outdated slug does, to the same one under
 * the right Post, which never changes. A slug, outdated or missing, is not looked at: the redirect
 * writes the current one. Anything the person asking cannot see is the 404 page, the same as a
 * number never given.
 */
export async function redirectToComment(
  kind: CommentedPost["kind"],
  postSegment: string,
  commentSegment: string,
): Promise<never> {
  const postNumber = postNumberIn(postSegment);
  const number = publicNumberIn(commentSegment);
  if (postNumber === null || number === null) notFound();
  const comment = await readComment(number);
  if (!comment) notFound();
  const { post, page } = comment;
  if (post.kind !== kind || post.number !== postNumber) {
    permanentRedirect(commentPath(post, number));
  }
  redirect(commentInThreadPath(post, page, number));
}
