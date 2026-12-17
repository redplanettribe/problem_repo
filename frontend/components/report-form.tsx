import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { isKeyOf } from "@/lib/is-key-of";
import { OPERATOR_EMAIL } from "@/lib/operator";

// The reasons in the order the form lists them: the name the API takes for each, and its copy.
const REASONS = [
  { name: "personal-data", copy: "reasons.personalData" },
  { name: "spam", copy: "reasons.spam" },
  { name: "offensive-or-illegal", copy: "reasons.offensiveOrIllegal" },
  { name: "other", copy: "reasons.other" },
] as const;

// The copy for each refused field the API names when it sends the browser back here, and the
// field it is about. `limite`, the client's cap, is about no field and is shown above the form;
// any other code shows no message.
const ERRORS = {
  motivo: { copy: "errors.noReason", field: "reason" },
  largo: { copy: "errors.textTooLong", field: "text" },
  correo: { copy: "errors.invalidReplyAddress", field: "reply_address" },
} as const;

/**
 * The Report form of one post, with the way back to its page: the same for a Problem and a
 * Solution, but for `post`, the kind, with which the words agree in gender. Anyone may send it,
 * logged in or not, and nothing here asks who they are. `error` is the code the API came back with.
 */
export async function ReportForm({
  post,
  action,
  cancelHref,
  error: code,
}: {
  post: "Problem" | "Solution";
  action: string;
  cancelHref: string;
  error: string | string[] | undefined;
}) {
  const t = await getTranslations("ReportPage");
  const error = isKeyOf(ERRORS, code) ? ERRORS[code] : undefined;
  const message = error && t(error.copy);
  const errorOn = (field: (typeof ERRORS)[keyof typeof ERRORS]["field"]) =>
    error?.field === field ? message : undefined;
  const reasonError = errorOn("reason");
  const textError = errorOn("text");
  const replyAddressError = errorOn("reply_address");
  const tooMany = code === "limite";

  return (
    <>
      {tooMany && (
        <p className="form-error" role="alert">
          {t.rich("errors.tooMany", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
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
    </>
  );
}
