import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  ClosedForm,
  type Refused,
  TextAndSubmit,
} from "@/components/comment-forms";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  type CommentEditPageError,
  commentInThreadPath,
  saveCommentEditPath,
} from "@/lib/api/comments";
import type { EditableComment } from "@/lib/comment-thread";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { fieldIn, isTextMissing, type Query } from "@/lib/typed-in-query";

// What the form says for a code that closes it, once it is open again: while it is closed, the
// sentence in its place says why.
const OPEN_AGAIN = "CommentEditPage.openAgain";

/** What the edit page of a Comment shows for each code that refuses an edit. */
const COMMENT_EDIT_ERRORS = {
  "comentario-bloqueado": OPEN_AGAIN,
  "comentario-publicacion-oculta": OPEN_AGAIN,
  "comentario-oculto": OPEN_AGAIN,
  "comentario-vacio": "CommentThread.errors.blank",
  "comentario-largo": "CommentThread.errors.tooLong",
} as const satisfies OutcomeCopy<CommentEditPageError>;

/** The metadata of the edit page of a Comment, under a Post of either kind. */
export async function commentEditMetadata(): Promise<Metadata> {
  const t = await getTranslations("CommentEditPage");
  return {
    title: t("title"),
    // A form behind a login, not content: the page of the Comment's Post is the one to find.
    robots: { index: false, follow: false },
  };
}

/**
 * The edit page of a Comment, a Reply or not, under a Post of either kind: the form with its text as
 * stored, or with what was typed when a refusal brought it back in `query`. A block, and the Comment or
 * its Post being Hidden, put their sentence in place of the form, over a text refused for it.
 */
export async function CommentEditForm({
  edited: { post, page, comment, closed },
  query,
}: {
  edited: EditableComment;
  query: Query;
}) {
  const [t, copyOf] = await Promise.all([
    getTranslations("CommentEditPage"),
    getTranslations(),
  ]);
  const { copy, unknown } = readOutcome(COMMENT_EDIT_ERRORS, query.error);
  const refused: Refused | null = copy && {
    reason: copyOf(copy),
    openAgain: copy === OPEN_AGAIN,
    invalid: copy !== OPEN_AGAIN,
    text: fieldIn(query, "text"),
    textMissing: isTextMissing(query),
  };
  const stored = comment.text.map((piece) => piece.text).join("");
  // Nothing typed is what was refused only when the text was blank; else none of it came back.
  const typedNothing =
    query.error === ("comentario-vacio" satisfies CommentEditPageError);
  const text = refused?.text || (typedNothing ? "" : stored);
  // Followed by plain links: a next/link to a fragment leaves `:target` as it was.
  const commentPlace = commentInThreadPath(post, page, comment.number);
  const fieldId = "comentario-editado";

  return (
    <main className="page">
      {unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title")}</h1>
      </header>
      {closed !== null ? (
        <>
          <ClosedForm
            sentence={t.rich(`closed.${closed}`, {
              email: OPERATOR_EMAIL,
              contact: (chunks: ReactNode) => (
                <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
              ),
            })}
            refused={refused}
            textLabel={t("notSaved")}
          />
          <p>
            <a href={commentPlace}>{t("back")}</a>
          </p>
        </>
      ) : (
        <form
          className="form comment-form"
          method="post"
          action={saveCommentEditPath(comment.number)}
        >
          <label htmlFor={fieldId}>{t("label")}</label>
          <TextAndSubmit
            fieldId={fieldId}
            refused={refused}
            text={text}
            submit={t("submit")}
          />
          <a href={commentPlace}>{t("cancel")}</a>
        </form>
      )}
    </main>
  );
}
