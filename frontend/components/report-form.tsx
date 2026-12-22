import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { UnknownRefusal } from "@/components/unknown-refusal";
import type { ReportPageError } from "@/lib/api/reports";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";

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

/**
 * The page with the Report form of one post and the way back to the post's own: the same for a
 * Problem and a Solution, but for `post`, the kind, with which the words agree in gender. Anyone
 * may send it, logged in or not, and nothing here asks who they are.
 */
export async function ReportForm({
  post,
  title,
  action,
  cancelHref,
  error,
}: {
  post: "Problem" | "Solution";
  /** The post's title or name. */
  title: string;
  action: string;
  cancelHref: string;
  /** The query string's `error`, as the page received it. */
  error: string | string[] | undefined;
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
        <h1>{t("title", { title })}</h1>
      </header>
      {formError && (
        <p className="form-error" role="alert">
          {formError}
        </p>
      )}
      {/* A plain form the browser itself posts to the Rust API, which answers 303 to the
        post's page or back here with why; it works without JavaScript. `noValidate`
        leaves every check to the API, so the message is the same Spanish one in every
        browser. A refused form comes back empty: nothing typed travels in the URL. */}
      <form
        className="form report-form"
        method="post"
        action={action}
        noValidate
      >
        <fieldset
          aria-describedby={reasonError ? "report-reason-error" : undefined}
        >
          <legend>{t("reasonLegend", { post })}</legend>
          {REASONS.map((reason) => (
            <label key={reason.name} className="form-check">
              <input type="radio" name="reason" value={reason.name} />
              <span>{t(reason.copy, { post })}</span>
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
        <Link href={cancelHref}>{t("cancel")}</Link>
      </div>
    </main>
  );
}
