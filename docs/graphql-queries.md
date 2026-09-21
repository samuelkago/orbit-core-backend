# GraphQL Queries & Mutations Cookbook

Copy-paste operations for every endpoint, in the order a real client uses them.
**Every `graphql` block in this file is validated against the live schema by `cargo test`**
(`tests/docs.rs`), so if a field is renamed and this file isn't updated, CI fails.

* Endpoint: `POST /graphql` (`GET /graphql` serves GraphiQL when `ENABLE_PLAYGROUND=true`)
* Auth header: `Authorization: Bearer <accessToken>`
* Full SDL: [`schema.graphql`](schema.graphql) (generated: `make schema`)
* IDs are UUID strings typed as GraphQL `ID`.

Each operation below is shown with the variables JSON to send alongside it.

---

## 1. Authentication

### Register

```graphql
mutation Register($input: RegisterInput!) {
  register(input: $input) {
    accessToken
    refreshToken
    expiresIn
    user { id email displayName roles totalXp currentLevel }
  }
}
```

```json
{ "input": { "email": "samuel@example.com", "password": "correct-horse-1", "firstName": "Samuel", "lastName": "Otieno", "username": "sam_o" } }
```

Rules: password 8-128 chars; username (optional) 3-30 chars `[a-z0-9_]`; email is lower-cased.
Duplicate email/username -> error code `CONFLICT`.

### Login

```graphql
mutation Login($input: LoginInput!) {
  login(input: $input) {
    accessToken
    refreshToken
    expiresIn
    user { id displayName roles }
  }
}
```

```json
{ "input": { "email": "samuel@example.com", "password": "correct-horse-1" } }
```

Wrong password and unknown email return the *same* `UNAUTHENTICATED` error on purpose.

### Refresh tokens

Access tokens live 15 minutes. When you get `UNAUTHENTICATED`, exchange the refresh token:

```graphql
mutation Refresh($refreshToken: String!) {
  refreshToken(refreshToken: $refreshToken) {
    accessToken
    refreshToken
    user { id roles }
  }
}
```

### Who am I?

Returns `null` (not an error) when the request is anonymous.

```graphql
query Me {
  me {
    id
    email
    displayName
    roles
    totalXp
    level { level xpIntoLevel xpToNextLevel progressPercent }
  }
}
```

### Monthly subscription status

```graphql
query MySubscription {
  mySubscription {
    accountTier
    active
    expiresAt
  }
}
```

Each successful verified Premium payment extends `expiresAt` by one month. This
is a renewable monthly entitlement; automatic card rebilling is not enabled.

### Public XP leaderboard

No authentication is required. The response deliberately contains only the
learner's username and XP; email, names, grade and account details are never
part of this type. Accounts without a username are omitted.

```graphql
query Leaderboard($period: LeaderboardPeriod, $limit: Int) {
  leaderboard(period: $period, limit: $limit) {
    username
    totalXp
  }
}
```

```json
{ "period": "THIS_WEEK", "limit": 20 }
```

Periods are `TODAY`, `THIS_WEEK` (Monday through the current time), and
`OVERALL` (the default). Day and week boundaries use UTC.

### Logout

Tokens are stateless, so this only confirms the session; the client must delete its stored tokens.

```graphql
mutation Logout {
  logout
}
```

---

## 2. Browsing the curriculum (learner)

### Grades

```graphql
query Grades {
  grades { id name code levelNumber }
}
```

### Subjects offered in a grade

```graphql
query Subjects($gradeId: ID!) {
  subjects(gradeId: $gradeId) { id name code description }
}
```

### Topics for a grade + subject

```graphql
query Topics($gradeId: ID!, $subjectId: ID!) {
  topics(gradeId: $gradeId, subjectId: $subjectId) { id name description }
}
```

### Concepts in a topic

```graphql
query Concepts($topicId: ID!) {
  concepts(topicId: $topicId) { id name description }
}
```

### Quiz list (published only, paginated)

`limit` defaults to 50 (max 100); `offset` defaults to 0. All filters are optional.

```graphql
query Quizzes($gradeId: ID, $subjectId: ID, $topicId: ID, $limit: Int, $offset: Int) {
  quizzes(gradeId: $gradeId, subjectId: $subjectId, topicId: $topicId, limit: $limit, offset: $offset) {
    id
    title
    description
    difficulty
    isFree
    questionCount
    timeLimitSeconds
    passPercentage
  }
}
```

### One quiz (with questions, no answer key)

Returns `null` if the quiz doesn't exist or isn't published.
**There is no `isCorrect` field on learner types** - asking for one is a schema error.

```graphql
query QuizDetail($id: ID!) {
  quiz(id: $id) {
    id
    title
    questionCount
    timeLimitSeconds
    questions {
      id
      order
      questionText
      difficulty
      points
      options { id optionText optionOrder }
    }
  }
}
```

---

## 3. Taking a quiz

```text
startQuiz  ->  answerQuestion (x N)  ->  submitQuiz  ->  quizResult (any time later)
```

### Start (or resume) a quiz

Calling it again while an attempt is in progress returns **the same attempt** and does
not consume a daily free slot. Over the daily limit -> error code `LIMIT_REACHED`.

```graphql
mutation StartQuiz($quizId: ID!) {
  startQuiz(quizId: $quizId) {
    id
    status
    startedAt
    expiresAt
    totalQuestions
    answeredQuestions
    questions {
      id
      order
      questionText
      points
      options { id optionText }
    }
  }
}
```

### Answer one question

Answers are **final**. The response tells you immediately whether it was right and reveals
the correct option plus the explanation. Answering the same question twice -> `CONFLICT`.
`timeSpentSeconds` is optional (0-3600).

```graphql
mutation Answer($attemptId: ID!, $questionId: ID!, $optionId: ID!, $timeSpentSeconds: Int) {
  answerQuestion(attemptId: $attemptId, questionId: $questionId, optionId: $optionId, timeSpentSeconds: $timeSpentSeconds) {
    isCorrect
    correctOptionId
    explanation
    pointsAwarded
    answeredQuestions
    totalQuestions
  }
}
```

### Resume an attempt (e.g. after a page reload)

```graphql
query ResumeAttempt($id: ID!) {
  quizAttempt(id: $id) {
    id
    status
    expiresAt
    answeredQuestions
    totalQuestions
    questions { id order questionText options { id optionText } }
    answers { questionId selectedOptionId isCorrect correctOptionId }
  }
}
```

### Submit - the "results screen" query

Scores the attempt, awards XP, updates mastery and streak, all in one transaction.
Safe to call twice: the second call returns the stored result and awards nothing.

```graphql
mutation SubmitQuiz($attemptId: ID!) {
  submitQuiz(attemptId: $attemptId) {
    passed
    correctAnswers
    totalQuestions
    score
    percentage
    xp { correctAnswersXp completionBonus perfectBonus total }
    level { level totalXp currentLevelXp nextLevelXp xpIntoLevel xpToNextLevel progressPercent }
    previousLevel
    leveledUp
    streak { current longest activeToday }
    masteryChanges { conceptId conceptName before after }
    review {
      questionId
      order
      questionText
      explanation
      isCorrect
      pointsAwarded
      selectedOptionId
      correctOptionId
      options { id optionText isCorrect }
    }
  }
}
```

### Fetch a past result

```graphql
query QuizResult($attemptId: ID!) {
  quizResult(attemptId: $attemptId) {
    quiz { id title }
    attempt { submittedAt timeSpentSeconds }
    passed
    percentage
    xp { total }
    masteryChanges { conceptName before after }
  }
}
```

---

## 4. Progress

### Dashboard (home screen)

```graphql
query Dashboard {
  myDashboard {
    user { displayName }
    level { level totalXp nextLevelXp xpIntoLevel xpToNextLevel progressPercent }
    streak { current longest activeToday lastActivityDate }
    today { questionsAnswered correctAnswers accuracyPercent quizzesStarted quizzesRemaining }
    subjects { subjectId subjectName masteryPercent conceptsPracticed }
    continueLearning {
      attemptId
      answeredQuestions
      quiz { id title questionCount }
    }
  }
}
```

`streak.current` is the *effective* streak: it reads `0` once a full day has been missed,
even before the learner's next activity.

### Mastery per concept

```graphql
query MyMastery {
  myMastery {
    subjectName
    topicName
    conceptId
    conceptName
    masteryScore
    attempts
    correctAttempts
    incorrectAttempts
    lastScore
    bestScore
    lastAttemptedAt
  }
}
```

---

## 5. Admin

All admin operations require the `admin` role (`FORBIDDEN` otherwise). Create the first admin with
`BOOTSTRAP_ADMIN_EMAIL` / `BOOTSTRAP_ADMIN_PASSWORD`.

**Authoring order:** grade -> subject -> (link) -> topic -> concept -> questions -> quiz -> publish.

### Create a grade

```graphql
mutation CreateGrade($input: CreateGradeInput!) {
  createGrade(input: $input) { id name code levelNumber }
}
```

```json
{ "input": { "name": "Grade 7", "code": "G7", "levelNumber": 7 } }
```

### Create a subject (optionally offering it in grades straight away)

```graphql
mutation CreateSubject($input: CreateSubjectInput!) {
  createSubject(input: $input) { id name code }
}
```

```json
{ "input": { "name": "Social Studies", "code": "SST", "description": "People and places", "gradeIds": ["<grade-uuid>"] } }
```

### Offer an existing subject in another grade

```graphql
mutation AssignSubject($gradeId: ID!, $subjectId: ID!) {
  assignSubjectToGrade(gradeId: $gradeId, subjectId: $subjectId) { id name }
}
```

### Create a topic, then a concept

The subject must already be offered in the grade, otherwise `BAD_USER_INPUT`.

```graphql
mutation CreateTopic($input: CreateTopicInput!) {
  createTopic(input: $input) { id name gradeId subjectId }
}
```

```json
{ "input": { "gradeId": "<grade-uuid>", "subjectId": "<subject-uuid>", "name": "Fractions", "description": "Parts of a whole" } }
```

```graphql
mutation CreateConcept($input: CreateConceptInput!) {
  createConcept(input: $input) { id name topicId }
}
```

### Create a question

2-6 options, **exactly one** `isCorrect: true`. Saved as a draft unless `publish: true`.
`points` defaults to 10; `difficulty` defaults to `MEDIUM`.

```graphql
mutation CreateQuestion($input: CreateQuestionInput!) {
  createQuestion(input: $input) {
    id
    isPublished
    difficulty
    options { id optionText optionOrder isCorrect }
  }
}
```

```json
{
  "input": {
    "conceptId": "<concept-uuid>",
    "questionText": "What is 1/2 + 1/4?",
    "difficulty": "MEDIUM",
    "explanation": "1/2 is equivalent to 2/4, and 2/4 + 1/4 = 3/4.",
    "estimatedTimeSeconds": 30,
    "publish": false,
    "options": [
      { "optionText": "1/4", "isCorrect": false },
      { "optionText": "2/4", "isCorrect": false },
      { "optionText": "3/4", "isCorrect": true },
      { "optionText": "4/6", "isCorrect": false }
    ]
  }
}
```

### Publish a question

```graphql
mutation PublishQuestion($id: ID!) {
  publishQuestion(id: $id) { id isPublished }
}
```

### Create a quiz

Question order = order of `questionIds`. Each question's own `points` is used in the quiz.
Saved as a draft unless `publish: true` (which requires every question to be published).
`timeLimitSeconds` is optional (10-86400); `passPercentage` defaults to 50.

```graphql
mutation CreateQuiz($input: CreateQuizInput!) {
  createQuiz(input: $input) {
    id
    title
    isPublished
    questionCount
  }
}
```

```json
{
  "input": {
    "title": "Fractions Practice 01",
    "gradeId": "<grade-uuid>",
    "subjectId": "<subject-uuid>",
    "topicId": "<topic-uuid>",
    "difficulty": "EASY",
    "isFree": true,
    "timeLimitSeconds": 600,
    "passPercentage": 60,
    "questionIds": ["<q1-uuid>", "<q2-uuid>", "<q3-uuid>"],
    "publish": false
  }
}
```

### Publish a quiz

Fails with `BAD_USER_INPUT` if the quiz is empty or contains unpublished questions.

```graphql
mutation PublishQuiz($id: ID!) {
  publishQuiz(id: $id) { id title isPublished questionCount }
}
```

### Review content (includes the answer key)

```graphql
query AdminQuestions($conceptId: ID, $isPublished: Boolean, $limit: Int, $offset: Int) {
  adminQuestions(conceptId: $conceptId, isPublished: $isPublished, limit: $limit, offset: $offset) {
    id
    questionText
    difficulty
    isPublished
    options { id optionText isCorrect }
  }
}
```

```graphql
query AdminQuizzes($isPublished: Boolean) {
  adminQuizzes(isPublished: $isPublished) {
    id
    title
    isPublished
    questionCount
  }
}
```

---

## 6. Errors

Every failure has a stable machine-readable code in `errors[0].extensions.code`. Branch on the code, never the message.

| `extensions.code` | Meaning | Typical client reaction |
|---|---|---|
| `UNAUTHENTICATED` | Missing/expired token or bad credentials | Refresh the token, else send to login |
| `FORBIDDEN` | Signed in but lacking the role / inactive account | Show "not allowed" |
| `BAD_USER_INPUT` | Validation failed (message is safe to display) | Show inline form error |
| `NOT_FOUND` | Entity doesn't exist **or isn't yours** (attempts) | Show 404 state |
| `CONFLICT` | Duplicate, already answered, already submitted | Refetch state |
| `LIMIT_REACHED` | Daily free-quiz limit hit | Show upgrade / come-back-tomorrow |
| `INTERNAL` | Server bug (details are logged, never returned) | Generic retry message |

Schema-level problems (unknown field, query too deep/complex) come back **without** a code.

```json
{
  "data": null,
  "errors": [{
    "message": "daily free quiz limit (5) reached; come back tomorrow",
    "path": ["startQuiz"],
    "extensions": { "code": "LIMIT_REACHED" }
  }]
}
```

---

## 7. curl examples

```bash
API=http://localhost:7777/graphql

# login and capture the access token
TOKEN=$(curl -s $API -H 'Content-Type: application/json' -d '{
  "query": "mutation($i: LoginInput!){ login(input:$i){ accessToken } }",
  "variables": { "i": { "email": "samuel@example.com", "password": "correct-horse-1" } }
}' | jq -r .data.login.accessToken)

# call an authenticated operation
curl -s $API -H 'Content-Type: application/json' -H "Authorization: Bearer $TOKEN" \
  -d '{"query":"{ myDashboard { level { level totalXp } streak { current } } }"}' | jq
```

## 8. Next.js client snippet

```ts
// lib/graphql.ts - minimal fetch client with one automatic token refresh
export async function gql<T>(query: string, variables?: Record<string, unknown>): Promise<T> {
  const call = () =>
    fetch(process.env.NEXT_PUBLIC_API_URL + "/graphql", {
      method: "POST",
      headers: { "Content-Type": "application/json", ...authHeader() },
      body: JSON.stringify({ query, variables }),
    }).then((r) => r.json());

  let res = await call();
  if (res.errors?.[0]?.extensions?.code === "UNAUTHENTICATED" && (await refreshTokens())) res = await call();
  if (res.errors?.length) throw Object.assign(new Error(res.errors[0].message), { code: res.errors[0].extensions?.code });
  return res.data as T;
}
```
