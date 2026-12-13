import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { PostedBy } from "@/components/posted-by";
import { VotePill } from "@/components/vote-pill";
import {
  type ProblemListItem,
  logInToProblemPath,
  problemPath,
} from "@/lib/api/problems";
import type { VotedFrom } from "@/lib/api/votes";

// Only the excerpt, so the list stays something to scan; the title leads to the whole text on
// the Problem's own page. Each card's id is where the API sends the browser back after a press
// of its pill, `#problema-<number>`, so the person stays at the card.
//
// The home list and a Public page share these cards. A Public page lists its own Member's
// Hidden Problems to them, marked `hidden`: such a card says "Oculto" beside its title and has
// no pill, since nobody else could see a Vote counted. Without `from` a press of a pill lands
// on the Problem's page; without `loginPath` the logged-out pill leads to the login that comes
// back to that Problem.
export async function ProblemList({
  problems,
  loggedIn,
  from,
  loginPath,
}: {
  problems: (ProblemListItem & { hidden?: boolean })[];
  loggedIn: boolean;
  from?: VotedFrom;
  loginPath?: string;
}) {
  const t = await getTranslations("Problem");
  return (
    <ol className="problem-list">
      {problems.map((problem) => (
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
                  problem={problem}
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
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}
