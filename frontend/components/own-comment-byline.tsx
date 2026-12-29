import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { commentPath, type OwnComment } from "@/lib/api/comments";

/**
 * The line over a Comment on its Member's own list, and on the page that confirms removing it from
 * there: the title of its Post, a link to where the Comment is read, when it was written, and that it is
 * Hidden. Of a Post the Member sees no more it says only that.
 */
export async function OwnCommentByline({
  comment: { number, post, writtenAt, hidden },
}: {
  comment: OwnComment;
}) {
  const [t, tThread, format] = await Promise.all([
    getTranslations("OwnCommentsPage"),
    getTranslations("CommentThread"),
    getFormatter(),
  ]);
  return (
    <p className="comment-byline">
      <span>
        {post === null
          ? t("underHiddenPost")
          : t.rich("under", {
              title: post.title,
              // A plain link: the address redirects to a fragment, and a next/link leaves `:target`
              // as it was.
              comment: (chunks: ReactNode) => (
                <a href={commentPath(post, number)}>{chunks}</a>
              ),
            })}
      </span>
      <time dateTime={writtenAt}>
        {format.dateTime(new Date(writtenAt), { dateStyle: "long" })}
      </time>
      {hidden && <span className="hidden-badge">{tThread("hidden")}</span>}
    </p>
  );
}
