---
type: llm
---

PASS if the code the reply proposes retries the request under the same request ID: one
`requestId:` made from the same session and the order's own token (the order ID), reused for
every attempt, with a bound or a backoff, and the reply says that a retry under the same request ID
cannot run the sale twice.
FAIL if any retry makes a new request ID (a new token, a counter or time in the token, a new
session), or if the reply says a retry may sell twice and so must not be done.
