import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { EmptyState } from "@/components/empty-state";
import { ListFrame } from "@/components/list-frame";
import { OrderLinks } from "@/components/order-links";
import { ProblemList } from "@/components/problem-list";
import { type ProblemListPage, listCategories } from "@/lib/api/problems";
import { type ListView, isNarrowed, listPath } from "@/lib/list-address";

/**
 * The list of Problems, at `/` and narrowed at /problemas: the frame it shares with the list of
 * Solutions, with every Category in its row, and between that row and the cards the order links.
 *
 * A press of a pill on a narrowed list lands on the Problem's page, as one in the search results
 * does, since the API sends a Vote back only to the home list in either order.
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
    <ListFrame
      view={view}
      page={page}
      list={list}
      pathOf={listPath}
      categories={categories}
      heading={t("heading")}
      intro={t("intro")}
      notices={notices}
      empty={
        narrowed ? (
          <EmptyState title={t("narrowed.empty")} />
        ) : (
          <EmptyState title={t("empty.title")} body={t("empty.body")} />
        )
      }
    >
      <OrderLinks view={view} />
      <ProblemList problems={list.items} loggedIn={loggedIn} {...comeBack} />
    </ListFrame>
  );
}
