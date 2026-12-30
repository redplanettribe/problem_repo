import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CommentBody } from "@/components/comment-body";
import { ThreadOfTheForm } from "@/components/comment-forms";
import { commentInThreadPath, removeCommentPath } from "@/lib/api/comments";
import type { RemovableComment } from "@/lib/comment-thread";

/** The metadata of the pages that confirm removing a Comment, from its thread or from its Member's list. */
export async function commentRemovalMetadata(): Promise<Metadata> {
  const t = await getTranslations("CommentRemovalPage");
  return {
    title: t("title"),
    // A confirmation behind a login, not content: the page of the Comment's Post is the one to find.
    robots: { index: false, follow: false },
  };
}

/** The page that confirms removing a Comment, a Reply or not, reached from the thread of its Post. */
export function CommentRemoval({
  removed: { post, page, comment, replyCount, storedVotes },
}: {
  removed: RemovableComment;
}) {
  return (
    <CommentRemovalConfirmation
      number={comment.number}
      replyCount={replyCount}
      storedVotes={storedVotes}
      pressedFrom={<ThreadOfTheForm post={post} page={page} />}
      cancelHref={commentInThreadPath(post, page, comment.number)}
    >
      <CommentBody post={post} page={page} comment={comment} />
    </CommentRemovalConfirmation>
  );
}

/**
 * What both confirmation pages show: how many Replies stay and how many Votes go, when there are any, that
 * removing cannot be undone, and the Comment itself, as `children`, so its Member sees it is the one they meant. Opening it
 * changes nothing; "Sí, eliminar" does.
 */
export async function CommentRemovalConfirmation({
  number,
  replyCount,
  storedVotes,
  pressedFrom,
  cancelHref,
  children,
}: {
  number: number;
  replyCount: number;
  storedVotes: number;
  /** The hidden fields that say where "Eliminar" was pressed, which the API returns to. */
  pressedFrom: ReactNode;
  cancelHref: string;
  children: ReactNode;
}) {
  const [t, tRemoval] = await Promise.all([
    getTranslations("CommentRemovalPage"),
    getTranslations("RemovalPage"),
  ]);
  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("consequences", { replies: replyCount, votes: storedVotes })}</p>
      </header>
      <div className="comment-to-remove">{children}</div>
      {/* A plain form the browser itself posts to the Rust API, which erases the Comment and answers
          303 to where these fields say; it works without JavaScript. A second press answers the
          same. */}
      <form className="form" method="post" action={removeCommentPath(number)}>
        {pressedFrom}
        <button type="submit">{tRemoval("confirm")}</button>
      </form>
      <div className="form-links">
        {/* A plain link: a next/link to a fragment leaves `:target` as it was. */}
        <a href={cancelHref}>{tRemoval("cancel")}</a>
      </div>
    </main>
  );
}
