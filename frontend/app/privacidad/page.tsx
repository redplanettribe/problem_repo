import type { Metadata } from "next";
import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { siteOpenGraph } from "@/lib/open-graph";
import {
  OPERATOR_CONTACT_NAME,
  OPERATOR_EMAIL,
  OPERATOR_PHONE,
} from "@/lib/operator";

// The day this text took effect. A change that only fixes wording moves this date; a material
// change (a new purpose, kind of data or recipient) also bumps the consent version the API
// holds, in the same pull request (ADR 0014; CONTRIBUTING.md, "Changing the Privacy notice").
// This page never sends a Member to the re-consent page: it is what they are asked to accept.
const EFFECTIVE_FROM = "2026-12-30";

const AUTHORITY_URL = "https://spdp.gob.ec";

// In the law's order, which the copy relies on when it says "punto 10"; each has a title and
// a body in the message catalogue.
const ARTICLE_12_ITEMS = [
  "purposes",
  "legalBasis",
  "processing",
  "retention",
  "database",
  "origin",
  "otherPurposes",
  "operator",
  "officer",
  "transfers",
  "consequences",
  "inaccurateData",
  "withdrawal",
  "rights",
  "portability",
  "complaints",
  "automatedDecisions",
] as const;

// What the tags in the catalogue's rich text become.
const richText = {
  email: OPERATOR_EMAIL,
  contactName: OPERATOR_CONTACT_NAME,
  phone: OPERATOR_PHONE,
  p: (chunks: ReactNode) => <p>{chunks}</p>,
  ul: (chunks: ReactNode) => <ul>{chunks}</ul>,
  li: (chunks: ReactNode) => <li>{chunks}</li>,
  strong: (chunks: ReactNode) => <strong>{chunks}</strong>,
  code: (chunks: ReactNode) => <code>{chunks}</code>,
  contact: (chunks: ReactNode) => (
    <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
  ),
  telephone: (chunks: ReactNode) => (
    <a href={`tel:${OPERATOR_PHONE}`}>{chunks}</a>
  ),
  authority: (chunks: ReactNode) => <a href={AUTHORITY_URL}>{chunks}</a>,
  rules: (chunks: ReactNode) => <Link href="/normas">{chunks}</Link>,
  // Details the Operator fills in under the pre-launch checklist (ADR 0014).
  pending: (chunks: ReactNode) => <mark>{chunks}</mark>,
};

export async function generateMetadata(): Promise<Metadata> {
  const [t, openGraph] = await Promise.all([
    getTranslations(),
    siteOpenGraph(),
  ]);
  const title = t("PrivacyNotice.title");
  const description = t("PrivacyNotice.description");
  return {
    title,
    description,
    alternates: { canonical: "/privacidad" },
    openGraph: {
      ...openGraph,
      type: "article",
      url: "/privacidad",
      title,
      description,
    },
  };
}

export default async function PrivacyNoticePage() {
  const [t, format] = await Promise.all([
    getTranslations("PrivacyNotice"),
    getFormatter(),
  ]);

  return (
    <main className="page privacy-notice">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>
          <time dateTime={EFFECTIVE_FROM}>
            {t("effectiveFrom", {
              // A date with no time is midnight UTC; formatting it in Quito's zone would
              // show the day before.
              date: format.dateTime(new Date(EFFECTIVE_FROM), {
                dateStyle: "long",
                timeZone: "UTC",
              }),
            })}
          </time>
        </p>
      </header>
      <p>{t("intro")}</p>
      <section aria-labelledby="privacy-summary-title">
        <h2 id="privacy-summary-title">{t("summary.title")}</h2>
        {t.rich("summary.body", richText)}
      </section>
      <section aria-labelledby="privacy-details-title">
        <h2 id="privacy-details-title">{t("details.title")}</h2>
        <ol className="privacy-items">
          {ARTICLE_12_ITEMS.map((item) => (
            <li key={item}>
              <h3>{t(`items.${item}.title`)}</h3>
              {t.rich(`items.${item}.body`, richText)}
            </li>
          ))}
        </ol>
      </section>
      {/* After the law's points, outside their numbering, which the copy cites ("punto 14",
          "punto 16"): it speaks to someone who sends a Report or is named in what a Member
          posted. */}
      <section aria-labelledby="privacy-not-a-member-title">
        <h2 id="privacy-not-a-member-title">{t("notAMember.title")}</h2>
        {t.rich("notAMember.body", richText)}
      </section>
    </main>
  );
}
