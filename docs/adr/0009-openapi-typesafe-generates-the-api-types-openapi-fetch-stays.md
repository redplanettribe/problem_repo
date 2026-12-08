# openapi-typesafe generates the API types, and openapi-fetch stays the client

The frontend's API types (`frontend/lib/api-types.ts`) are generated from `backend/openapi.json` by [`openapi-typesafe`](https://github.com/openapi-typesafe/openapi-typesafe), pinned to an exact version as a dev dependency.
It replaces `openapi-typescript`, which entered maintenance mode on 2026-09-19 with no further releases, security fixes included ([openapi-ts/openapi-typescript#2874](https://github.com/openapi-ts/openapi-typescript/issues/2874)).
`openapi-typescript` also crashes under TypeScript 7, because 7.0 ships without the JS compiler API it builds its output with ([openapi-ts/openapi-typescript#2841](https://github.com/openapi-ts/openapi-typescript/issues/2841)).
`openapi-typesafe` is a fork that emits the same `paths` type and the same CLI options, and writes its output as text instead of through the compiler API.
With TypeScript 7.0.2, both `pnpm check:api` and `pnpm typecheck` pass.

`openapi-fetch` stays the typed client, unchanged.
It ships to production, so its frozen code, which we already trust, is preferred over a new release-candidate client.
The new dependency is a dev tool that runs only at generation time.
The `gen:api` and `check:api` scripts keep their names and contract: `just gen` rewrites the committed types, and `just check-frontend` fails when they drift from the spec.

## Considered Options

- **Kubb**: actively maintained, works on TypeScript 7, and has `--check --diff`.
  It generates a function per operation rather than one `paths` type, so every call site and the middleware in `lib/api.ts` would change, and there would be more generated code to review.
  It is the exit if `openapi-typesafe` goes quiet.
- **orval**: generates a full SDK, so the request-id and logging middleware would have to be rebuilt on its client, and much more generated code would land in pull requests.
- **`@hey-api/openapi-ts`**: its stable release crashes on TypeScript 7, it has had no release since June 2026, and it also generates an SDK.
- **Keep `openapi-typescript` next to a TypeScript 6 install under an `npm:` alias** (`@typescript/typescript6`), as the TypeScript 7.0 announcement suggests.
  It passed `just check-frontend` on Renovate's TypeScript 7 branch, but it means running two compilers indefinitely and keeping an unmaintained generator in the toolchain.

## Consequences

- The generated file's header names `openapi-typesafe`, and that header was the only change to it when the generator was switched.
- `openapi-typesafe` is a release candidate (`1.0.0-rc.N`), a fork about a month old with a single maintainer, and its output may still change before 1.0.0.
  The exact pin means every update arrives as a Renovate pull request, where `check:api` and the diff of `lib/api-types.ts` show any change in output.
- Its `typescript` and `@typescript/typescript6` peer dependencies are optional and serve only a legacy AST helper API that the CLI does not load, so the frontend keeps a single TypeScript.
- `openapi-fetch` 0.17.0 also comes from the frozen `openapi-typescript` monorepo, so it gets no fixes either.
  It is small, has no runtime dependencies besides `openapi-typescript-helpers`, and type-checks under TypeScript 7.
- Revisit if `openapi-typesafe` stops releasing or its 1.0.0 changes the `paths` shape (move to Kubb), or if `openapi-fetch` breaks under a later TypeScript.
