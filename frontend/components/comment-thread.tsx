import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CommentBody } from "@/components/comment-body";
import {
  type ClosedBecause,
  closedInWords,
  COMMENT_VOTE_ERRORS,
  LogInToComment,
  LogInToReply,
  NewCommentForm,
  refusedInThread,
  ReplyForm,
} from "@/components/comment-forms";
import { OrderNav } from "@/components/order-links";
import { PageLinks } from "@/components/page-links";
import { VotePill } from "@/components/vote-pill";
import { VoteRefusedNotice } from "@/components/vote-refused-notice";
import {
  type Comment,
  commentAnchor,
  commentEditFormPath,
  type CommentNoticeCode,
  commentRemovalFormPath,
  type CommentedPost,
  type CommentingState,
  logInToReplyPath,
  THREAD_ANCHOR,
  type ThreadOrder,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { commentReportFormPath } from "@/lib/api/reports";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import type { Query } from "@/lib/typed-in-query";

/** What the thread says of a Comment or a Reply just written, edited or removed. */
export const COMMENT_NOTICES = {
  "comentario-publicado": "notices.written",
  "respuesta-publicada": "notices.replyWritten",
  "comentario-editado": "notices.edited",
  "comentario-eliminado": "notices.removed",
} as const satisfies OutcomeCopy<CommentNoticeCode>;

/** The Post whose page shows the thread. */
type ThreadPost = CommentedPost & { hidden: boolean };

type ThreadPlace = ThreadPage["comments"][number];

// What becomes of a Reply sent to a Comment in `place`, or to one of its Replies: "open" to one more;
// "full", with 100; or "none", offered to nobody, under the line in the place of a Hidden Comment, or
// under that Comment as its own Member reads it.
function repliesTakenAt(place: ThreadPlace): "open" | "full" | "none" {
  if (place.kind === "unavailable") return "none";
  if (place.kind === "comment" && place.hidden) return "none";
  return place.takesReplies ? "open" : "full";
}

// The numbers of the Comments and the Replies of the page that are answered from a place of their
// own. A Hidden Reply, which only its own Member is sent, is not.
function answerableIn(comments: ThreadPlace[]): Set<number> {
  return new Set(
    comments
      .filter((place) => repliesTakenAt(place) !== "none")
      .flatMap((place) => [
        ...(place.kind === "comment" ? [place.number] : []),
        ...place.replies.filter((reply) => !reply.hidden).map(numberOf),
      ]),
  );
}

function numberOf({ number }: Comment): number {
  return number;
}

// What closes a form, the first in the order the API judges a Comment: a block, the Post being Hidden,
// the Comment in `place` being full, and the limits. An older consent, which the API judges before them
// all, comes after a Hidden Post, where accepting the Privacy notice would open no form. Null when
// nothing does. The form at the end is in no place, and `commenting` is null for nobody logged in.
function whatCloses(
  { hidden }: ThreadPost,
  commenting: CommentingState | null,
  place: ThreadPlace | null,
): ClosedBecause | null {
  const refusal = commenting?.refusal ?? null;
  if (refusal === "blocked") return refusal;
  if (hidden) return "hiddenPost";
  if (refusal === "consentNotCurrent") return refusal;
  if (place !== null && repliesTakenAt(place) === "full") return "full";
  return refusal;
}

/**
 * One page of the thread at the foot of a Post's page: how many Comments it has, the links to its two
 * orders once anything stands in it, a line in the place of a Comment included, that one was just
 * written, edited or removed, or that a Blocked Member's Vote on one was not counted, those of the
 * page in the order the API answers, each with its Replies indented under it, the page links, and the
 * form that writes one. Its page links, its dates and its forms keep that order; the links to log in
 * and to a page about one Comment, which return in the default one, do not. A Post with no Comments
 * shows the form too. A removed Comment with a Reply in view is a line in its place, with no name,
 * Avatar, date or action, and so is a Hidden one, to everyone but its own Member.
 *
 * Under each Comment anyone may read stands its pill, whatever closes the forms: pressing it is what
 * tells a Blocked Member, or one on an older consent, that no Vote was cast.
 *
 * "Responder" under each Comment unfolds the form that answers it. A block, a limit and a Comment with
 * 100 Replies put their sentence in the place of each form they close. To a Member on an older consent,
 * who reads the page of a Post they posted, the one at the end asks to accept the Privacy notice in
 * force, and no form stands under a Comment. To nobody logged in, the form at
 * the end is "Entra para comentar" and "Responder" a link, which lead to log in and back; a Comment
 * with 100 Replies shows its sentence to them too, since logging in would change nothing. `query` is
 * the page's, where the API says what became of what was sent.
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
  const { page, order, commenting } = thread;
  const notice = readOutcome(COMMENT_NOTICES, query.aviso).copy;
  // Only somebody logged in can have pressed a pill.
  const voteError =
    commenting && readOutcome(COMMENT_VOTE_ERRORS, query.error).copy;
  const answerable = answerableIn(thread.comments);
  const refused =
    commenting && (await refusedInThread(query, post, answerable));

  // What a form is told, or null when it has no place: under a Hidden Post, and under a Comment for a
  // Member on an older consent, where only a text that was refused still has to come back.
  const formAt = async (answered: number | null, place: ThreadPlace | null) => {
    const cameBack = refused?.answered === answered ? refused : null;
    const placeless =
      post.hidden ||
      (answered !== null && commenting?.refusal === "consentNotCurrent");
    if (placeless && cameBack === null) return null;
    const closed = whatCloses(post, commenting, place);
    return {
      post,
      page,
      order,
      closed: closed && (await closedInWords(closed, commenting?.wait ?? null)),
      refused: cameBack,
    };
  };
  const pill = (comment: Comment) => {
    // The API tells no count where nobody votes: a Hidden Comment, and any under a Hidden Post.
    if (comment.votes === null) return null;
    return (
      <VotePill
        kind="Comment"
        on={{ ...comment, votes: comment.votes }}
        loggedIn={commenting !== null}
        from={{ orden: order }}
        loginPath={logInToReplyPath(post, comment.number)}
      />
    );
  };
  const replyForm = async (number: number, place: ThreadPlace) => {
    if (!answerable.has(number)) return null;
    if (commenting === null && repliesTakenAt(place) === "open") {
      return <LogInToReply post={post} number={number} />;
    }
    const form = await formAt(number, place);
    return form && <ReplyForm number={number} {...form} />;
  };
  const newCommentForm = async () => {
    if (commenting === null) return <LogInToComment post={post} />;
    const form = await formAt(null, null);
    return form && <NewCommentForm {...form} />;
  };

  // Another order has other Comments on each page, so each link leads to its first.
  const orderLink = (to: ThreadOrder, words: string) => ({
    href: `${threadPath(post, 1, to)}#${THREAD_ANCHOR}`,
    words,
    current: to === order,
  });

  return (
    <section
      className="comment-thread"
      id={THREAD_ANCHOR}
      aria-labelledby="comentarios-titulo"
    >
      <h2 id="comentarios-titulo">
        {t("title", { count: thread.commentCount })}
      </h2>
      {thread.comments.length > 0 && (
        <OrderNav
          label={t("order.label")}
          links={[
            orderLink("votos", t("order.mostVoted")),
            orderLink("recientes", t("order.newest")),
          ]}
        />
      )}
      {notice !== null && (
        <p className="form-status" role="status">
          {t(notice)}
        </p>
      )}
      {voteError !== null && <VoteRefusedNotice copy={voteError} />}
      {thread.comments.length > 0 && (
        <ol className="comments">
          {thread.comments.map((place) => (
            <li key={place.number} id={commentAnchor(place.number)}>
              {place.kind === "comment" ? (
                <CommentInThread
                  post={post}
                  page={page}
                  order={order}
                  comment={place}
                  pill={pill(place)}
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
                        order={order}
                        comment={reply}
                        pill={pill(reply)}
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
        pathOf={(to) => `${threadPath(post, to, order)}#${THREAD_ANCHOR}`}
      />
      {await newCommentForm()}
    </section>
  );
}

// A Comment or a Reply of the thread, with what may be done with it. A Hidden one, or one under a
// Hidden Post, which only its own Member or the Post's poster reads, offers no pill, no Report and no
// edit: the API takes none of them. "Editar" shows to a Blocked Member too, as on a Post: its page says the block.
// "Eliminar" stands under each of the reader's own, whatever its state.
async function CommentInThread({
  post,
  page,
  order,
  comment,
  pill,
  replyForm,
}: {
  post: ThreadPost;
  page: number;
  order: ThreadOrder;
  comment: Comment;
  pill: ReactNode;
  replyForm: Promise<ReactNode>;
}) {
  const [t, form] = await Promise.all([
    getTranslations("CommentThread"),
    replyForm,
  ]);
  const reportable = !post.hidden && !comment.hidden;
  const editable = reportable && comment.postedByMe;
  return (
    <>
      <CommentBody post={post} page={page} order={order} comment={comment} />
      {(pill !== null || form !== null || reportable || comment.postedByMe) && (
        <div className="comment-actions">
          {pill}
          {form}
          {/* None is fetched ahead: a page may hold hundreds, and few are ever followed. */}
          {editable && (
            <Link
              href={commentEditFormPath(post, comment.number)}
              prefetch={false}
            >
              {t("edit")}
            </Link>
          )}
          {comment.postedByMe && (
            <Link
              href={commentRemovalFormPath(post, comment.number)}
              prefetch={false}
            >
              {t("remove")}
            </Link>
          )}
          {reportable && (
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
