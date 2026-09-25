# LearnQuest API

Gamified learning backend: **Rust + axum + async-graphql + SQLx + PostgreSQL**.
Learners register, pick a grade and subject, take free quizzes, and earn XP, mastery and streaks.
Admins author curriculum, questions and quizzes. No AI, payments, Redis, NATS or microservices in this MVP.

## Quick start

Requires Rust 1.85+, PostgreSQL 16, and the PostgreSQL CLI tools installed locally.

```bash
cp .env.example .env        # set JWT_SECRET (openssl rand -hex 32) and check DATABASE_URL
make db-check               # verify DATABASE_URL reaches local PostgreSQL
make run                    # applies migrations on boot, serves http://localhost:7777/graphql
make migrate                # apply migrations only (no sqlx-cli required)
make seed                   # all grades/subjects/quizzes + Grade 4 extension + demo learners
# `make demo-seed` and `make demo-users` are aliases for the same complete seed
make smoke                  # end-to-end check (needs curl + jq)
```

With the production Docker Compose file, run the same seed against the configured
database with:

```bash
docker compose --env-file .env.production -f compose.api.production.yaml run --rm api seed_demo_users
```

Open http://localhost:7777/graphql for GraphiQL. The first admin is created from
`BOOTSTRAP_ADMIN_EMAIL` / `BOOTSTRAP_ADMIN_PASSWORD` in `.env`.

### Private learning resources with RustFS

Resource metadata and preview images are public catalogue data. Original documents belong in a private RustFS bucket and are referenced in the database only by an object key such as `resources/grade-4/fractions.pdf`. The object key is never returned by GraphQL.

Configure the S3-compatible connection:

```env
S3_ENDPOINT=http://127.0.0.1:9000
S3_REGION=us-east-1
S3_BUCKET=orbit-resources
S3_ACCESS_KEY=replace-with-rustfs-access-key
S3_SECRET_KEY=replace-with-rustfs-secret-key
S3_FORCE_PATH_STYLE=true
S3_DOWNLOAD_EXPIRY_SECS=300
```

Keep `orbit-resources` private. Preview images should be uploaded to a separate public bucket/CDN and their public URL supplied as `previewImageUrl`. After Paystack verifies a resource purchase, the API creates a permanent entitlement. `resourceDownload(id:)` checks that entitlement and returns an S3 Signature V4 URL that expires after `S3_DOWNLOAD_EXPIRY_SECS` (clamped to 60–3600 seconds).

The admin uses an admin-only GraphQL mutation to create a signed `PUT` URL, then uploads the resource document directly from the browser. Configure the private bucket CORS policy to allow the admin-panel origin:

```json
[
  {
    "AllowedOrigins": ["http://localhost:3001", "https://admin.your-domain.example"],
    "AllowedMethods": ["PUT"],
    "AllowedHeaders": ["Content-Type"],
    "ExposeHeaders": ["ETag"],
    "MaxAgeSeconds": 3600
  }
]
```

Replace the production example origin, keep the bucket private, and grant the S3 access key `PutObject` and `GetObject` only for the configured resource bucket/prefix.

Prices use the currency's smallest unit: `20000` means KES 200. The resource payment flow is `initializeResourcePayment(resourceId:)`, Paystack checkout, `verifyResourcePayment(reference:)`, then `resourceDownload(id:)`.
Create the local database first and set `DATABASE_URL`; `make run` applies migrations.
Every normal API startup runs all pending embedded migrations before binding port 7777.
To migrate without starting the server, run `make migrate` or `cargo run --bin migrate`.
`make seed` (or `cargo run --bin seed_demo_users`) applies migrations and loads the
demo learner accounts through SQLx, without requiring `psql` or Docker. Current KICD
grade-subject mappings are installed by migrations. Placeholder quizzes are deliberately
not reseeded after archival. `make seed-generate` regenerates an unpublished draft SQL
catalogue for development only; reviewed releases must use the curriculum content pipeline.

Both demo learners use password `OrbitDemo123!`: `free.student@orbit.local`
has the normal daily/free-content restrictions, while `premium.student@orbit.local`
can start every quiz without a daily cap. Account entitlement is enforced by the API.

New learners complete `completeOnboarding` with one grade and one or more subjects.
The API then scopes catalogue queries, dashboard recommendations, and direct quiz starts
to that profile; client-provided filters cannot broaden a learner's curriculum access.

## Welcome emails

Configure Ferry on the API to send the `orbit-welcome-email-v1` template after password or first-time
Google registration:

```bash
FERRY_API_BASE_URL=https://ferry-api.avaberg.co.ke
FERRY_API_KEY=your-ferry-api-key
FERRY_FROM_EMAIL=orbit@avaberg.co.ke
```

Both the API base URL and API key must be set together. Leave both blank to disable email
sending locally. Delivery failures are logged and do not roll back a successfully
created account. The stable user-based idempotency key prevents duplicate welcome
messages when a delivery is retried.

## Admin email verification

The admin panel uses `adminLogin` followed by `verifyAdminOtp`; the API does not issue
an admin session until the second step succeeds. Ferry must be configured for admin
login and must contain the `orbit-admin-otp` template. Each six-digit code expires
after 10 minutes, is single-use, permits at most five verification attempts, and
replaces any previous outstanding code. An admin can request at most five codes in a
15-minute window. The template receives `otp_code`, `expiry_minutes`, `request_time`,
`request_ip`, and `request_device`.

Normal learner login remains a single-step flow.

## Google sign-in

Create a Google OAuth client with application type **Web application**, then set the
same client ID in both applications:

```bash
# learnquest-api/.env
GOOGLE_CLIENT_ID=your-client-id.apps.googleusercontent.com

# ui-web/.env.local
NEXT_PUBLIC_GOOGLE_CLIENT_ID=your-client-id.apps.googleusercontent.com
```

The browser receives a Google ID token and sends it to the `googleAuth` GraphQL
mutation. The API verifies Google's signature, audience, issuer and expiry before
issuing normal Orbit access and refresh tokens. New users then choose a username,
grade and subjects during onboarding.

## Paystack test payments

Set a Paystack test secret key on the API (never expose it through `NEXT_PUBLIC_*`):

```bash
PAYSTACK_SECRET_KEY=sk_test_your_key
PAYSTACK_CALLBACK_URL=http://localhost:7777/payments/paystack/callback
WEB_APP_URL=http://localhost:3001
```

The API initializes and verifies all transactions. Orbit Premium currently uses a
KES 199 per month (`19900` in currency subunits). A successful transaction is
checked for the expected reference, amount and currency, then adds one month to the
learner's Premium entitlement. Renewing early extends the existing expiry date.

For production, replace the two localhost values with your public HTTPS domains. Configure
this webhook URL in the Paystack dashboard:

```text
https://avaberg.co.ke/payments/paystack/webhook
```

https:avaberg.co.ke/payments/paystack/webhook

The transaction callback is supplied by the API when checkout is initialized:

```text
https://avaberg.co.ke/payments/paystack/callback
```

Paystack returns the browser to the API callback, the API verifies the transaction directly,
then redirects to `https://your-site.com/payment/callback`. Webhooks are authenticated with
Paystack's `x-paystack-signature` HMAC-SHA512 signature and independently reverified against
Paystack before access is granted. Both routes are idempotent.

## Tests

```bash
make db-check && make test  # integration tests need PostgreSQL with CREATEDB
make lint                   # cargo fmt --check + clippy -D warnings
```

## Documentation

| File | Contents |
|---|---|
| [docs/ref.md](docs/ref.md) | one-page reference: commands, env vars, operations, business rules, source map |
| [docs/system-design.md](docs/system-design.md) | architecture, request lifecycle, quiz flow, concurrency, security, evolution path |
| [docs/graphql-queries.md](docs/graphql-queries.md) | copy-paste queries/mutations for every endpoint (validated against the schema in tests) |
| [docs/database.md](docs/database.md) | ERD, constraints, indexes, migration workflow |
| [docs/curriculum-content-pipeline.md](docs/curriculum-content-pipeline.md) | curriculum hierarchy, question standards, review and deterministic seed pipeline |
| [docs/kicd-curriculum-memory.md](docs/kicd-curriculum-memory.md) | official KICD design catalogue, source context and Grade 1 authoring rules |
| [docs/decisions.md](docs/decisions.md) | ADRs and deviations from the original spec |
| [docs/schema.graphql](docs/schema.graphql) | generated SDL (`make schema`) |

## Before production

Set `ENABLE_PLAYGROUND=false` and `ENABLE_INTROSPECTION=false`, use a strong `JWT_SECRET`, remove
`BOOTSTRAP_ADMIN_PASSWORD` after first boot, put the API behind TLS and a rate-limiting proxy
(no built-in rate limiting yet), and restrict `CORS_ALLOWED_ORIGINS`.
