import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { cache, type ReactNode } from "react";
import { describedBy, FieldError } from "@/components/field-error";
import { waitInWords } from "@/components/posting-limits";
import {
  COMMENT_FORM_ANCHOR,
  type CommentCode,
  type CommentedPost,
  type CommentingState,
  commentPath,
  logInToCommentPath,
  logInToReplyPath,
  replyFormAnchor,
  type ThreadOrder,
  writeCommentPath,
  writeReplyPath,
} from "@/lib/api/comments";
import { RECONSENT_PAGE } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { answeredCommentIn, earlierCommentIn } from "@/lib/outcome-parameters";
import { fieldIn, isTextMissing, type Query } from "@/lib/typed-in-query";

// What a form that is open says for a code that closes it: an old address must not say that a
// Member is Blocked, or at a limit, once they no longer are, but why the text was not published has
// to be said. While the form is closed the API's answer of now says it, in place of the form.
const OPEN_AGAIN = "errors.openAgain";

/** What the head of the thread shows for the code that refuses a press of a Comment's pill. */
export const COMMENT_VOTE_ERRORS = {
  "voto-comentario-bloqueado": "blocked",
} as const satisfies Partial<OutcomeCopy<CommentCode>>;

// What the form it was sent from shows for each code that refuses a Comment or a Reply.
const WRITING_ERRORS = {
  "comentario-bloqueado": OPEN_AGAIN,
  "comentario-vacio": "errors.blank",
  "comentario-largo": "errors.tooLong",
  "comentario-publicacion-oculta": OPEN_AGAIN,
  "comentario-no-disponible": "errors.answeredUnavailable",
  "comentario-repetido": "errors.alreadyWritten",
  "respuestas-completas": OPEN_AGAIN,
  "limite-comentarios-sitio": OPEN_AGAIN,
  "limite-comentarios-minuto": "errors.perMinute",
  "limite-comentarios-primer-dia": OPEN_AGAIN,
  "limite-comentarios-diario": OPEN_AGAIN,
} as const satisfies OutcomeCopy<
  Exclude<CommentCode, keyof typeof COMMENT_VOTE_ERRORS>
>;

/** What the thread shows for each code of its own, which the maps of both kinds' pages spread. */
export const COMMENT_ERRORS = {
  ...WRITING_ERRORS,
  ...COMMENT_VOTE_ERRORS,
} as const satisfies OutcomeCopy<CommentCode>;

/** What a refusal brought back to a form about a Comment. */
export type Refused = {
  reason: ReactNode;
  /** Whether `reason` holds only while the form is open: what closes it says why by itself. */
  openAgain: boolean;
  /** Whether the text is what was wrong. */
  invalid: boolean;
  text: string;
  /** Whether a text too long for the address was left out of it. */
  textMissing: boolean;
};

/**
 * A refusal that came back to a page of a thread, and the form it is about: the number of the Comment
 * it is under, or null for the one at the end.
 */
export type RefusedInThread = Refused & { answered: number | null };

/**
 * The refusal of a Comment or a Reply that `query` tells, or null when it tells none. One about the
 * form of a Comment that is not in `answerable`, the Comments of the page that have a place for one,
 * comes back in the form at the end, which says that the Comment is gone: sent from there, the text
 * would no longer answer it.
 */
export async function refusedInThread(
  query: Query,
  post: CommentedPost,
  answerable: ReadonlySet<number>,
): Promise<RefusedInThread | null> {
  const { copy: sent } = readOutcome(WRITING_ERRORS, query.error);
  if (sent === null) return null;
  const t = await getTranslations("CommentThread");
  const earlier = earlierCommentIn(query);
  const answered = answeredCommentIn(query);
  const gone = answered !== null && !answerable.has(answered);
  const copy = gone ? WRITING_ERRORS["comentario-no-disponible"] : sent;
  return {
    openAgain: copy === OPEN_AGAIN,
    invalid: copy === "errors.blank" || copy === "errors.tooLong",
    reason: t.rich(copy, {
      // A plain link: following a next/link to a fragment leaves `:target` as it was.
      comment: (chunks: ReactNode) =>
        earlier === null ? (
          chunks
        ) : (
          <a href={commentPath(post, earlier)}>{chunks}</a>
        ),
    }),
    text: fieldIn(query, "text"),
    textMissing: isTextMissing(query),
    answered: gone ? null : answered,
  };
}

/** Why a form of a thread is closed: what the API says of the Member, or of where the form is. */
export type ClosedBecause =
  NonNullable<CommentingState["refusal"]> | "full" | "hiddenPost";

/** The sentence that stands in place of a form closed because of `closed`. */
export async function closedInWords(
  closed: ClosedBecause,
  wait: CommentingState["wait"],
): Promise<ReactNode> {
  const t = await getTranslations("CommentThread.closed");
  return t.rich(closed, {
    wait: await waitInWords(wait),
    accept: (chunks: ReactNode) => <Link href={RECONSENT_PAGE}>{chunks}</Link>,
    email: OPERATOR_EMAIL,
    contact: (chunks: ReactNode) => (
      <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
    ),
  });
}

/** What the forms of one page of a thread share. */
type FormProps = {
  post: CommentedPost;
  page: number;
  /** The order that page is read in, which the API leads back in. */
  order: ThreadOrder;
  /** The sentence in place of the form, or null when it is open. */
  closed: ReactNode;
  /** What came back to this very form, or null. */
  refused: Refused | null;
};

/** The form that writes a Comment directly under `post`, or what stands in its place. */
export async function NewCommentForm({
  post,
  page,
  order,
  closed,
  refused,
}: FormProps) {
  const t = await getTranslations("CommentThread.form");
  const fieldId = "nuevo-comentario";
  return (
    <div id={COMMENT_FORM_ANCHOR} className="new-comment">
      {closed !== null ? (
        <ClosedForm sentence={closed} refused={refused} />
      ) : (
        <form
          className="form comment-form"
          method="post"
          action={writeCommentPath(post)}
        >
          <label htmlFor={fieldId}>{t("newLabel")}</label>
          <PageOfTheForm page={page} />
          <OrderOfTheForm order={order} />
          <TextAndSubmit
            fieldId={fieldId}
            refused={refused}
            submit={t("submit")}
          />
        </form>
      )}
    </div>
  );
}

/**
 * "Responder" under the Comment or the Reply with the public `number`, which unfolds the form that
 * answers it, or what stands in its place. A page can hold 2,000 of them, so a folded one is kept
 * small.
 */
export async function ReplyForm({
  number,
  post,
  page,
  order,
  closed,
  refused,
}: FormProps & { number: number }) {
  const t = await getTranslations("CommentThread.form");
  const id = replyFormAnchor(number);
  if (closed !== null) {
    return (
      <div id={id} className="reply-closed">
        <ClosedForm sentence={closed} refused={refused} />
      </div>
    );
  }
  return (
    <details id={id} className="reply" open={refused !== null}>
      <summary>{t("reply")}</summary>
      <form
        className="form comment-form"
        method="post"
        action={writeReplyPath(number)}
      >
        {/* Where a refusal leads once the Comment answered is gone. */}
        <ThreadOfTheForm post={post} page={page} />
        <OrderOfTheForm order={order} />
        <TextAndSubmit
          fieldId={`respuesta-${number}`}
          label={t("replyLabel")}
          refused={refused}
          submit={t("submitReply")}
        />
      </form>
    </details>
  );
}

/**
 * The fields that name the thread a form about a Comment was reached from, for the API to lead back to
 * once the Comment is gone and no longer tells it.
 */
export function ThreadOfTheForm({
  post,
  page,
}: {
  post: CommentedPost;
  page: number;
}) {
  return (
    <>
      <input type="hidden" name="post" value={`${post.kind}-${post.number}`} />
      <PageOfTheForm page={page} />
    </>
  );
}

/** "Entra para comentar", in place of the form at the end of the thread for nobody logged in. */
export async function LogInToComment({ post }: { post: CommentedPost }) {
  const t = await getTranslations("CommentThread.form");
  return (
    <div id={COMMENT_FORM_ANCHOR} className="new-comment">
      <p className="comment-closed">
        <Link href={logInToCommentPath(post)}>{t("logIn")}</Link>
      </p>
    </div>
  );
}

/**
 * "Responder" for nobody logged in: the way to log in and come back to the Comment or the Reply with
 * the public `number`.
 */
export async function LogInToReply({
  post,
  number,
}: {
  post: CommentedPost;
  number: number;
}) {
  const t = await getTranslations("CommentThread.form");
  return (
    // Not fetched ahead: a page may hold hundreds, and they all lead to the login page.
    <Link href={logInToReplyPath(post, number)} prefetch={false}>
      {t("reply")}
    </Link>
  );
}

// The reminder under every form. One element for the whole page, not one for each form, so that what
// React sends the browser beside the HTML holds it once.
const reminder = cache(async () => {
  const t = await getTranslations("CommentThread.form");
  return (
    <p className="form-hint">
      {t.rich("reminder", {
        // In a new tab, so reading the rules does not lose what was typed.
        rules: (chunks: ReactNode) => (
          <a href="/normas" target="_blank">
            {chunks}
          </a>
        ),
      })}
    </p>
  );
});

/** The field that names which page of a thread, or of a Member's own list, a form was reached from, for
 * the API to lead back to. */
export function PageOfTheForm({ page }: { page: number }) {
  return <input type="hidden" name="page" value={page} />;
}

// The field that names the order a thread was being read in, which only the forms in the thread send:
// the pages about one Comment lead back in the default one.
function OrderOfTheForm({ order }: { order: ThreadOrder }) {
  return <input type="hidden" name="orden" value={order} />;
}

/**
 * What every form that writes or edits a Comment holds: why the text was refused, the text, the reminder and the
 * button. The browser itself posts them to the Rust API, which answers 303 to the Comment or back to
 * the form with why.
 */
export async function TextAndSubmit({
  fieldId,
  label,
  refused,
  text = refused?.text,
  submit,
}: {
  fieldId: string;
  /** The field's name, when no visible label gives it. */
  label?: string;
  refused: Refused | null;
  /** What the field opens with, when it is not what came back. */
  text?: string;
  submit: string;
}) {
  const t = await getTranslations("CommentThread.form");
  const errorId = `${fieldId}-error`;
  return (
    <>
      <FieldError id={errorId} error={refused?.reason} />
      {refused?.textMissing && (
        <p className="form-notice form-notice-near">{t("textMissing")}</p>
      )}
      {/* No maxLength: a browser would cut a long text pasted here without a word, where the API
          refuses it and gives it back whole. */}
      <textarea
        id={fieldId}
        name="text"
        rows={4}
        required
        aria-label={label}
        defaultValue={text}
        aria-invalid={refused?.invalid || undefined}
        aria-describedby={describedBy(refused !== null && errorId) || undefined}
      />
      {await reminder()}
      <button type="submit">{submit}</button>
    </>
  );
}

/**
 * In place of a form: why it is closed, and, to whoever was sent back to it, why what they wrote was
 * not published and the text itself, to copy, under `textLabel` when it was sent for something else.
 */
export async function ClosedForm({
  sentence,
  refused,
  textLabel,
}: {
  sentence: ReactNode;
  refused: Refused | null;
  textLabel?: string;
}) {
  if (refused === null) return <p className="comment-closed">{sentence}</p>;
  const t = await getTranslations("CommentThread.form");
  const label = textLabel ?? t("notPublished");
  return (
    <>
      {!refused.openAgain && (
        <p className="form-error" role="alert">
          {refused.reason}
        </p>
      )}
      <p className="comment-closed" role="alert">
        {sentence}
      </p>
      {refused.textMissing ? (
        <p className="form-notice form-notice-near">{t("textMissing")}</p>
      ) : (
        refused.text !== "" && (
          <div className="form comment-form">
            <p className="form-hint">{label}</p>
            <textarea
              rows={4}
              readOnly
              aria-label={label}
              defaultValue={refused.text}
            />
          </div>
        )
      )}
    </>
  );
}
