use crate::files::Repository;
use crate::yaml;

const WORKFLOWS: &str = ".github/workflows/";
const FIELD_OF_AN_ANSWER: &str = ".workflow_run.";

pub fn check(repository: &Repository) -> Result<(), String> {
    let mut problems = Vec::new();
    for file in &repository.files {
        if file.starts_with(WORKFLOWS) {
            let text = repository.read(file)?;
            problems.extend(
                problems_in(&text)
                    .into_iter()
                    .map(|problem| format!("{file}: {problem}")),
            );
        }
    }
    crate::fail_with(&problems)
}

fn problems_in(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for line in text.lines() {
        if let Some((_, action)) = line.split_once("uses:")
            && !is_pinned_github_action(action.trim())
        {
            problems.push(format!(
                "{} must be an actions/ action pinned to a full commit",
                action.trim()
            ));
        }
        if line.contains("pull_request_target")
            || line
                .replace(FIELD_OF_AN_ANSWER, "")
                .contains("workflow_run")
        {
            problems.push(format!(
                "{} gives outside code our permissions",
                line.trim()
            ));
        }
        if line.trim_end().ends_with(": write") || line.contains("write-all") {
            problems.push(format!("{} grants write access", line.trim()));
        }
    }
    if !text.contains("\npermissions:\n  contents: read\n") {
        problems.push("must limit permissions to contents: read".to_owned());
    }
    let checkouts = text.matches("uses: actions/checkout@").count();
    if text.matches("persist-credentials: false").count() < checkouts {
        problems.push("every checkout needs persist-credentials: false".to_owned());
    }
    for script in yaml::scripts(text) {
        if script.text.contains("${{") {
            problems.push(format!(
                "the script at line {} must take values through env, not ${{{{ }}}}",
                script.first_line
            ));
        }
    }
    problems
}

fn is_pinned_github_action(action: &str) -> bool {
    action.split_once('@').is_some_and(|(name, commit)| {
        name.starts_with("actions/")
            && commit.len() == 40
            && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[cfg(test)]
mod tests {
    use super::problems_in;

    const GOOD: &str = "on:\n  pull_request:\n\npermissions:\n  contents: read\n\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1\n        with:\n          persist-credentials: false\n      - run: ./check.sh\n";

    #[test]
    fn accepts_a_locked_down_workflow() {
        assert_eq!(problems_in(GOOD), Vec::<String>::new());
    }

    #[test]
    fn rejects_each_weakness() {
        for (from, to) in [
            ("3d3c42e5aac5ba805825da76410c181273ba90b1", "v7"),
            ("actions/checkout", "someone/checkout"),
            ("pull_request:", "pull_request_target:"),
            ("pull_request:", "workflow_run:"),
            ("contents: read", "contents: write"),
            ("permissions:\n  contents: read\n", ""),
            ("          persist-credentials: false\n", ""),
            ("./check.sh", "echo ${{ github.head_ref }}"),
        ] {
            let weakened = GOOD.replace(from, to);
            assert_ne!(weakened, GOOD);
            assert!(!problems_in(&weakened).is_empty(), "{to}");
        }
    }
}
