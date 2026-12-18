import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { ImageForm } from "@/components/image-form";
import { addSolutionImagePath, solutionImageFormPath } from "@/lib/api/images";
import { logInToSolutionPath, solutionPath } from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { solutionAt } from "@/lib/solution-address";

// The Solution this page adds an Image to, by the rules of a Problem's: only the Member who posted
// it, and never once it is Hidden, as for the edit page, so a Hidden one, and anyone else's, is
// the 404 page. Nobody logged in is sent to log in and come back to the Solution; a Member whose
// consent is to an older Privacy notice is asked to accept the current one first.
async function addableAt(segment: string) {
  const [solution, member] = await Promise.all([
    solutionAt(segment, solutionImageFormPath),
    currentMemberWithCurrentConsent(),
  ]);
  if (!member) redirect(logInToSolutionPath(solution.number));
  if (!solution.postedByMe || solution.hidden) notFound();
  return solution;
}

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]/imagen">): Promise<Metadata> {
  const { address } = await params;
  const [, t] = await Promise.all([
    addableAt(address),
    getTranslations("SolutionImagePage"),
  ]);
  return {
    title: t("title"),
    // A form behind a login, not content: the Solution's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The page where a Solution's poster adds one Image, at its address followed by /imagen, which
// answers 308 and 404 by the same rules as the Solution's page: a Problem's form, guidance and
// refusals, in the copy that says "imagen".
export default async function SolutionImagePage({
  params,
  searchParams,
}: PageProps<"/soluciones/[address]/imagen">) {
  const { address } = await params;
  const [solution, { error }] = await Promise.all([
    addableAt(address),
    searchParams,
  ]);
  return (
    <ImageForm
      namespace="SolutionImagePage"
      title={solution.name}
      count={solution.images.length}
      imageAdding={solution.imageAdding}
      error={error}
      action={addSolutionImagePath(solution.number)}
      back={solutionPath(solution)}
    />
  );
}
