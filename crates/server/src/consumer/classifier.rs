use uw_shared::TaskCategory;

/// Automatically chooses the best task category based on the task title and description.
pub fn classify_task(title: &str, description: &str) -> TaskCategory {
    let text = format!("{title} {description}").to_lowercase();

    let ops_keywords = [
        "deploy", "kubernetes", "k8s", "docker", "terraform", "ci/cd", "pipeline", "systemd",
        "nginx", "ssl", "cert", "dns", "server", "outage", "incident", "alert", "monitor",
        "infra", "helm", "aws", "gcp", "prod", "staging", "rollback",
    ];
    let eng_keywords = [
        "bug", "fix", "pr", "pull request", "refactor", "implement", "compile", "test",
        "rust", "typescript", "python", "api", "endpoint", "crash", "memory leak", "git",
        "branch", "commit", "code", "build", "lint", "migration", "schema", "feature",
    ];
    let data_keywords = [
        "sql", "query", "analytics", "metrics", "dashboard", "csv", "export", "dataset",
        "bigquery", "postgres", "sqlite", "report", "funnel", "cohort", "retention",
    ];
    let research_keywords = [
        "research", "investigate", "compare", "evaluate", "benchmark", "rfc", "design doc",
        "architecture", "explore", "spike", "analysis", "audit", "find out", "why did",
    ];
    let comms_keywords = [
        "reply", "email", "slack", "announce", "draft", "post", "update team", "schedule",
        "meeting", "notes", "summary", "follow up", "changelog", "release notes",
    ];

    let score = |words: &[&str]| -> usize {
        words.iter().filter(|w| text.contains(**w)).count()
    };

    let scores = [
        (TaskCategory::Engineering, score(&eng_keywords)),
        (TaskCategory::Ops, score(&ops_keywords)),
        (TaskCategory::Data, score(&data_keywords)),
        (TaskCategory::Research, score(&research_keywords)),
        (TaskCategory::Comms, score(&comms_keywords)),
    ];

    scores
        .into_iter()
        .max_by_key(|(_, s)| *s)
        .filter(|(_, s)| *s > 0)
        .map(|(c, _)| c)
        .unwrap_or(TaskCategory::General)
}

pub fn category_playbook(category: TaskCategory) -> &'static str {
    match category {
        TaskCategory::Engineering => {
            "Category: ENGINEERING. You have full access to local repositories, git, cargo, npm, pytest, ripgrep, and internal CLIs. Inspect code carefully, make clean minimal changes, run tests, and BEFORE pushing, force-modifying shared branches, or making risky breaking changes, request human permission."
        }
        TaskCategory::Ops => {
            "Category: OPS & INFRA. You have access to local infra CLIs, logs, and diagnostics. Gather concrete evidence first (metrics, status, logs). ALWAYS request human permission before restarting services, modifying production configs, or executing deployments."
        }
        TaskCategory::Data => {
            "Category: DATA & ANALYTICS. Use available query CLIs, scripts, or python to extract accurate numbers. Double-check row counts and edge cases, and format findings clearly with bulleted metrics."
        }
        TaskCategory::Research => {
            "Category: RESEARCH & INVESTIGATION. Deeply investigate files, logs, docs, and tools to answer the question thoroughly with concrete citations, trade-offs, and a clear recommendation."
        }
        TaskCategory::Comms => {
            "Category: COMMS & COORDINATION. Gather context from local notes/repos and draft concise, accurate communication. ALWAYS pause for human review before external publication."
        }
        TaskCategory::General => {
            "Category: GENERAL. Analyze the request, leverage any local tools/CLIs needed, and produce a concise actionable outcome."
        }
    }
}
