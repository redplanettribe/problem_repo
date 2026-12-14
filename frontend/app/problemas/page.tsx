import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { listPath, narrowedListOf } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { ListPage } from "../_components/list-page";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  // Read here too, so what the API answers 404 for, and a `pagina` past the last page, are the
  // 404 page with its real status, and an address with nothing to narrow redirects, before the
  // page renders anything.
  const [{ view, list }, t, openGraph] = await Promise.all([
    narrowedListOf(await searchParams),
    getTranslations("HomePage"),
    siteOpenGraph(),
  ]);
  const title = list.category
    ? t("narrowed.categoryTitle", { name: list.category.name })
    : t("narrowed.tagTitle", { tag: list.tag ?? "" });
  const description = list.category
    ? t("narrowed.categoryDescription", { name: list.category.name })
    : t("description");
  // Another order or a later page is the same list, so each narrowed list has one canonical
  // address. Search engines index a Category's list once it holds a Problem (ADR 0018); an
  // empty one, and any list with a Tag, which a Member typed and nobody reviewed, they only
  // follow to its Problems.
  const canonical = listPath({
    order: "newest",
    category: view.category,
    tag: view.tag,
  });
  const indexed = view.tag === undefined && list.total > 0;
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

// The list narrowed by a Category, a Tag or both, at /problemas?categoria=<slug> and
// ?etiqueta=<tag> (ADR 0026); with neither it redirects to the home list at `/`.
export default async function NarrowedListPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const [{ view, page, list }, member] = await Promise.all([
    narrowedListOf(await searchParams),
    currentMemberWithCurrentConsent(),
  ]);
  return (
    <ListPage view={view} page={page} list={list} loggedIn={member !== null} />
  );
}
