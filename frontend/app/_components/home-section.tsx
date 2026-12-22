import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";

/**
 * One of the home page's two sections, of the Problems or of the Solutions: its heading, the button
 * that posts one, a link to the full list, and the cards of the most voted. One component for
 * both, so neither kind stands above the other. An empty one says so where the cards would be.
 */
export async function HomeSection({
  kind,
  listHref,
  postHref,
  postLabel,
  isEmpty,
  children,
}: {
  kind: "problems" | "solutions";
  listHref: string;
  postHref: string;
  postLabel: string;
  isEmpty: boolean;
  /** The cards. */
  children: ReactNode;
}) {
  const t = await getTranslations(`HomePage.${kind}`);
  const headingId = `home-${kind}`;
  return (
    <section aria-labelledby={headingId}>
      <header className="home-section-header">
        <h2 id={headingId}>{t("heading")}</h2>
        <Link className="button" href={postHref}>
          {postLabel}
        </Link>
        <p>
          {t.rich("all", {
            list: (chunks) => <Link href={listHref}>{chunks}</Link>,
          })}
        </p>
      </header>
      {isEmpty ? <p className="home-section-empty">{t("empty")}</p> : children}
    </section>
  );
}
