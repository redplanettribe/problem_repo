import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { UnknownRefusal } from "@/components/unknown-refusal";
import type { ReportPageError } from "@/lib/api/reports";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { fieldIn, isTextMissing, type Query } from "@/lib/typed-in-query";

// The reasons in the order the form lists them: the name the API takes for each, and its copy.
const REASONS = [
  { name: "personal-data", copy: "reasons.personalData" },
  { name: "spam", copy: "reasons.spam" },
  { name: "offensive-or-illegal", copy: "reasons.offensiveOrIllegal" },
  { name: "other", copy: "reasons.other" },
] as const;

// What refused a Report, and the field each is shown by. The client's cap is about no field, so it
// is shown above the form.
const ERRORS = {
  motivo: { copy: "errors.noReason", field: "reason" },
  largo: { copy: "errors.textTooLong", field: "text" },
  correo: { copy: "errors.invalidReplyAddress", field: "reply_address" },
  limite: { copy: "errors.tooMany", field: null },
} as const satisfies OutcomeCopy<
  ReportPageError,
  { copy: string; field: "reason" | "text" | "reply_address" | null }
>;

/** What is reported, by the kind the words of the page agree with. */
export type ReportSubject = "Problem" | "Solution" | "Comment";

/** What was typed in a form about a Comment, which a refusal brings back (`typed_in_query.rs`). */
type TypedReport = {
  reason: string;
  text: string;
  replyAddress: string;
  /** Whether a text too long for the address was left out of it. */
  textMissing: boolean;
};

/** What a refusal brought back in `query`, under the names of the form's fields. */
export function typedReportIn(query: Query): TypedReport {
  return {
    reason: fieldIn(query, "reason"),
    text: fieldIn(query, "text"),
    replyAddress: fieldIn(query, "reply_address"),
    textMissing: isTextMissing(query),
  };
}

/**
 * The page with the Report form of one Problem, Solution or Comment and the way back to it: the same
 * for the three, but for `subject`, with which the words agree. Anyone may send it, logged in or
 * not, and nothing here asks who they are.
 */
export async function ReportForm({
  subject,
  title,
  action,
  cancelHref,
  error,
  typed,
  children,
}: {
  subject: ReportSubject;
  /** The title or the name of the post, the one a Comment is under included. */
  title: string;
  action: string;
  cancelHref: string;
  /** The query string's `error`, as the page received it. */
  error: string | string[] | undefined;
  /** What the form opens with; empty when absent, as the form about a post comes back. */
  typed?: TypedReport;
  /** What is reported, shown above the form. */
  children?: ReactNode;
}) {
  const t = await getTranslations("ReportPage");
  const { copy: refusal, unknown } = readOutcome(ERRORS, error);
  const message =
    refusal &&
    t.rich(refusal.copy, {
      email: OPERATOR_EMAIL,
      contact: (chunks: ReactNode) => (
        <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
      ),
    });
  const errorOn = (field: (typeof ERRORS)[ReportPageError]["field"]) =>
    refusal?.field === field ? message : undefined;
  const reasonError = errorOn("reason");
  const textError = errorOn("text");
  const replyAddressError = errorOn("reply_address");
  const formError = errorOn(null);

  return (
    <main className="page">
      {unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title", { subject, title })}</h1>
      </header>
      {children}
      {formError && (
        <p className="form-error" role="alert">
          {formError}
        </p>
      )}
      {/* A plain form the browser itself posts to the Rust API, which answers 303 to the
        post's page or back here with why; it works without JavaScript. `noValidate`
        leaves every check to the API, so the message is the same Spanish one in every
        browser. */}
      <form
        className="form report-form"
        method="post"
        action={action}
        noValidate
      >
        {typed?.textMissing && (
          <p className="form-notice form-notice-near">{t("textMissing")}</p>
        )}
        <fieldset
          aria-describedby={reasonError ? "report-reason-error" : undefined}
        >
          <legend>{t("reasonLegend", { subject })}</legend>
          {REASONS.map((reason) => (
            <label key={reason.name} className="form-check">
              <input
                type="radio"
                name="reason"
                value={reason.name}
                defaultChecked={typed?.reason === reason.name}
              />
              <span>{t(reason.copy, { subject })}</span>
            </label>
          ))}
        </fieldset>
        {reasonError && (
          <p id="report-reason-error" className="form-error" role="alert">
            {reasonError}
          </p>
        )}
        <label htmlFor="report-text">{t("textLabel")}</label>
        {/* No maxLength: a browser counts a line break as one character but sends it as two,
          so a cap here would let through text the API refuses all the same. */}
        <textarea
          id="report-text"
          name="text"
          rows={5}
          defaultValue={typed?.text}
          aria-invalid={textError ? true : undefined}
          aria-describedby={textError ? "report-text-error" : undefined}
        />
        {textError && (
          <p id="report-text-error" className="form-error" role="alert">
            {textError}
          </p>
        )}
        <label htmlFor="report-reply-address">{t("replyAddressLabel")}</label>
        <input
          id="report-reply-address"
          name="reply_address"
          type="email"
          autoComplete="email"
          defaultValue={typed?.replyAddress}
          aria-invalid={replyAddressError ? true : undefined}
          aria-describedby={
            replyAddressError
              ? "report-reply-address-hint report-reply-address-error"
              : "report-reply-address-hint"
          }
        />
        <p id="report-reply-address-hint" className="form-hint">
          {t("replyAddressHint")}
        </p>
        {replyAddressError && (
          <p
            id="report-reply-address-error"
            className="form-error"
            role="alert"
          >
            {replyAddressError}
          </p>
        )}
        {/* The honeypot: `hidden` keeps it out of sight, out of the keyboard's reach and out
          of what a screen reader reads, even without the site's styles; a script that fills
          every field fills it, and the API discards what it sends. Its label is for scripts
          only, so it is not Spanish copy. */}
        <div hidden>
          <label htmlFor="report-website">Website</label>
          <input
            id="report-website"
            name="website"
            type="text"
            tabIndex={-1}
            autoComplete="off"
          />
        </div>
        <p className="form-notice form-notice-near">
          {t.rich("notice", {
            // In a new tab, so reading the notice does not lose what was typed.
            privacy: (chunks: ReactNode) => (
              <Link href="/privacidad" target="_blank">
                {chunks}
              </Link>
            ),
          })}
        </p>
        <button type="submit">{t("submit")}</button>
      </form>
      <div className="form-links">
        {/* A plain link: following a next/link to a fragment leaves `:target` as it was, so the
            Comment it leads back to would not be outlined. */}
        <a href={cancelHref}>{t("cancel")}</a>
      </div>
    </main>
  );
}
