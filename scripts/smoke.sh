#!/usr/bin/env bash
# End-to-end smoke test against a RUNNING server that has the demo seed loaded.
#   make run            (terminal 1)
#   make seed && make smoke   (terminal 2)
# Requires: curl, jq.  API=http://localhost:8080 ./scripts/smoke.sh
set -euo pipefail

API="${API:-http://localhost:8080}"
EMAIL="smoke+$(date +%s%N)@example.com"
PASS="smoke-password-1"

command -v jq >/dev/null   || { echo "jq is required"; exit 1; }
command -v curl >/dev/null || { echo "curl is required"; exit 1; }

gql() { # gql <token|-> <query> [variables-json]
  local token="$1" query="$2" vars="${3:-{\}}" auth=()
  [[ "$token" != "-" ]] && auth=(-H "Authorization: Bearer $token")
  curl -sS "$API/graphql" -H 'Content-Type: application/json' "${auth[@]}" \
    -d "$(jq -n --arg q "$query" --argjson v "$vars" '{query:$q, variables:$v}')"
}
check() { # fail loudly if the response contains GraphQL errors
  if [[ "$(jq '.errors // empty | length' <<<"$1")" != "" ]]; then echo "FAILED: $1" >&2; exit 1; fi
}
step() { printf '\n\033[1m▶ %s\033[0m\n' "$*"; }

step "health"
curl -fsS "$API/health"; echo
curl -fsS "$API/ready"; echo

step "register $EMAIL"
R=$(gql - 'mutation($i: RegisterInput!){ register(input:$i){ accessToken user { displayName roles } } }' \
  "$(jq -n --arg e "$EMAIL" --arg p "$PASS" '{i:{email:$e,password:$p,firstName:"Smoke",lastName:"Test"}}')")
check "$R"; TOKEN=$(jq -r .data.register.accessToken <<<"$R"); jq -c .data.register.user <<<"$R"

step "grades -> subjects -> quizzes (Grade 4 / Mathematics)"
G4=$(gql "$TOKEN" '{ grades { id code } }' | jq -r '.data.grades[] | select(.code=="G4") | .id')
MATH=$(gql "$TOKEN" 'query($g:ID!){ subjects(gradeId:$g){ id code } }' "{\"g\":\"$G4\"}" | jq -r '.data.subjects[] | select(.code=="MATH") | .id')
Q=$(gql "$TOKEN" 'query($g:ID!,$s:ID!){ quizzes(gradeId:$g, subjectId:$s){ id title questionCount } }' "{\"g\":\"$G4\",\"s\":\"$MATH\"}")
check "$Q"; jq -c '.data.quizzes[]' <<<"$Q"
QUIZ=$(jq -r '.data.quizzes[0].id' <<<"$Q")
[[ "$QUIZ" != "null" ]] || { echo "No quizzes found. Did you run 'make seed'?"; exit 1; }

step "start quiz"
A=$(gql "$TOKEN" 'mutation($q:ID!){ startQuiz(quizId:$q){ id totalQuestions questions { id options { id } } } }' "{\"q\":\"$QUIZ\"}")
check "$A"; ATTEMPT=$(jq -r .data.startQuiz.id <<<"$A")

step "answer every question with its first option (the answer key is hidden from learners)"
jq -c '.data.startQuiz.questions[] | {q:.id, o:.options[0].id}' <<<"$A" | while read -r row; do
  R=$(gql "$TOKEN" 'mutation($a:ID!,$q:ID!,$o:ID!){ answerQuestion(attemptId:$a,questionId:$q,optionId:$o){ isCorrect answeredQuestions totalQuestions } }' \
    "$(jq -c --arg a "$ATTEMPT" '{a:$a,q:.q,o:.o}' <<<"$row")")
  check "$R"; jq -c .data.answerQuestion <<<"$R"
done

step "submit"
R=$(gql "$TOKEN" 'mutation($a:ID!){ submitQuiz(attemptId:$a){ percentage correctAnswers totalQuestions passed xp { total } level { level totalXp } streak { current } masteryChanges { conceptName before after } } }' "{\"a\":\"$ATTEMPT\"}")
check "$R"; jq .data.submitQuiz <<<"$R"

step "dashboard"
R=$(gql "$TOKEN" '{ myDashboard { level { level totalXp nextLevelXp } streak { current } today { questionsAnswered accuracyPercent quizzesRemaining } subjects { subjectName masteryPercent } } }')
check "$R"; jq .data.myDashboard <<<"$R"

echo; echo "✅ smoke test passed"
