import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { AvatarCircle } from "@/components/avatar-circle";
import { Lines, PARAGRAPH_BREAK } from "@/components/lines";
import { OutsideLink } from "@/components/outside-link";
import {
  type Comment,
  type CommentedPost,
  commentInThreadPath,
  type TextPiece,
  type ThreadOrder,
} from "@/lib/api/comments";
import { publicPagePath } from "@/lib/api/problems";
import { OPERATOR_EMAIL } from "@/lib/operator";

/**
 * A Comment or a Reply, which read the same, in its thread, on page `page` of it in `order`, or on a
 * page about it, which names no order: who wrote it and when, and its text; and to its own Member, who
 * alone is sent one, that it is Hidden.
 */
export async function CommentBody({
  post,
  page,
  order,
  comment,
}: {
  post: CommentedPost;
  page: number;
  order?: ThreadOrder;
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
        <a href={commentInThreadPath(post, page, number, order)}>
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

/**
 * A Comment's text as its Member wrote it, in paragraphs as a description's, with its addresses as
 * links.
 */
export function CommentText({ text }: { text: TextPiece[] }) {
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
