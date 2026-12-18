import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { cache } from "react";
import { ImageDeletion } from "@/components/image-deletion";
import { imageAlt } from "@/components/post-images";
import {
  deleteImagePath,
  imageDeletionPath,
  isImageKey,
} from "@/lib/api/images";
import { currentMember } from "@/lib/api/members";
import { logInToProblemPath, problemPath } from "@/lib/api/problems";
import { problemAt } from "@/lib/problem-address";

// The Image a confirmation page is for, and its Problem, by the rules of the page that removes a
// Problem: only its poster may open it, Hidden or not and Blocked or not, since deleting only
// takes content off the site, and without asking for consent to the Privacy notice in force.
// Nobody logged in is sent to log in and come back to the Problem. Anyone else's Problem, and a
// key that is not one of this Problem's Images (another Problem's, a deleted one's, or none at
// all), is the 404 page. A key that could be no Image's is the 404 page before the Problem is
// read, so the redirect to the current address never carries it. Cached for the request, since
// the metadata and the page both ask, and `problemAt` caches by its arguments, among them the
// function that builds the current address.
const deletableAt = cache(async (segment: string, key: string) => {
  if (!isImageKey(key)) notFound();
  const [problem, member] = await Promise.all([
    problemAt(segment, (current) => imageDeletionPath(current, key)),
    currentMember(),
  ]);
  if (!member) redirect(logInToProblemPath(problem.number));
  if (!problem.postedByMe) notFound();
  const image = problem.images.find((one) => one.key === key);
  if (!image) notFound();
  return { problem, image };
});

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/foto/[key]/eliminar">): Promise<Metadata> {
  const { address, key } = await params;
  const [, t] = await Promise.all([
    deletableAt(address, key),
    getTranslations("ImageDeletionPage"),
  ]);
  return {
    title: t("title"),
    // A confirmation behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The confirmation page of deleting one Image, at the address of the form that adds one
// followed by the Image's key and /eliminar: the confirmation a Solution's poster uses too, in the
// Problem's copy.
export default async function ImageDeletionPage({
  params,
}: PageProps<"/problemas/[address]/foto/[key]/eliminar">) {
  const { address, key } = await params;
  const [{ problem, image }, tProblem] = await Promise.all([
    deletableAt(address, key),
    getTranslations("ProblemPage"),
  ]);
  return (
    <ImageDeletion
      namespace="ImageDeletionPage"
      title={problem.title}
      image={image}
      alt={imageAlt(image, tProblem("imageAlt", { title: problem.title }))}
      action={deleteImagePath(problem.number, image.key)}
      cancelHref={problemPath(problem)}
    />
  );
}
