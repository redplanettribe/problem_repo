import type { Metadata } from "next";
import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { siteOpenGraph } from "@/lib/open-graph";
import { OPERATOR_EMAIL } from "@/lib/operator";

// The day these rules took effect. Any change to them moves this date and never the consent
// version: a Member never consents to the Posting rules, so the API holds no version of them
// (CONTRIBUTING.md, "Changing the Posting rules").
const EFFECTIVE_FROM = "2026-12-29";

// One section per heading of the annexes that wrote this text (specs #202 and #480), in their
// order, so each rule can be linked to and read by a screen reader as its own region.
const SECTIONS = [
  "goodProblem",
  "goodComment",
  "notAllowed",
  "breaches",
  "yourData",
  "notAccepted",
] as const;

// What the tags in the catalogue's rich text become.
const richText = {
  email: OPERATOR_EMAIL,
  p: (chunks: ReactNode) => <p>{chunks}</p>,
  ul: (chunks: ReactNode) => <ul>{chunks}</ul>,
  li: (chunks: ReactNode) => <li>{chunks}</li>,
  contact: (chunks: ReactNode) => (
    <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
  ),
  privacy: (chunks: ReactNode) => <Link href="/privacidad">{chunks}</Link>,
};

export async function generateMetadata(): Promise<Metadata> {
  const [t, openGraph] = await Promise.all([
    getTranslations(),
    siteOpenGraph(),
  ]);
  const title = t("PostingRules.title");
  const description = t("PostingRules.description");
  return {
    title,
    description,
    alternates: { canonical: "/normas" },
    openGraph: {
      ...openGraph,
      type: "article",
      url: "/normas",
      title,
      description,
    },
  };
}

export default async function PostingRulesPage() {
  const [t, format] = await Promise.all([
    getTranslations("PostingRules"),
    getFormatter(),
  ]);

  return (
    <main className="page posting-rules">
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
      {SECTIONS.map((section) => (
        <section
          key={section}
          aria-labelledby={`posting-rules-${section}-title`}
        >
          <h2 id={`posting-rules-${section}-title`}>
            {t(`sections.${section}.title`)}
          </h2>
          {t.rich(`sections.${section}.body`, richText)}
        </section>
      ))}
    </main>
  );
}
