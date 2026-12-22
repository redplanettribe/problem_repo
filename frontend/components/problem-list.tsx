import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { CategoryLinks } from "@/components/filed-under";
import { PostedBy } from "@/components/posted-by";
import { VotePill } from "@/components/vote-pill";
import {
  type ProblemListItem,
  type ProblemSummary,
  logInToProblemPath,
  problemPath,
} from "@/lib/api/problems";
import type { VotedFrom } from "@/lib/api/votes";
import { narrowedListPath } from "@/lib/list-address";

// Only the excerpt, so the list stays something to scan; the title leads to the whole text on
// the Problem's own page. Each card's id is where the API sends the browser back after a press
// of its pill, `#problema-<number>`, so the person stays at the card.
//
// The home list and a Public page share these cards. A Public page lists its own Member's
// Hidden Problems to them, marked `hidden`: such a card says "Oculto" beside its title and has
// no pill, since nobody else could see a Vote counted. Without `from` a press of a pill lands
// on the Problem's page; without `loginPath` the logged-out pill leads to the login that comes
// back to that Problem.
//
// Every list sends how many Solutions address the Problem, which a card links to on the Problem's
// page, 0 included: an open Problem is told from an answered one here, and its link leads to where
// a Solution is proposed.
//
// The home list and the search results send each Problem's Categories, which its card names on
// its meta line; a Public page sends none, so its cards name none. Each kind of card is
// typed whole, so a read that stops sending what its cards show fails to compile.
type Card = ProblemSummary & { hidden?: boolean } & Partial<
    Pick<ProblemListItem, "categories">
  >;

export async function ProblemList({
  problems,
  loggedIn,
  from,
  loginPath,
}: {
  problems: ProblemListItem[] | (ProblemSummary & { hidden: boolean })[];
  loggedIn: boolean;
  from?: VotedFrom;
  loginPath?: string;
}) {
  const t = await getTranslations("Problem");
  return (
    <ol className="problem-list">
      {problems.map((problem: Card) => (
        <li key={problem.id}>
          <article className="problem" id={`problema-${problem.number}`}>
            <div className="problem-head">
              <h2>
                <Link href={problemPath(problem)}>{problem.title}</Link>
                {problem.hidden && (
                  <span className="hidden-badge">{t("hidden")}</span>
                )}
              </h2>
              {!problem.hidden && (
                <VotePill
                  post="Problem"
                  on={problem}
                  loggedIn={loggedIn}
                  from={from}
                  loginPath={loginPath ?? logInToProblemPath(problem.number)}
                />
              )}
            </div>
            {problem.place !== null && (
              <p className="problem-place">{problem.place}</p>
            )}
            <p>{problem.excerpt}</p>
            <p className="problem-posted-by">
              <PostedBy
                postedBy={problem.postedBy}
                createdAt={problem.createdAt}
              />
              {" · "}
              <Link href={`${problemPath(problem)}#soluciones`}>
                {t("solutions", { count: problem.solutionCount })}
              </Link>
              {problem.categories !== undefined &&
                problem.categories.length > 0 && (
                  <>
                    {" · "}
                    <CategoryLinks
                      categories={problem.categories}
                      pathOf={narrowedListPath}
                    />
                  </>
                )}
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}
