// What a project needs on GitHub so that tests report to the app and Claude Code can work there.

/** The server starts it, see server/src/actions.rs. */
export const BUILD_WORKFLOW = 'claude-umsetzung.yml';
export const BUILD_SECRET = 'SYSTEM_DESIGNER_BUILD_KEY';
export const TEST_SECRET = 'SYSTEM_DESIGNER_KEY';

/** `https://github.com/besitzer/name`, whatever page of the repository the address leads to. */
export const repositoryOf = (url = '') => /^https:\/\/github\.com\/[\w.-]+\/[\w.-]+?(?=\.git$|\/|$)/.exec(url)?.[0];

/** Asks Claude Code to send the results of the tests. */
export const testOrder = (app: string) => `Richte GitHub Actions so ein, dass bei jedem Push alle Tests laufen, und melde die Ergebnisse an den System Designer.

1. Lass die Tests einen Bericht im Format JUnit-XML schreiben. Bei mehreren Testläufen entsteht für jeden eine Datei.
2. Füge im selben Job nach den Tests diesen Schritt ein. Passe nur die Pfade der Berichte an und wiederhole die Zeile mit \`--form\` für jede Datei.
3. Der Name jedes Tests muss die ID des Kriteriums enthalten, das er prüft, zum Beispiel \`AC-1.1\` oder \`ac_1_1\`. Ergänze sie, wo sie fehlt.

Überspringe oder lösche dafür keinen Test. Das Secret ${TEST_SECRET} lege ich selbst an.

\`\`\`yaml
- name: Ergebnisse an den System Designer melden
  if: \${{ !cancelled() && github.event_name == 'push' }}
  env:
    KEY: \${{ secrets.${TEST_SECRET} }}
  run: |
    curl --fail-with-body --retry 3 "${app}/api/test-report" \\
      --header "Authorization: Bearer $KEY" \\
      --form "report=@junit.xml" \\
      --form-string "commit=$GITHUB_SHA" \\
      --form-string "branch=$GITHUB_REF_NAME" \\
      --form-string "repository=$GITHUB_REPOSITORY" \\
      --form-string "run=$GITHUB_RUN_ID"
\`\`\``;

/**
 * Builds one task and opens a pull request. The next task needs the code of the one before,
 * so nothing starts while its pull request is open.
 */
export const buildWorkflow = (app: string) => `name: Nächste Aufgabe umsetzen

on:
  workflow_dispatch:

concurrency: claude-umsetzung

permissions:
  contents: write
  pull-requests: write
  id-token: write

jobs:
  umsetzen:
    runs-on: ubuntu-latest
    timeout-minutes: 90
    steps:
      - name: Prüfen, ob noch ein Pull Request offen ist
        env:
          GH_TOKEN: \${{ github.token }}
        run: |
          open=$(gh pr list --repo "$GITHUB_REPOSITORY" --state open --json url,headRefName \\
            --jq '.[] | select(.headRefName | startswith("aufgabe/")) | .url')
          if [ -n "$open" ]; then
            echo "::error::Merge oder schließe zuerst: $open"
            exit 1
          fi

      - uses: actions/checkout@v6
        with:
          fetch-depth: 0

      - name: Verbindung zum System Designer einrichten
        env:
          KEY: \${{ secrets.${BUILD_SECRET} }}
        run: |
          jq --null-input '{mcpServers: {aufgaben: {type: "http", url: "${app}/mcp/build", headers: {Authorization: ("Bearer " + env.KEY)}}}}' \\
            > "$RUNNER_TEMP/aufgaben.json"

      - uses: anthropics/claude-code-action@v1
        with:
          anthropic_api_key: \${{ secrets.ANTHROPIC_API_KEY }}
          claude_code_oauth_token: \${{ secrets.CLAUDE_CODE_OAUTH_TOKEN }}
          claude_args: |
            --mcp-config \${{ runner.temp }}/aufgaben.json
            --allowedTools "mcp__aufgaben,Bash,Edit,Write,Read,Glob,Grep"
          prompt: |
            Setze die nächste Aufgabe um. Hole sie mit next_task vom MCP-Server „aufgaben“ und folge dessen Anleitung.

            Hier kann niemand antworten. Stelle Rückfragen nur mit ask_question und beende dann deine Arbeit ohne Pull Request.

            1. Arbeite auf einem neuen Branch, der mit „aufgabe/“ beginnt, zum Beispiel aufgabe/task-1-\${{ github.run_id }}.
            2. Wenn alle Kriterien nachgewiesen sind, committe, pushe den Branch und öffne mit gh einen Pull Request. Merge ihn nicht.
            3. Melde die Aufgabe danach mit report_task und nenne den Pull Request in der Zusammenfassung.

            Gibt es keine Aufgabe, beende deine Arbeit, ohne etwas zu ändern.
`;

/** Asks Claude Code to set up the workflow. */
export const buildOrder = (app: string) => `Lege die Datei \`.github/workflows/${BUILD_WORKFLOW}\` mit diesem Inhalt an. Damit setzt Claude Code Aufgaben auf GitHub um.

Ergänze vor dem Schritt mit \`claude-code-action\` nur, was zum Bauen und Testen dieses Projekts installiert sein muss, zum Beispiel \`actions/setup-node\`. Ändere sonst nichts. Die Datei muss auf dem Standard-Branch liegen, sonst lässt sie sich nicht starten. Die Secrets lege ich selbst an.

\`\`\`yaml
${buildWorkflow(app)}\`\`\``;
