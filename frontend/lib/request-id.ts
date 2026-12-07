// The request id that follows one request across Node and Rust (observability decision #29).
// proxy.ts accepts it from the incoming request or generates it at the edge of Node; Server
// Components forward it to the API, and both processes log it as `request_id`.

export const REQUEST_ID_HEADER = "x-request-id";

// An incoming id is honoured when it looks like an id; anything else is replaced, so a client
// cannot write arbitrary text into the logs.
const acceptable = /^[A-Za-z0-9._:-]{1,128}$/;

export function acceptOrGenerateRequestId(incoming: string | null): string {
  return incoming && acceptable.test(incoming) ? incoming : crypto.randomUUID();
}
