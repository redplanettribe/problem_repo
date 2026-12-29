import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { AvatarCircle } from "@/components/avatar-circle";
import { Lines, PARAGRAPH_BREAK } from "@/components/lines";
import { OutsideLink } from "@/components/outside-link";
import { PageLinks } from "@/components/page-links";
import {
  type Comment,
  commentAnchor,
  type CommentedPost,
  commentInThreadPath,
  type TextPiece,
  THREAD_ANCHOR,
  type ThreadPage,
  threadPath,
} from "@/lib/api/comments";
import { publicPagePath } from "@/lib/api/problems";
import { OPERATOR_EMAIL } from "@/lib/operator";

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
  post: CommentedPost;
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
              <CommentBody post={post} page={page} comment={place} />
            ) : (
              <p className="comment-gone">{t(place.kind)}</p>
            )}
            {place.replies.length > 0 && (
              <ol className="replies">
                {place.replies.map((reply) => (
                  <li key={reply.number} id={commentAnchor(reply.number)}>
                    <CommentBody post={post} page={page} comment={reply} />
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

// A Comment or a Reply, which read the same: who wrote it and when, and its text;
// and to its own Member, who alone is sent one, that it is Hidden.
async function CommentBody({
  post,
  page,
  comment,
}: {
  post: CommentedPost;
  page: number;
  comment: Comment;
}) {
  const [t, format] = await Promise.all([
    getTranslations("CommentThread"),
    getFormatter(),
  ]);
  const { number, postedBy, writtenAt, editedAt, hidden } = comment;
  const dateOf = (instant: string) =>
    format.dateTime(new Date(instant), { dateStyle: "long" });
  return (
    <>
      <p className="comment-byline">
        {postedBy === null ? (
          <span>{t("postedByNobody")}</span>
        ) : (
          <Link
            className="comment-member"
            href={publicPagePath(postedBy.usernameFolded)}
          >
            <AvatarCircle
              avatarKey={comment.avatarKey}
              username={postedBy.username}
              lazy
            />
            <span>{postedBy.username}</span>
          </Link>
        )}
        {comment.byThePoster && (
          <span className="comment-by-the-poster">
            {t("byThePoster", { post: post.kind })}
          </span>
        )}
        {/* A plain link: following a next/link to a fragment leaves `:target` as it was, so the
            Comment would not be outlined. */}
        <a href={commentInThreadPath(post, page, number)}>
          <time dateTime={writtenAt}>{dateOf(writtenAt)}</time>
        </a>
        {editedAt !== null && (
          <span>
            {t.rich("editedOn", {
              date: dateOf(editedAt),
              time: (chunks: ReactNode) => (
                <time dateTime={editedAt}>{chunks}</time>
              ),
            })}
          </span>
        )}
        {hidden && <span className="hidden-badge">{t("hidden")}</span>}
      </p>
      {hidden && (
        <p className="comment-hidden-notice">
          {t.rich("hiddenNotice", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
        </p>
      )}
      <CommentText text={comment.text} />
    </>
  );
}

// A Comment's text as its Member wrote it, in paragraphs as a description's, with its addresses as
// links.
function CommentText({ text }: { text: TextPiece[] }) {
  return (
    <div className="comment-text">
      {paragraphsOf(text).map((pieces, index) => (
        <p key={index}>
          {pieces.map((piece, pieceIndex) =>
            piece.kind === "link" ? (
              <OutsideLink key={pieceIndex} href={piece.text}>
                {piece.text}
              </OutsideLink>
            ) : (
              <Lines key={pieceIndex} text={piece.text} />
            ),
          )}
        </p>
      ))}
    </div>
  );
}

// The pieces of each paragraph of a text. Only a plain piece can hold a break, since an address
// holds no space.
function paragraphsOf(text: TextPiece[]): TextPiece[][] {
  const paragraphs: TextPiece[][] = [[]];
  for (const piece of text) {
    if (piece.kind === "link") {
      paragraphs.at(-1)?.push(piece);
      continue;
    }
    piece.text.split(PARAGRAPH_BREAK).forEach((part, index) => {
      if (index > 0) paragraphs.push([]);
      if (part !== "") paragraphs.at(-1)?.push({ kind: "plain", text: part });
    });
  }
  return paragraphs;
}
