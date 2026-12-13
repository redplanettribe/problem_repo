import Link from "next/link";
import { PostedBy } from "@/components/posted-by";
import { VotePill } from "@/components/vote-pill";
import { type ProblemListItem, problemPath } from "@/lib/api/problems";
import type { VotedFrom } from "@/lib/api/votes";

// Only the excerpt, so the list stays something to scan; the title leads to the whole text on
// the Problem's own page. Each card's id is where the API sends the browser back after a press
// of its pill, `#problema-<number>`, so the person stays at the card.
export function ProblemList({
  problems,
  loggedIn,
  from,
  loginPath,
}: {
  problems: ProblemListItem[];
  loggedIn: boolean;
  from: VotedFrom;
  loginPath: string;
}) {
  return (
    <ol className="problem-list">
      {problems.map((problem) => (
        <li key={problem.id}>
          <article className="problem" id={`problema-${problem.number}`}>
            <div className="problem-head">
              <h2>
                <Link href={problemPath(problem)}>{problem.title}</Link>
              </h2>
              <VotePill
                problem={problem}
                loggedIn={loggedIn}
                from={from}
                loginPath={loginPath}
              />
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
