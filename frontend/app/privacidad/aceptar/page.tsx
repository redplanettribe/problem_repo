import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  ACCEPT_PRIVACY_NOTICE_PATH,
  type ConsentPageError,
  currentMember,
} from "@/lib/api/members";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

// The day of the last material change to the Privacy notice: the one that bumped the consent
// version the API holds. It is rewritten with each bump, together with `change` in the message
// catalogue, which says what changed (CONTRIBUTING.md, "Changing the Privacy notice"). A change
// that only fixes wording never moves the day, and rewrites `change` only when something it says is
// still to come has arrived.
const CHANGED_ON = "2026-12-29";

const ERRORS = {
  casilla: "errors.box",
} as const satisfies OutcomeCopy<ConsentPageError>;

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("ConsentPage");
  return {
    title: t("title"),
    // Private to the Member it speaks to.
    robots: { index: false, follow: false },
  };
}

export default async function ConsentPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const member = await currentMember();
  if (!member) redirect("/entrar");
  // Nothing to accept: the Member got here by the address bar, or accepted on another device.
  if (member.consentIsCurrent) redirect("/");
  const [query, t, format] = await Promise.all([
    searchParams,
    getTranslations("ConsentPage"),
    getFormatter(),
  ]);
  const refusal = readOutcome(ERRORS, query.error);
  const boxError = refusal.copy ? t(refusal.copy) : undefined;

  return (
    <main className="page">
      {refusal.unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>
          {t.rich("greeting", {
            username: member.username,
            change: t("change"),
            // A date with no time is midnight UTC; formatting it in Quito's zone would show
            // the day before.
            date: format.dateTime(new Date(CHANGED_ON), {
              dateStyle: "long",
              timeZone: "UTC",
            }),
            when: (chunks: ReactNode) => (
              <time dateTime={CHANGED_ON}>{chunks}</time>
            ),
            privacy: (chunks: ReactNode) => (
              <Link href="/privacidad">{chunks}</Link>
            ),
          })}
        </p>
      </header>
      {/* A plain form the browser itself posts to the Rust API, which records the consent and
          answers 303 to the home page; it works without JavaScript. The box is `required`, so
          the button only works with it ticked, and the API refuses the form without it all the
          same. */}
      <form className="form" method="post" action={ACCEPT_PRIVACY_NOTICE_PATH}>
        <label className="form-check">
          <input
            type="checkbox"
            name="accepts_privacy_notice"
            required
            aria-invalid={boxError ? true : undefined}
            aria-describedby={boxError ? "consent-error" : undefined}
          />
          <span>{t("accepts")}</span>
        </label>
        {boxError && (
          <p id="consent-error" className="form-error" role="alert">
            {boxError}
          </p>
        )}
        <button type="submit">{t("submit")}</button>
      </form>
      <div className="form-links">
        {/* Declining is leaving the site (ADR 0014); the confirmation page says what that
            erases, and its way back leads here. */}
        <Link href="/perfil/dejar">{t("decline")}</Link>
      </div>
    </main>
  );
}
