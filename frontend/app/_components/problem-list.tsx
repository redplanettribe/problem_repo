import Link from "next/link";
import { PublishedOn } from "@/components/published-on";
import { type ProblemListItem, problemPath } from "@/lib/api/problems";

// The home page's Problems, newest first, each a card with its title linking to its page, its
// excerpt and its date.
export function ProblemList({ problems }: { problems: ProblemListItem[] }) {
  return (
    <ol className="problem-list">
      {problems.map((problem) => (
        <li key={problem.id}>
          <article className="problem">
            <h2>
              <Link href={problemPath(problem)}>{problem.title}</Link>
            </h2>
            <p>{problem.excerpt}</p>
            <p className="problem-date">
              <PublishedOn createdAt={problem.createdAt} />
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}
