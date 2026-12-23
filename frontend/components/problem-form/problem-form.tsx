import Link from "next/link";
import { getTranslations } from "next-intl/server";
import {
  CategoriesField,
  filingSentence,
  TagsField,
} from "@/components/filing-fields";
import { FormDraft } from "@/components/form-draft/form-draft";
import { problemPath } from "@/lib/api/problems";
import { CANCELS_THE_DRAFT, type FormDraftSettings } from "@/lib/form-draft";
import {
  type FormPurpose,
  FormRefused,
  formCopy,
  type ProblemRefusal,
} from "./form-refused";
import {
  DescriptionQuestion,
  PlaceQuestion,
  TitleQuestion,
} from "./problem-questions";

// The id of each question's field, keyed by the name of what it asks for; its hint and its
// limit take the same id with `-hint` and `-limit`. The last two are fields a Solution's form
// shares (filing-fields.tsx).
const FIELD_IDS = {
  title: "posting-title",
  description: "posting-description",
  place: "posting-place",
  categories: "posting-categories",
  tags: "posting-tags",
} as const;

type Field = keyof typeof FIELD_IDS;

/**
 * What the five questions open with: empty to post, the Problem as stored to edit it, its
 * Categories by slug and its Tags written into the field as the Member would type them.
 */
export type FormValues = {
  title: string;
  description: string;
  place: string;
  categories: string[];
  tags: string;
};

const EMPTY: FormValues = {
  title: "",
  description: "",
  place: "",
  categories: [],
  tags: "",
};

// The five questions, each with its hint above the field and its limit as text, and the
// actions. A plain form the browser itself posts to the Rust API at `action`, which answers 303
// to the Problem's page or back here with why; it works without JavaScript. `required` and `maxlength` let the
// browser stop a blank or long answer first; a browser counts some characters as two, so it
// may stop a text slightly before the API would, never after. Nothing typed travels in the URL, so
// the server renders a refused form with what it opened with, empty to post and as stored to edit, and
// one summary at the top; the browser then fills it in from the `draft` it kept. `refusal` is why, null when nothing was
// refused; `postedBefore` and `tag` are what travels with it, the number of the Problem a duplicate
// leads to and the Tag refused.
export async function ProblemForm({
  purpose,
  action,
  cancelHref,
  values = EMPTY,
  draft,
  refusal,
  postedBefore,
  tag,
}: {
  purpose: FormPurpose;
  action: string;
  cancelHref: string;
  values?: FormValues;
  draft: FormDraftSettings;
  refusal: ProblemRefusal | null;
  postedBefore: number | null;
  tag: string;
}) {
  const copy = await formCopy(purpose);
  const invalidField: Field | undefined =
    typeof refusal === "object" ? refusal?.field : undefined;
  const question = (field: "title" | "description" | "place") => ({
    id: FIELD_IDS[field],
    name: field,
    value: values[field],
    invalid: invalidField === field,
  });

  return (
    <form className="posting-form" method="post" action={action}>
      <FormDraft {...draft} />
      {refusal !== null && (
        <FormRefused
          purpose={purpose}
          draftKey={draft.draftKey}
          reason={
            <Reason
              refusal={refusal}
              blockLifted={copy.blockLifted}
              postedBefore={postedBefore}
              tag={tag}
            />
          }
          formBelow="stored"
        />
      )}
      <ol className="posting-questions">
        <li>
          <TitleQuestion {...question("title")} />
        </li>
        <li>
          <DescriptionQuestion {...question("description")} rows={12} />
        </li>
        <li>
          <PlaceQuestion {...question("place")} />
        </li>
        <li>
          <CategoriesField
            id={FIELD_IDS.categories}
            ticked={values.categories}
            invalid={invalidField === "categories"}
          />
        </li>
        <li>
          <TagsField
            id={FIELD_IDS.tags}
            post="Problem"
            value={values.tags}
            invalid={invalidField === "tags"}
          />
        </li>
      </ol>
      <div className="posting-actions">
        <button type="submit">{copy.submit}</button>
        <Link href={cancelHref} {...CANCELS_THE_DRAFT}>
          {copy.cancel}
        </Link>
      </div>
    </form>
  );
}

// Why the form was refused, over the form: a rule links to the field that breaks it. A block or a
// cap has passed since, or its sentence would be in the form's place, so the Member is told that
// their text was not saved rather than shown a bare form.
async function Reason({
  refusal,
  blockLifted,
  postedBefore,
  tag,
}: {
  refusal: ProblemRefusal;
  blockLifted: string;
  postedBefore: number | null;
  tag: string;
}) {
  const t = await getTranslations("PostingPage");
  if (typeof refusal === "object") {
    const sentence =
      refusal.field === "categories" || refusal.field === "tags"
        ? await filingSentence(refusal, tag)
        : t(refusal.copy);
    return <a href={`#${FIELD_IDS[refusal.field]}`}>{sentence}</a>;
  }
  if (refusal === "refused.blockLifted") return blockLifted;
  if (refusal !== "refused.duplicate" || postedBefore === null) {
    return t(refusal);
  }
  return (
    <>
      {t(refusal)}{" "}
      {/* The bare number: the Problem's page answers 308 to its address with the slug. */}
      <Link href={problemPath({ number: postedBefore, slug: "" })}>
        {t("refused.seeDuplicate")}
      </Link>
    </>
  );
}
