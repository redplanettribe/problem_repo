import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CommentBody } from "@/components/comment-body";
import {
  type ClosedBecause,
  closedInWords,
  NewCommentForm,
  refusedInThread,
  ReplyForm,
} from "@/components/comment-forms";
import { PageLinks } from "@/components/page-links";
import {
  type Comment,
  commentAnchor,
  type CommentNoticeCode,
  type CommentedPost,
  type CommentingState,
  THREAD_ANCHOR,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { commentReportFormPath } from "@/lib/api/reports";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import type { Query } from "@/lib/typed-in-query";

/** What the thread says of a Comment or a Reply just written. */
export const COMMENT_NOTICES = {
  "comentario-publicado": "notices.written",
  "respuesta-publicada": "notices.replyWritten",
} as const satisfies OutcomeCopy<CommentNoticeCode>;

/** The Post whose page shows the thread. */
type ThreadPost = CommentedPost & { hidden: boolean };

type ThreadPlace = ThreadPage["comments"][number];

// Why no Reply can be sent to a Comment in `place`, "full" with 100 of them; null when one can; or
// "none" where nothing offers it, whoever asks: the line in the place of a Hidden Comment, and that
// Comment to its own Member, with every Reply under it. Under the line of a removed one, its Replies
// take more.
function closedPlace(place: ThreadPlace): "none" | "full" | null {
  if (place.kind === "unavailable") return "none";
  if (place.kind === "comment" && place.hidden) return "none";
  return place.takesReplies ? null : "full";
}

// The numbers of the Comments and the Replies of the page that are answered from a place of their
// own. A Hidden Reply, which only its own Member is sent, is not.
function answerableIn(comments: ThreadPlace[]): Set<number> {
  return new Set(
    comments
      .filter((place) => closedPlace(place) !== "none")
      .flatMap((place) => [
        ...(place.kind === "comment" ? [place.number] : []),
        ...place.replies.filter((reply) => !reply.hidden).map(numberOf),
      ]),
  );
}

function numberOf({ number }: Comment): number {
  return number;
}

// What closes a form, the first in the order the API judges a Comment: a block, the Comment
// answered being full, and the limits. Null when nothing does.
function closedBecause(
  { hidden }: ThreadPost,
  { refusal }: CommentingState,
  full: boolean,
): ClosedBecause | null {
  if (hidden) return "hiddenPost";
  if (full && refusal !== "blocked") return "full";
  return refusal;
}

/**
 * One page of the thread at the foot of a Post's page: how many Comments it has, that one was just
 * written, those of the page oldest first, each with its Replies indented under it, the page links,
 * and the form that writes one, which a Post with no Comments shows too. A removed Comment with a
 * Reply in view is a line in its place, with no name, Avatar, date or action, and so is a Hidden one,
 * to everyone but its own Member.
 *
 * "Responder" under each Comment unfolds the form that answers it. A block, a limit and a Comment with
 * 100 Replies put their sentence in the place of each form they close. `query` is the page's, where
 * the API says what became of what was sent.
 */
export async function CommentThread({
  post,
  thread,
  query,
}: {
  post: ThreadPost;
  thread: ThreadPage;
  query: Query;
}) {
  const t = await getTranslations("CommentThread");
  const { page, commenting } = thread;
  const notice = readOutcome(COMMENT_NOTICES, query.aviso).copy;
  const answerable = answerableIn(thread.comments);
  const refused =
    commenting && (await refusedInThread(query, post, answerable));

  // What a form is told, or null when it has no place: to nobody logged in, and under a Hidden Post,
  // where only a text sent before it was Hidden, and refused for it, still has to come back.
  const formAt = async (answered: number | null, full: boolean) => {
    if (commenting === null) return null;
    const cameBack = refused?.answered === answered ? refused : null;
    if (post.hidden && cameBack === null) return null;
    const closed = closedBecause(post, commenting, full);
    return {
      post,
      page,
      closed: closed && (await closedInWords(closed, commenting.wait)),
      refused: cameBack,
    };
  };
  const replyForm = async (number: number, place: ThreadPlace) => {
    if (!answerable.has(number)) return null;
    const form = await formAt(number, closedPlace(place) === "full");
    return form && <ReplyForm number={number} {...form} />;
  };
  const newCommentForm = await formAt(null, false);

  return (
    <section
      className="comment-thread"
      id={THREAD_ANCHOR}
      aria-labelledby="comentarios-titulo"
    >
      <h2 id="comentarios-titulo">
        {t("title", { count: thread.commentCount })}
      </h2>
      {notice !== null && (
        <p className="form-status" role="status">
          {t(notice)}
        </p>
      )}
      {thread.comments.length > 0 && (
        <ol className="comments">
          {thread.comments.map((place) => (
            <li key={place.number} id={commentAnchor(place.number)}>
              {place.kind === "comment" ? (
                <CommentInThread
                  post={post}
                  page={page}
                  comment={place}
                  replyForm={replyForm(place.number, place)}
                />
              ) : (
                <p className="comment-gone">{t(place.kind)}</p>
              )}
              {place.replies.length > 0 && (
                <ol className="replies">
                  {place.replies.map((reply) => (
                    <li key={reply.number} id={commentAnchor(reply.number)}>
                      <CommentInThread
                        post={post}
                        page={page}
                        comment={reply}
                        replyForm={replyForm(reply.number, place)}
                      />
                    </li>
                  ))}
                </ol>
              )}
            </li>
          ))}
        </ol>
      )}
      <PageLinks
        page={page}
        last={thread.totalPages}
        pathOf={(to) => `${threadPath(post, to)}#${THREAD_ANCHOR}`}
      />
      {newCommentForm && <NewCommentForm {...newCommentForm} />}
    </section>
  );
}

// A Comment or a Reply of the thread, with what may be done with it. A Hidden one, or one under a
// Hidden Post, which only its own Member or the Post's poster reads, offers no Report: the API takes
// none of it.
async function CommentInThread({
  post,
  page,
  comment,
  replyForm,
}: {
  post: ThreadPost;
  page: number;
  comment: Comment;
  replyForm: Promise<ReactNode>;
}) {
  const [t, answer] = await Promise.all([
    getTranslations("CommentThread"),
    replyForm,
  ]);
  const reportable = !post.hidden && !comment.hidden;
  return (
    <>
      <CommentBody post={post} page={page} comment={comment} />
      {(answer !== null || reportable) && (
        <div className="comment-actions">
          {answer}
          {reportable && (
            // Not fetched ahead: a page may hold hundreds, and few are ever followed.
            <Link
              href={commentReportFormPath(post, comment.number)}
              prefetch={false}
            >
              {t("report")}
            </Link>
          )}
        </div>
      )}
    </>
  );
}
