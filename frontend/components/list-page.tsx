import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CategoryRow } from "@/components/category-row";
import { EmptyState } from "@/components/empty-state";
import { OrderLinks } from "@/components/order-links";
import { PageLinks } from "@/components/page-links";
import { ProblemList } from "@/components/problem-list";
import { type ProblemListPage, listCategories } from "@/lib/api/problems";
import { type ListView, isNarrowed, listPath } from "@/lib/list-address";
import { lastPageOf } from "@/lib/page-number";

/**
 * The list of Problems, at `/` and narrowed at /problemas: the heading, the row of Categories,
 * the order links, the cards and the page links. Every link keeps the rest of `view`.
 *
 * Narrowed by a Category, its name is the heading and the intro goes; narrowed by a Tag, a line
 * under the heading names it with a link that takes it off. A press of a pill on a narrowed list
 * lands on the Problem's page, as one in the search results does, since the API sends a Vote
 * back only to the home list in either order.
 */
export async function ListPage({
  view,
  page,
  list,
  loggedIn,
  notices,
}: {
  view: ListView;
  page: number;
  list: ProblemListPage;
  loggedIn: boolean;
  notices?: ReactNode;
}) {
  const [categories, t] = await Promise.all([
    listCategories(),
    getTranslations("HomePage"),
  ]);
  const narrowed = isNarrowed(view);
  // Where a press of a pill comes back to, and the login a logged-out one leads to: the home
  // list in its order, through `desde` and `destino`.
  const comeBack = narrowed
    ? {}
    : view.order === "votes"
      ? ({
          from: "mas-votados",
          loginPath: "/entrar?destino=mas-votados",
        } as const)
      : ({ from: "lista", loginPath: "/entrar" } as const);
  return (
    <main className="page">
      {notices}
      <header className="page-header list-header">
        <div>
          <h1>{list.category?.name ?? t("heading")}</h1>
          {list.category === null && <p>{t("intro")}</p>}
          {list.tag !== null && (
            <p className="list-narrowed-by">
              {t.rich("narrowed.byTag", {
                tag: list.tag,
                remove: (text) => (
                  <Link href={listPath({ ...view, tag: undefined })}>
                    {text}
                  </Link>
                ),
              })}
            </p>
          )}
        </div>
        <Link className="button" href="/publicar">
          {t("post")}
        </Link>
      </header>
      <CategoryRow
        categories={categories}
        chosen={view.category}
        pathOf={(category) => listPath({ ...view, category })}
      />
      {list.items.length === 0 ? (
        narrowed ? (
          <EmptyState title={t("narrowed.empty")} />
        ) : (
          <EmptyState title={t("empty.title")} body={t("empty.body")} />
        )
      ) : (
        <>
          <OrderLinks view={view} />
          <ProblemList
            problems={list.items}
            loggedIn={loggedIn}
            {...comeBack}
          />
          <PageLinks
            page={page}
            last={lastPageOf(list)}
            pathOf={(to) => listPath(view, to)}
          />
        </>
      )}
    </main>
  );
}
