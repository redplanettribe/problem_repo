import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { CommentCount } from "@/components/comment-count";
import { PostedBy } from "@/components/posted-by";
import { RepositoryLink } from "@/components/repository-link";
import { SolutionFiling } from "@/components/solution-filing";
import { VotePill } from "@/components/vote-pill";
import { WhereToUseLink } from "@/components/where-to-use-link";
import { problemPath } from "@/lib/api/problems";
import {
  type FirstProblem,
  type SolutionSummary,
  logInToSolutionPath,
  solutionPath,
} from "@/lib/api/solutions";
import type { VotedFrom } from "@/lib/api/votes";

// Solutions as cards of the shape of a Problem's, for any list of them. Only a Public page sends
// `hidden`, and `true` only to its own Member: such a card says "Oculto" beside its name. A card
// names the Problem the Solution was said to address first and how many more it does, and shows no
// such line once they are all gone; it links the Solution's own Categories and Tags; and it says how
// many Comments the Solution has, 0 included, as a Problem's card does.
//
// `heading` is the level of a card's title, as on a Problem's card.
//
// Each card's id is where the API sends the browser back after a press of its pill,
// `#solucion-<number>`. Without `from` a press lands on the Solution's page, as on a Problem's
// card; logged out, the pill always leads to the login that comes back to that Solution. A Hidden
// one has no pill, since nobody else could see a Vote counted.
export async function SolutionList({
  solutions,
  loggedIn,
  from,
  heading: Heading = "h2",
}: {
  solutions: (SolutionSummary & { hidden?: boolean })[];
  loggedIn: boolean;
  from?: VotedFrom;
  heading?: "h2" | "h3";
}) {
  const t = await getTranslations("Solution");
  return (
    <ol className="solution-list">
      {solutions.map((solution) => (
        <li key={solution.id}>
          <article className="solution-card" id={`solucion-${solution.number}`}>
            <div className="solution-head">
              <Heading>
                <Link href={solutionPath(solution)}>{solution.name}</Link>
                {solution.repository.licence !== null && (
                  <span className="licence-badge">
                    {solution.repository.licence}
                  </span>
                )}
                {solution.hidden && (
                  <span className="hidden-badge">{t("hidden")}</span>
                )}
              </Heading>
              {!solution.hidden && (
                <VotePill
                  kind="Solution"
                  on={solution}
                  loggedIn={loggedIn}
                  from={from}
                  loginPath={logInToSolutionPath(solution.number)}
                />
              )}
            </div>
            <p className="solution-repository">
              <RepositoryLink repository={solution.repository} />
            </p>
            <p>{solution.excerpt}</p>
            {solution.firstProblem !== null && (
              <AddressesLine
                problem={solution.firstProblem}
                more={solution.problemCount - 1}
              />
            )}
            <SolutionFiling solution={solution} />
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
              {" · "}
              <CommentCount
                post={{
                  kind: "solution",
                  number: solution.number,
                  slug: solution.slug,
                }}
                count={solution.commentCount}
              />
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}

async function AddressesLine({
  problem,
  more,
}: {
  problem: FirstProblem;
  more: number;
}) {
  const t = await getTranslations("Solution");
  return (
    <p className="solution-addresses">
      {t.rich("addresses", {
        title: problem.title,
        more,
        problem: (chunks) => <Link href={problemPath(problem)}>{chunks}</Link>,
      })}
    </p>
  );
}
