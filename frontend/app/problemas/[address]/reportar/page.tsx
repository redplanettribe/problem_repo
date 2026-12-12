import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { problemPath } from "@/lib/api/problems";
import { reportFormPath, sendReportPath } from "@/lib/api/reports";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { problemAt } from "@/lib/problem-address";

// The Problem a Report form is for: one anyone may see. A Hidden one, which only its poster
// reads, has no Report form, as the API takes no Report of it, so it is the 404 page.
async function reportableAt(segment: string) {
  const problem = await problemAt(segment, reportFormPath);
  if (problem.hidden) notFound();
  return problem;
}

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/reportar">): Promise<Metadata> {
  const { address } = await params;
  const [problem, t] = await Promise.all([
    reportableAt(address),
    getTranslations("ReportPage"),
  ]);
  return {
    title: t("title", { title: problem.title }),
    // A form, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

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

function isKnownError(value: unknown): value is keyof typeof ERRORS {
  return typeof value === "string" && Object.hasOwn(ERRORS, value);
}

// The Report form of one Problem, at its address followed by /reportar, which answers 308 and
// 404 by the same rules as the Problem's page, but for a Hidden one, which is 404 here even to
// its poster. Anyone may send it, logged in or not, and
// nothing here asks who they are.
export default async function ReportPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/reportar">) {
  const { address } = await params;
  const [problem, query, t] = await Promise.all([
    reportableAt(address),
    searchParams,
    getTranslations("ReportPage"),
  ]);
  const error = isKnownError(query.error) ? ERRORS[query.error] : undefined;
  const message = error && t(error.copy);
  const errorOn = (field: (typeof ERRORS)[keyof typeof ERRORS]["field"]) =>
    error?.field === field ? message : undefined;
  const reasonError = errorOn("reason");
  const textError = errorOn("text");
  const replyAddressError = errorOn("reply_address");
  const tooMany = query.error === "limite";

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title", { title: problem.title })}</h1>
      </header>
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
          Problem's page or back here with why; it works without JavaScript. `noValidate`
          leaves every check to the API, so the message is the same Spanish one in every
          browser. A refused form comes back empty: nothing typed travels in the URL. */}
      <form
        className="form report-form"
        method="post"
        action={sendReportPath(problem.number)}
        noValidate
      >
        <fieldset
          aria-describedby={reasonError ? "report-reason-error" : undefined}
        >
          <legend>{t("reasonLegend")}</legend>
          {REASONS.map((reason) => (
            <label key={reason.name} className="form-check">
              <input type="radio" name="reason" value={reason.name} />
              <span>{t(reason.copy)}</span>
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
        <Link href={problemPath(problem)}>{t("cancel")}</Link>
      </div>
    </main>
  );
}
