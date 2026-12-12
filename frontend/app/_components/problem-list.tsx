import Link from "next/link";
import { PostedBy } from "@/components/posted-by";
import { type ProblemListItem, problemPath } from "@/lib/api/problems";

// Only the excerpt, so the list stays something to scan; the title leads to the whole text on
// the Problem's own page.
export function ProblemList({ problems }: { problems: ProblemListItem[] }) {
  return (
    <ol className="problem-list">
      {problems.map((problem) => (
        <li key={problem.id}>
          <article className="problem">
            <h2>
              <Link href={problemPath(problem)}>{problem.title}</Link>
            </h2>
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
