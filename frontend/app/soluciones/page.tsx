import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { CategoryRow } from "@/components/category-row";
import { EmptyState } from "@/components/empty-state";
import { PageLinks } from "@/components/page-links";
import { PostingLinks } from "@/components/posting-links";
import { SolutionList } from "@/components/solution-list";
import { listCategories } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { siteOpenGraph } from "@/lib/open-graph";
import { lastPageOf } from "@/lib/page-number";
import { solutionListOf, solutionListPath } from "@/lib/solution-list-address";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  // Read here too, so a Category the API does not hold and a `pagina` past the last page are the
  // 404 page with its real status, before the page renders anything.
  const [{ category, list }, t, openGraph] = await Promise.all([
    solutionListOf(await searchParams),
    getTranslations("SolutionList"),
    siteOpenGraph(),
  ]);
  const title = list.category
    ? t("categoryTitle", { name: list.category.name })
    : t("title");
  const description = list.category
    ? t("categoryDescription", { name: list.category.name })
    : t("description");
  // As the lists of Problems are (ADR 0026): a later page is the same list further on, so each
  // list has one canonical address, without `pagina`. Search engines index the whole list, and a
  // Category's once it holds a Solution; an empty one they only follow.
  const canonical = solutionListPath(category);
  const indexed = category === undefined || list.total > 0;
  return {
    title,
    description,
    alternates: { canonical },
    ...(indexed ? {} : { robots: { index: false, follow: true } }),
    openGraph: {
      ...openGraph,
      type: "website",
      url: canonical,
      title,
      description,
    },
  };
}

// The list of every Solution anyone can see, at /soluciones, newest first, 20 to a page, on the
// Public page's cards; narrowed at ?categoria=<slug> to those that address a visible Problem
// filed under that Category (ADR 0026). It has no order to choose and no Tag. The API answers
// the same list to everyone, and a Solution's card holds no pill, so the session is read only to
// send a Member on an older consent to the re-consent page, as every list does.
export default async function SolutionListPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const [{ category, page, list }, categories, t] = await Promise.all([
    solutionListOf(await searchParams),
    listCategories(),
    getTranslations("SolutionList"),
    currentMemberWithCurrentConsent(),
  ]);
  return (
    <main className="page">
      <header className="page-header list-header">
        <div>
          <h1>{list.category?.name ?? t("heading")}</h1>
          {category === undefined && <p>{t("intro")}</p>}
        </div>
        <PostingLinks />
      </header>
      <CategoryRow
        categories={categories}
        chosen={category}
        pathOf={solutionListPath}
      />
      {list.items.length === 0 ? (
        <EmptyState
          title={category === undefined ? t("empty.site") : t("empty.category")}
          body={t("empty.body")}
          action={
            <Link className="button" href="/">
              {t("empty.toProblems")}
            </Link>
          }
        />
      ) : (
        <>
          <SolutionList solutions={list.items} />
          <PageLinks
            page={page}
            last={lastPageOf(list)}
            pathOf={(to) => solutionListPath(category, to)}
          />
        </>
      )}
    </main>
  );
}
