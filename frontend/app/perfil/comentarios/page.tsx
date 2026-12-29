import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { CommentText } from "@/components/comment-body";
import { EmptyState } from "@/components/empty-state";
import { OwnCommentByline } from "@/components/own-comment-byline";
import { PageLinks } from "@/components/page-links";
import {
  commentEditFormPath,
  type OwnComment,
  ownCommentRemovalFormPath,
  type OwnCommentsPageNotice,
  ownCommentsPath,
  readOwnComments,
} from "@/lib/api/comments";
import { currentMember } from "@/lib/api/members";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { lastPageOf, pageNumber } from "@/lib/page-number";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("OwnCommentsPage");
  return {
    title: t("title"),
    // Private to the Member it lists the Comments of.
    robots: { index: false, follow: false },
  };
}

const NOTICES = {
  "comentario-eliminado": "removed",
} as const satisfies OutcomeCopy<OwnCommentsPageNotice>;

// Every Comment and Reply the Member logged in wrote, newest first, from which they edit and remove
// them.
//
// The Member is read without asking for consent to the Privacy notice in force: whoever declines it
// still removes here what they wrote before leaving (ADR 0014).
export default async function OwnCommentsPage({
  searchParams,
}: PageProps<"/perfil/comentarios">) {
  const [member, query] = await Promise.all([currentMember(), searchParams]);
  if (!member) redirect("/entrar");
  const page = pageNumber(query.pagina);
  const [t, list] = await Promise.all([
    getTranslations("OwnCommentsPage"),
    readOwnComments(page),
  ]);
  // The session ended since the Member was read a moment ago.
  if (!list) redirect("/entrar");
  // As in a thread, since a removal can shorten the list under a link somebody kept.
  const last = lastPageOf(list);
  if (page > last) redirect(ownCommentsPath(last));
  const notice = readOutcome(NOTICES, query.aviso).copy;

  return (
    <main className="page">
      {notice !== null && (
        <p className="form-status" role="status">
          {t(notice)}
        </p>
      )}
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("intro")}</p>
      </header>
      {list.total === 0 ? (
        <EmptyState title={t("empty")} />
      ) : (
        <ol className="comments">
          {list.items.map((comment) => (
            <li key={comment.number}>
              <OwnCommentInList comment={comment} page={page} />
            </li>
          ))}
        </ol>
      )}
      <PageLinks page={page} last={last} pathOf={ownCommentsPath} />
      <div className="form-links">
        {member.consentIsCurrent ? (
          <Link href="/perfil">{t("toProfile")}</Link>
        ) : (
          // /perfil would send them on to accept the notice they are declining.
          <Link href="/perfil/dejar">{t("toLeaving")}</Link>
        )}
      </div>
    </main>
  );
}

// "Editar" shows where the API takes an edit, and to a Blocked Member too, as in the thread: its page
// says the block.
async function OwnCommentInList({
  comment,
  page,
}: {
  comment: OwnComment;
  page: number;
}) {
  const t = await getTranslations("CommentThread");
  const { number, post, hidden } = comment;
  const editable = post !== null && !post.hidden && !hidden;
  return (
    <>
      <OwnCommentByline comment={comment} />
      <CommentText text={comment.text} />
      <div className="comment-actions">
        {editable && (
          <Link href={commentEditFormPath(post, number)} prefetch={false}>
            {t("edit")}
          </Link>
        )}
        <Link href={ownCommentRemovalFormPath(number, page)} prefetch={false}>
          {t("remove")}
        </Link>
      </div>
    </>
  );
}
