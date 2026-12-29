import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { CommentBody } from "@/components/comment-body";
import { ThreadOfTheForm } from "@/components/comment-forms";
import { commentInThreadPath, removeCommentPath } from "@/lib/api/comments";
import type { RemovableComment } from "@/lib/comment-thread";

/** The metadata of the page that confirms removing a Comment, under a Post of either kind. */
export async function commentRemovalMetadata(): Promise<Metadata> {
  const t = await getTranslations("CommentRemovalPage");
  return {
    title: t("title"),
    // A confirmation behind a login, not content: the page of the Comment's Post is the one to find.
    robots: { index: false, follow: false },
  };
}

/**
 * The page that confirms removing a Comment, a Reply or not, under a Post of either kind: how many
 * Replies stay, when there are any, that removing cannot be undone, and the Comment itself, so its
 * Member sees it is the one they meant. Opening it changes nothing; "Sí, eliminar" does.
 */
export async function CommentRemoval({
  removed: { post, page, comment, replyCount },
}: {
  removed: RemovableComment;
}) {
  const [t, tRemoval] = await Promise.all([
    getTranslations("CommentRemovalPage"),
    getTranslations("RemovalPage"),
  ]);
  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("consequences", { replies: replyCount })}</p>
      </header>
      <div className="comment-to-remove">
        <CommentBody post={post} page={page} comment={comment} />
      </div>
      {/* A plain form the browser itself posts to the Rust API, which erases the Comment and answers
          303 to the thread these fields name; it works without JavaScript. A second press answers the
          same. */}
      <form
        className="form"
        method="post"
        action={removeCommentPath(comment.number)}
      >
        <ThreadOfTheForm post={post} page={page} />
        <button type="submit">{tRemoval("confirm")}</button>
      </form>
      <div className="form-links">
        {/* A plain link: a next/link to a fragment leaves `:target` as it was. */}
        <a href={commentInThreadPath(post, page, comment.number)}>
          {tRemoval("cancel")}
        </a>
      </div>
    </main>
  );
}
