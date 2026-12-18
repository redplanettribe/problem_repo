import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { cache } from "react";
import { ImageDeletion } from "@/components/image-deletion";
import { imageAlt } from "@/components/post-images";
import {
  deleteSolutionImagePath,
  isImageKey,
  solutionImageDeletionPath,
} from "@/lib/api/images";
import { currentMember } from "@/lib/api/members";
import { logInToSolutionPath, solutionPath } from "@/lib/api/solutions";
import { solutionAt } from "@/lib/solution-address";

// The Image a confirmation page is for, and its Solution, by the rules of a Problem's: only its
// poster may open it, Hidden or not and Blocked or not, since deleting only takes content off the
// site, and without asking for consent to the Privacy notice in force. Nobody logged in is sent to
// log in and come back to the Solution. Anyone else's Solution, and a key that is not one of this
// Solution's Images, is the 404 page; a key that could be no Image's is, before the Solution is
// read, so the redirect to the current address never carries it. Cached for the request, since
// the metadata and the page both ask.
const deletableAt = cache(async (segment: string, key: string) => {
  if (!isImageKey(key)) notFound();
  const [solution, member] = await Promise.all([
    solutionAt(segment, (current) => solutionImageDeletionPath(current, key)),
    currentMember(),
  ]);
  if (!member) redirect(logInToSolutionPath(solution.number));
  if (!solution.postedByMe) notFound();
  const image = solution.images.find((one) => one.key === key);
  if (!image) notFound();
  return { solution, image };
});

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]/imagen/[key]/eliminar">): Promise<Metadata> {
  const { address, key } = await params;
  const [, t] = await Promise.all([
    deletableAt(address, key),
    getTranslations("SolutionImageDeletionPage"),
  ]);
  return {
    title: t("title"),
    // A confirmation behind a login, not content: the Solution's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The confirmation page of deleting one of a Solution's Images, at the address of the form that
// adds one followed by the Image's key and /eliminar: a Problem's confirmation, in the copy that
// says "imagen".
export default async function SolutionImageDeletionPage({
  params,
}: PageProps<"/soluciones/[address]/imagen/[key]/eliminar">) {
  const { address, key } = await params;
  const [{ solution, image }, tSolution] = await Promise.all([
    deletableAt(address, key),
    getTranslations("SolutionPage"),
  ]);
  return (
    <ImageDeletion
      namespace="SolutionImageDeletionPage"
      title={solution.name}
      image={image}
      alt={imageAlt(image, tSolution("imageAlt", { name: solution.name }))}
      action={deleteSolutionImagePath(solution.number, image.key)}
      cancelHref={solutionPath(solution)}
    />
  );
}
