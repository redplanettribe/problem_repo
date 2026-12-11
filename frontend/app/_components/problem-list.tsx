import { PublishedOn } from "@/components/published-on";
import type { Problem } from "@/lib/api/problems";

export function ProblemList({ problems }: { problems: Problem[] }) {
  return (
    <ol className="problem-list">
      {problems.map((problem) => (
        <li key={problem.id}>
          <article className="problem">
            <h2>{problem.title}</h2>
            <p>{problem.description}</p>
            <p className="problem-date">
              <PublishedOn createdAt={problem.createdAt} />
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}
