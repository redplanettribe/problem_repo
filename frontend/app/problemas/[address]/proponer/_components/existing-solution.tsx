import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { type Problem, problemPath } from "@/lib/api/problems";
import {
  type ProposedSolution,
  sayItAddressesPath,
  solutionPath,
} from "@/lib/api/solutions";

// The Solution the Repository already is, with its name and excerpt so nobody confirms the wrong
// one, and the plain form with no field that says it addresses this Problem too.
export async function ExistingSolution({
  problem,
  solution,
}: {
  problem: Problem;
  solution: ProposedSolution;
}) {
  const t = await getTranslations("ProposalPage");
  return (
    <section className="existing-solution" aria-labelledby="ya-es-solucion">
      <div>
        <h2 id="ya-es-solucion">{t("existing.heading")}</h2>
        <p>
          <Link className="solution-name" href={solutionPath(solution)}>
            {solution.name}
          </Link>
        </p>
        <p className="solution-excerpt">{solution.excerpt}</p>
      </div>
      <form
        className="proposal-actions"
        method="post"
        action={sayItAddressesPath(problem.number, solution.number)}
      >
        <button type="submit" className="button">
          {t("existing.submit")}
        </button>
        <Link href={problemPath(problem)}>{t("cancel")}</Link>
      </form>
    </section>
  );
}
