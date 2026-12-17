import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { problemPath } from "@/lib/api/problems";
import type { AddressedProblem } from "@/lib/api/solutions";

// The Problems a Solution addresses, each with its count of Votes, in the order the API answers
// them: the one it was said of first leading. The count is not a pill: a Vote is cast where the
// Problem can be read.
export async function AddressedProblems({
  problems,
}: {
  problems: AddressedProblem[];
}) {
  const t = await getTranslations("SolutionPage");
  if (problems.length === 0) return t("noProblems");
  return (
    <ul className="addressed-problems">
      {problems.map((problem) => (
        <li key={problem.number}>
          <Link href={problemPath(problem)}>{problem.title}</Link>{" "}
          <span className="addressed-votes">
            <span aria-hidden="true">{`▲ ${problem.votes}`}</span>
            <span className="visually-hidden">
              {t("votes", { count: problem.votes })}
            </span>
          </span>
        </li>
      ))}
    </ul>
  );
}
