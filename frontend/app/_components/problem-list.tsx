import { getFormatter, getTranslations } from "next-intl/server";
import type { Problem } from "@/lib/api/problems";

export async function ProblemList({ problems }: { problems: Problem[] }) {
  const [t, format] = await Promise.all([
    getTranslations("HomePage"),
    getFormatter(),
  ]);

  return (
    <ol className="problem-list">
      {problems.map((problem) => (
        <li key={problem.id}>
          <article className="problem">
            <h2>{problem.title}</h2>
            <p>{problem.description}</p>
            <p className="problem-date">
              <time dateTime={problem.createdAt}>
                {t("publishedOn", {
                  date: format.dateTime(new Date(problem.createdAt), {
                    dateStyle: "long",
                  }),
                })}
              </time>
            </p>
          </article>
        </li>
      ))}
    </ol>
  );
}
