import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { PostedBy } from "@/components/posted-by";
import { RepositoryLink } from "@/components/repository-link";
import { WhereToUseLink } from "@/components/where-to-use-link";
import { type SolutionSummary, solutionPath } from "@/lib/api/solutions";

// Solutions as cards of the shape of a Problem's, for any list of them. Only a Public page sends
// `hidden`, and `true` only to its own Member: such a card says "Oculto" beside its name.
export async function SolutionList({
  solutions,
}: {
  solutions: (SolutionSummary & { hidden?: boolean })[];
}) {
  const t = await getTranslations("Solution");
  return (
    <ol className="solution-list">
      {solutions.map((solution) => (
        <li key={solution.id}>
          <article className="solution-card">
            <h2>
              <Link href={solutionPath(solution)}>{solution.name}</Link>
              {solution.repository.licence !== null && (
                <span className="licence-badge">
                  {solution.repository.licence}
                </span>
              )}
              {solution.hidden && (
                <span className="hidden-badge">{t("hidden")}</span>
              )}
            </h2>
            <p className="solution-repository">
              <RepositoryLink repository={solution.repository} />
            </p>
            <p>{solution.excerpt}</p>
            <p className="solution-posted-by">
              {solution.whereToUse !== null && (
                <>
                  <WhereToUseLink whereToUse={solution.whereToUse} />
                  {" · "}
                </>
              )}
              <PostedBy
                post="Solution"
                postedBy={solution.postedBy}
                createdAt={solution.createdAt}
              />
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}
