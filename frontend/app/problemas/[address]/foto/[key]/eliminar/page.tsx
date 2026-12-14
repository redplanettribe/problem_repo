/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Image already sized, so a plain <img> points at its route. */
import type { Metadata } from "next";
import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { cache } from "react";
import {
  deleteImagePath,
  imageRemovalPath,
  smallImagePath,
} from "@/lib/api/images";
import { currentMember } from "@/lib/api/members";
import { logInToProblemPath, problemPath } from "@/lib/api/problems";
import { problemAt } from "@/lib/problem-address";
import { imageAlt } from "../../../_components/problem-images";

// An Image's key as the API makes it: 32 lowercase hexadecimal digits.
const KEY = /^[0-9a-f]{32}$/;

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
  if (!KEY.test(key)) notFound();
  const [problem, member] = await Promise.all([
    problemAt(segment, (current) => imageRemovalPath(current, key)),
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
    getTranslations("ImageRemovalPage"),
  ]);
  return {
    title: t("title"),
    // A confirmation behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The confirmation page of deleting one Image, at the address of the form that adds one
// followed by the Image's key and /eliminar, shaped like the page that removes a Problem: what
// is deleted, the Image small so the poster sees it is the one they meant, and that deleting
// cannot be undone, so a stray click deletes nothing. Opening it changes nothing; "Sí,
// eliminar" does, and "Cancelar" goes back to the Problem.
export default async function ImageRemovalPage({
  params,
}: PageProps<"/problemas/[address]/foto/[key]/eliminar">) {
  const { address, key } = await params;
  const [{ problem, image }, t, tProblem] = await Promise.all([
    deletableAt(address, key),
    getTranslations("ImageRemovalPage"),
    getTranslations("ProblemPage"),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("question", { title: problem.title })}</p>
      </header>
      {/* The stored width and height give it its shape before it loads; the stylesheet gives
          it its small size. */}
      <img
        className="image-to-delete"
        src={smallImagePath(image.key)}
        alt={imageAlt(image, tProblem("imageAlt", { title: problem.title }))}
        width={image.width}
        height={image.height}
      />
      {/* A plain form the browser itself posts to the Rust API, which deletes the Image and
          answers 303 to the Problem's page; it works without JavaScript. A second press
          deletes nothing more and lands on the Problem. */}
      <form
        className="form"
        method="post"
        action={deleteImagePath(problem.number, image.key)}
      >
        <button type="submit">{t("confirm")}</button>
      </form>
      <div className="form-links">
        <Link href={problemPath(problem)}>{t("cancel")}</Link>
      </div>
    </main>
  );
}
