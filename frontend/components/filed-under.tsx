import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { Fragment } from "react";
import type { Category } from "@/lib/api/problems";
import { narrowedListPath } from "@/lib/list-address";

// A card, a search result and a Problem's page say a Problem's Categories the same way, so a
// person learns one look for the way to a Category's list.
export async function CategoryLinks({
  categories,
}: {
  categories: Category[];
}) {
  return (
    <NarrowingLinks
      className="category-links"
      label="categories"
      links={categories.map(({ slug, name }) => ({
        text: name,
        href: narrowedListPath({ category: slug }),
      }))}
    />
  );
}

// Only a Problem's own page carries its Tags, after its Categories and quieter than them: a
// Category is the subject the maintainers chose, a Tag a word its poster typed.
export async function TagLinks({ tags }: { tags: string[] }) {
  return (
    <NarrowingLinks
      className="tag-links"
      label="tags"
      links={tags.map((tag) => ({
        text: tag,
        href: narrowedListPath({ tag }),
      }))}
    />
  );
}

// The eye tells a Category from a Tag by where and how the links are drawn; a screen reader
// hears the hidden label instead. None at all renders nothing, so no caller checks for it.
async function NarrowingLinks({
  className,
  label,
  links,
}: {
  className: string;
  label: "categories" | "tags";
  links: { text: string; href: string }[];
}) {
  const t = await getTranslations("Problem");
  if (links.length === 0) return null;
  return (
    <span className={className}>
      <span className="visually-hidden">{`${t(label)} `}</span>
      {links.map(({ text, href }, index) => (
        <Fragment key={href}>
          {index > 0 && " · "}
          <Link href={href}>{text}</Link>
        </Fragment>
      ))}
    </span>
  );
}
