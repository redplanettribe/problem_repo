import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { Fragment } from "react";
import type { Category } from "@/lib/api/problems";

// The address of the list, of the kind of the post the links are on, narrowed by a Category or a Tag.
type NarrowedPath = (
  narrowing: { category: string } | { tag: string },
) => string;

// A card, a search result and a post's page say its Categories the same way, so a person learns
// one look for the way to a Category's list.
export async function CategoryLinks({
  categories,
  pathOf,
}: {
  categories: Category[];
  pathOf: NarrowedPath;
}) {
  return (
    <NarrowingLinks
      className="category-links"
      label="categories"
      links={categories.map(({ slug, name }) => ({
        text: name,
        href: pathOf({ category: slug }),
      }))}
    />
  );
}

// A Problem's own page carries its Tags, and its card none; a Solution's card and page both do. They
// go after its Categories and quieter than them: a Category is the subject the maintainers chose, a
// Tag a word its poster typed.
export async function TagLinks({
  tags,
  pathOf,
}: {
  tags: string[];
  pathOf: NarrowedPath;
}) {
  return (
    <NarrowingLinks
      className="tag-links"
      label="tags"
      links={tags.map((tag) => ({
        text: tag,
        href: pathOf({ tag }),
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
  const t = await getTranslations("FiledUnder");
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
