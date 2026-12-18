import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { ImageForm } from "@/components/image-form";
import { addImagePath, imageFormPath } from "@/lib/api/images";
import { logInToProblemPath, problemPath } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { problemAt } from "@/lib/problem-address";

// The Problem this page adds an Image to: only the Member who posted it, and never once it is
// Hidden, as for the edit page, so a Hidden one, and anyone else's, is the 404 page. Nobody
// logged in is sent to log in and come back to the Problem; a Member whose consent is to an
// older Privacy notice is asked to accept the current one first.
async function addableAt(segment: string) {
  const [problem, member] = await Promise.all([
    problemAt(segment, imageFormPath),
    currentMemberWithCurrentConsent(),
  ]);
  if (!member) redirect(logInToProblemPath(problem.number));
  if (!problem.postedByMe || problem.hidden) notFound();
  return problem;
}

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/foto">): Promise<Metadata> {
  const { address } = await params;
  const [, t] = await Promise.all([
    addableAt(address),
    getTranslations("ImagePage"),
  ]);
  return {
    title: t("title"),
    // A form behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The page where a Problem's poster adds one Image, at its address followed by /foto, which
// answers 308 and 404 by the same rules as the Problem's page: the form a Solution's poster uses
// too, in the Problem's copy.
export default async function ImagePage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/foto">) {
  const { address } = await params;
  const [problem, { error }] = await Promise.all([
    addableAt(address),
    searchParams,
  ]);
  return (
    <ImageForm
      namespace="ImagePage"
      title={problem.title}
      count={problem.images.length}
      imageAdding={problem.imageAdding}
      error={error}
      action={addImagePath(problem.number)}
      back={problemPath(problem)}
    />
  );
}
