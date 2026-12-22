import Link from "next/link";
import { getTranslations } from "next-intl/server";

/**
 * The links under a list that has more than one page: "Página 2 de 4" between "← Anterior" and
 * "Siguiente →", each a plain link, so they work without JavaScript. `pathOf` builds a page's
 * address, so any list can take this with its own query, such as the list of Problems with its order.
 * With one page there is nothing to link to, and it renders nothing.
 */
export async function PageLinks({
  page,
  last,
  pathOf,
}: {
  page: number;
  last: number;
  pathOf: (page: number) => string;
}) {
  if (last <= 1) return null;
  const t = await getTranslations("PageLinks");
  return (
    <nav className="page-links" aria-label={t("label")}>
      {/* An empty cell keeps "Página N de M" centred on the first and the last page. */}
      {page > 1 ? (
        <Link className="page-links-previous" href={pathOf(page - 1)}>
          {t("previous")}
        </Link>
      ) : (
        <span />
      )}
      <span aria-current="page">{t("current", { page, last })}</span>
      {page < last ? (
        <Link className="page-links-next" href={pathOf(page + 1)}>
          {t("next")}
        </Link>
      ) : (
        <span />
      )}
    </nav>
  );
}
