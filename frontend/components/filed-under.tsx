import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { Fragment, type ReactNode } from "react";
import type { Category } from "@/lib/api/problems";
import { narrowedListPath } from "@/lib/list-address";

// A card, a search result and a Problem's page say a Problem's Categories the same way: links to
// each Category's list, separated by "·". A screen reader hears "Categorías:" first, which the
// eye takes from where the links sit.
export async function CategoryLinks({
  categories,
}: {
  categories: Category[];
}) {
  const t = await getTranslations("Problem");
  return (
    <span className="category-links">
      <span className="visually-hidden">{`${t("categories")} `}</span>
      {separated(
        categories.map((category) => (
          <Link
            key={category.slug}
            href={narrowedListPath({ category: category.slug })}
          >
            {category.name}
          </Link>
        )),
      )}
    </span>
  );
}

// Only a Problem's own page carries its Tags, after its Categories and quieter than them: a
// Category is the subject the maintainers chose, a Tag a word its poster typed.
export async function TagLinks({ tags }: { tags: string[] }) {
  const t = await getTranslations("Problem");
  return (
    <span className="tag-links">
      <span className="visually-hidden">{`${t("tags")} `}</span>
      {separated(
        tags.map((tag) => (
          <Link key={tag} href={narrowedListPath({ tag })}>
            {tag}
          </Link>
        )),
      )}
    </span>
  );
}

function separated(links: ReactNode[]): ReactNode[] {
  return links.map((link, index) => (
    <Fragment key={index}>
      {index > 0 && " · "}
      {link}
    </Fragment>
  ));
}
