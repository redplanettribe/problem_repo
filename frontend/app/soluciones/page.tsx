import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { EmptyState } from "@/components/empty-state";
import { ListFrame } from "@/components/list-frame";
import { SolutionList } from "@/components/solution-list";
import { listSolutionCategories } from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { isNarrowed } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { solutionListOf, solutionListPath } from "@/lib/solution-list-address";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  // Read here too, so what the API answers 404 for, and a `pagina` past the last page, are the
  // 404 page with its real status, before the page renders anything.
  const [{ view, list }, t, openGraph] = await Promise.all([
    solutionListOf(await searchParams),
    getTranslations("SolutionList"),
    siteOpenGraph(),
  ]);
  let title = t("title");
  if (list.category) {
    title = t("narrowed.categoryTitle", { name: list.category.name });
  } else if (list.tag !== null) {
    title = t("narrowed.tagTitle", { tag: list.tag });
  }
  const description = list.category
    ? t("narrowed.categoryDescription", { name: list.category.name })
    : t("description");
  // As the lists of Problems are (ADR 0026): a later page is the same list further on, so each
  // list has one canonical address, without `pagina`. Search engines index the whole list, and a
  // Category's once it holds a Solution; an empty one, and any list with a Tag, they only follow.
  const canonical = solutionListPath(view);
  const indexed =
    !isNarrowed(view) || (view.tag === undefined && list.total > 0);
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
// Public page's cards; narrowed at ?categoria=<slug> and ?etiqueta=<tag>, alone or together, to
// those filed under that Category and carrying that Tag themselves (ADR 0027). It has the frame of
// the list of Problems, and no order to choose yet; its row links only the Categories that hold a
// Solution. The API answers the same list to everyone, and a Solution's card holds no pill, so the
// session is read only to send a Member on an older consent to the re-consent page, as every list
// does.
export default async function SolutionListPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const [{ view, page, list }, categories, t] = await Promise.all([
    solutionListOf(await searchParams),
    listSolutionCategories(),
    getTranslations("SolutionList"),
    currentMemberWithCurrentConsent(),
  ]);
  return (
    <ListFrame
      view={view}
      page={page}
      list={list}
      pathOf={solutionListPath}
      categories={categories}
      heading={t("heading")}
      intro={t("intro")}
      empty={
        isNarrowed(view) ? (
          <EmptyState title={t("narrowed.empty")} />
        ) : (
          <EmptyState
            title={t("empty.title")}
            body={t("empty.body")}
            action={
              <Link className="button" href="/">
                {t("empty.toProblems")}
              </Link>
            }
          />
        )
      }
    >
      <SolutionList solutions={list.items} />
    </ListFrame>
  );
}
