import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { CommentBody } from "@/components/comment-body";
import { PageLinks } from "@/components/page-links";
import {
  type Comment,
  commentAnchor,
  type CommentedPost,
  THREAD_ANCHOR,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { commentReportFormPath } from "@/lib/api/reports";

/** The Post whose page shows the thread. */
type ThreadPost = CommentedPost & { hidden: boolean };

/**
 * One page of the thread at the foot of a Post's page: how many Comments it has, those of the page
 * oldest first, each with its Replies indented under it, and the page links. A removed Comment with
 * a Reply in view is a line in its place, with no name, Avatar, date or action, and so is a Hidden
 * one, to everyone but its own Member. A Post with no Comments shows no thread at all.
 */
export async function CommentThread({
  post,
  thread,
}: {
  post: ThreadPost;
  thread: ThreadPage;
}) {
  if (thread.comments.length === 0) return null;
  const t = await getTranslations("CommentThread");
  const { page } = thread;
  return (
    <section
      className="comment-thread"
      id={THREAD_ANCHOR}
      aria-labelledby="comentarios-titulo"
    >
      <h2 id="comentarios-titulo">
        {t("title", { count: thread.commentCount })}
      </h2>
      <ol className="comments">
        {thread.comments.map((place) => (
          <li key={place.number} id={commentAnchor(place.number)}>
            {place.kind === "comment" ? (
              <CommentInThread post={post} page={page} comment={place} />
            ) : (
              <p className="comment-gone">{t(place.kind)}</p>
            )}
            {place.replies.length > 0 && (
              <ol className="replies">
                {place.replies.map((reply) => (
                  <li key={reply.number} id={commentAnchor(reply.number)}>
                    <CommentInThread post={post} page={page} comment={reply} />
                  </li>
                ))}
              </ol>
            )}
          </li>
        ))}
      </ol>
      <PageLinks
        page={page}
        last={thread.totalPages}
        pathOf={(to) => `${threadPath(post, to)}#${THREAD_ANCHOR}`}
      />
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
}: {
  post: ThreadPost;
  page: number;
  comment: Comment;
}) {
  const t = await getTranslations("CommentThread");
  return (
    <>
      <CommentBody post={post} page={page} comment={comment} />
      {!post.hidden && !comment.hidden && (
        <p className="comment-actions">
          {/* Not fetched ahead: a page may hold hundreds, and few are ever followed. */}
          <Link
            href={commentReportFormPath(post, comment.number)}
            prefetch={false}
          >
            {t("report")}
          </Link>
        </p>
      )}
    </>
  );
}
