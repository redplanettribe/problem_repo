import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { Category } from "@/lib/api/problems";

/**
 * The row of links above a list that narrows it by Category: "Todas", then `categories`, in the
 * order given: every one above the list of Problems, those that hold a Solution above that of
 * Solutions. The chosen one, or "Todas" when none is, is marked as the order links mark
 * theirs. `pathOf` builds the address of the list narrowed by a slug, or of all of it for
 * undefined, so each list keeps the rest of its own view within its own address.
 */
export async function CategoryRow({
  categories,
  chosen,
  pathOf,
}: {
  categories: Category[];
  chosen: string | undefined;
  pathOf: (category: string | undefined) => string;
}) {
  const t = await getTranslations("CategoryRow");
  return (
    <nav className="category-row" aria-label={t("label")}>
      <Link
        href={pathOf(undefined)}
        aria-current={chosen === undefined ? "page" : undefined}
      >
        {t("all")}
      </Link>
      {categories.map(({ slug, name }) => (
        <Link
          key={slug}
          href={pathOf(slug)}
          aria-current={chosen === slug ? "page" : undefined}
        >
          {name}
        </Link>
      ))}
    </nav>
  );
}
