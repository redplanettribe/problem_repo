import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { SOLUTION_POSTING_PATH } from "@/lib/api/solutions";
import { listPath } from "@/lib/list-address";
import { solutionListPath } from "@/lib/solution-list-address";

// Where each section's links lead, and which of the posting links' labels its button has.
const SECTIONS = {
  problems: { list: listPath(), post: "/publicar", posting: "problem" },
  solutions: {
    list: solutionListPath(),
    post: SOLUTION_POSTING_PATH,
    posting: "solution",
  },
} as const;

/**
 * One of the home page's two sections, of the Problems or of the Solutions: its heading, the button
 * that posts one, a link to the full list, and the cards of the most voted. One component for
 * both, so neither kind stands above the other. An empty one says so where the cards would be.
 */
export async function HomeSection({
  kind,
  isEmpty,
  children,
}: {
  kind: keyof typeof SECTIONS;
  isEmpty: boolean;
  /** The cards. */
  children: ReactNode;
}) {
  const [t, tPosting] = await Promise.all([
    getTranslations(`HomePage.${kind}`),
    getTranslations("PostingLinks"),
  ]);
  const { list, post, posting } = SECTIONS[kind];
  const headingId = `home-${kind}`;
  return (
    <section aria-labelledby={headingId}>
      <header className="home-section-header">
        <h2 id={headingId}>{t("heading")}</h2>
        <Link className="button" href={post}>
          {tPosting(posting)}
        </Link>
        <p>
          {t.rich("all", {
            list: (chunks) => <Link href={list}>{chunks}</Link>,
          })}
        </p>
      </header>
      {isEmpty ? <p className="home-section-empty">{t("empty")}</p> : children}
    </section>
  );
}
