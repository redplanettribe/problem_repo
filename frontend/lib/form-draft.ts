// The draft of a form: what a Member typed in it, kept in the tab's sessionStorage and nowhere else
// (ADR 0019). The pages name a draft and the Client Components of components/form-draft/ read and
// write it. Without storage, or with it full, there is no draft and nothing is said.

const PREFIX = "draft:";

// Which draft the form posted last from this tab holds, so that the page saying it was posted clears
// that one and no other. Outside PREFIX, since it is no draft.
const POSTED_KEY = "draft-posted";

/** The forms that keep a draft. Each name ends in a slash, so that none begins another. */
export const DRAFT_FORMS = {
  newProblem: "problem/new/",
  problemEdit: (number: number) => `problem/${number}/edit/`,
  /** Every new Solution for one Problem, or, with null, for the Problem its own form asks for. */
  newSolutions: (problem: number | null) => `solution/new/${problem ?? "any"}/`,
  newSolution: (problem: number | null, repositoryUrl: string) =>
    `solution/new/${problem ?? "any"}/${encodeURIComponent(repositoryUrl)}/`,
  solutionEdit: (number: number) => `solution/${number}/edit/`,
} as const;

/**
 * The key of the draft of `form` for one Member. A Username is never given to somebody else
 * (ADR 0017), so another Member on the same tab never reads it.
 */
export function draftKey(
  form: string,
  member: { usernameFolded: string },
): string {
  return `${PREFIX}${form}${member.usernameFolded}`;
}

/** What a page tells its form of the draft: its key, and whether the form opens with it. */
export type FormDraftSettings = { draftKey: string; restore: boolean };

/** Spread on the link that leaves the form for good, whose press clears the draft. */
export const CANCELS_THE_DRAFT = { "data-cancels-draft": "" };

/** Spread on a hidden field that holds what the Member typed, which the draft fills in too. */
export const TYPED_BY_THE_MEMBER = { "data-typed": "" };

export type Draft = {
  /** The name and the value of each field, as the form would send them. */
  fields: [name: string, value: string][];
  /** Whether the form was then sent as a GET of its own page, whose address holds the fields. */
  searching: boolean;
};

// Reading `sessionStorage` throws where the browser denies it, and writing where it is full.
function withStorage<Result>(
  work: (storage: Storage) => Result,
  otherwise: Result,
): Result {
  try {
    return work(window.sessionStorage);
  } catch {
    return otherwise;
  }
}

export function readDraft(key: string): Draft | null {
  return withStorage((storage) => {
    const stored = storage.getItem(key);
    return stored === null ? null : (JSON.parse(stored) as Draft);
  }, null);
}

export function hasDraft(key: string): boolean {
  return withStorage((storage) => storage.getItem(key) !== null, false);
}

/** Keeps `draft`, or nothing when it does not fit: an older text must not pass for this one. */
export function saveDraft(key: string, draft: Draft): void {
  const kept = withStorage((storage) => {
    storage.setItem(key, JSON.stringify(draft));
    return true;
  }, false);
  if (!kept) clearDraft(key);
}

export function clearDraft(key: string): void {
  withStorage((storage) => storage.removeItem(key), undefined);
}

export function clearEveryDraft(): void {
  withStorage((storage) => {
    Object.keys(storage)
      .filter((key) => key.startsWith(PREFIX))
      .forEach((key) => storage.removeItem(key));
    storage.removeItem(POSTED_KEY);
  }, undefined);
}

/** Notes that the form of the draft `key` was posted, and its answer is awaited. */
export function markPosted(key: string): void {
  withStorage((storage) => storage.setItem(POSTED_KEY, key), undefined);
}

/** Notes that the post of the draft `key`, if there was one, was not stored. */
export function markNotStored(key: string): void {
  withStorage((storage) => {
    if (storage.getItem(POSTED_KEY) === key) storage.removeItem(POSTED_KEY);
  }, undefined);
}

/** Clears the draft last posted from this tab, when it is one of the forms `form` names. */
export function clearPostedDraft(form: string): void {
  withStorage((storage) => {
    const posted = storage.getItem(POSTED_KEY);
    if (posted === null || !posted.startsWith(`${PREFIX}${form}`)) return;
    storage.removeItem(posted);
    storage.removeItem(POSTED_KEY);
  }, undefined);
}
