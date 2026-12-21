import { CategoryLinks, TagLinks } from "@/components/filed-under";
import type { SolutionSummary } from "@/lib/api/solutions";
import { narrowedSolutionListPath } from "@/lib/solution-list-address";

/**
 * The line of a Solution's own Categories and Tags, each a link to the list of Solutions it narrows,
 * as its card and its page show it. One filed under none, as the release before posted them, and
 * with no Tag has no line.
 */
export function SolutionFiling({
  solution: { categories, tags },
}: {
  solution: Pick<SolutionSummary, "categories" | "tags">;
}) {
  if (categories.length === 0 && tags.length === 0) return null;
  return (
    <p className="solution-filing">
      <CategoryLinks
        categories={categories}
        pathOf={narrowedSolutionListPath}
      />
      <TagLinks tags={tags} pathOf={narrowedSolutionListPath} />
    </p>
  );
}
