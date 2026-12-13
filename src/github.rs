// GitHub is queried only for a checkout the user explicitly requests.
use crate::storage::Disk;
use serde_json::Value;
use std::process::Command;

fn api(path: &str) -> Option<Value> {
    let output = Command::new("gh")
        .env("GH_PROMPT_DISABLED", "1")
        .args(["api", "--hostname", "github.com", path])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

#[derive(Default)]
pub struct History {
    pub summary: String,
    pub links: Vec<(String, String)>,
}
impl History {
    pub fn message(text: &str) -> Self {
        Self {
            summary: text.into(),
            ..Self::default()
        }
    }
    fn link(&mut self, slug: &str, p: &Value, description: &str) -> Option<()> {
        let number = p["number"].as_u64()?;
        self.links.push((
            format!("{description} · #{number} {}", p["title"].as_str()?),
            format!("https://github.com/{slug}/pull/{number}"),
        ));
        Some(())
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

pub fn history(d: &Disk) -> Option<History> {
    let repo = d.repo.as_ref()?;
    let url = crate::storage::git(repo, &["remote", "get-url", "origin"])?;
    let slug = [
        "https://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|p| url.trim().strip_prefix(p))?
    .trim_end_matches('/')
    .trim_end_matches(".git");
    if slug.split('/').count() != 2
        || slug.split('/').any(|s| {
            s.is_empty()
                || s == "."
                || s == ".."
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        })
    {
        return None;
    }
    let sha = d.head.as_deref()?;
    if !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let branch = d.upstream.as_deref().unwrap_or(&d.kind);
    let owner = slug.split_once('/')?.0;
    let by_branch = api(&format!(
        "repos/{slug}/pulls?state=all&head={owner}:{}&per_page=50",
        encode(branch)
    ));
    let by_commit = api(&format!("repos/{slug}/commits/{sha}/pulls"));
    if by_branch.is_none() && by_commit.is_none() {
        return None;
    }
    let matches = |p: &&Value| p["head"]["ref"] == branch || p["head"]["ref"] == d.kind;
    let candidates = by_branch
        .iter()
        .chain(by_commit.iter())
        .filter_map(Value::as_array)
        .flatten();
    let exact = candidates
        .clone()
        .filter(|p| p["head"]["sha"] == sha)
        .max_by_key(|p| (matches(p), p["number"].as_u64()));
    let related = candidates
        .filter(matches)
        .filter(|p| {
            p["head"]["repo"]["full_name"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case(slug))
        })
        .max_by_key(|p| (p["state"] == "open", p["number"].as_u64()));
    let mut result = History::default();
    let mut included_merge = false;
    let (since, basis) = if let Some(p) = exact.or(related) {
        let state = if p["merged_at"].is_string() {
            "Merged"
        } else if p["state"] == "open" {
            "Open"
        } else {
            "Closed"
        };
        let detail = if exact.is_none() {
            format!("{state} · same branch, different version")
        } else {
            state.to_owned()
        };
        result.link(slug, p, &detail)?;
        if let Some(merged) = p["merged_at"].as_str() {
            included_merge = true;
            result.summary = format!("Merged {}. ", merged.get(..10)?);
            if let Some(open) = api(&format!(
                "repos/{slug}/pulls?state=open&sort=updated&per_page=30"
            )) {
                for other in open
                    .as_array()?
                    .iter()
                    .filter(|v| v["created_at"].as_str().is_some_and(|date| date > merged))
                    .take(2)
                {
                    result.link(slug, other, "Newer open PR in this project");
                }
            }
        }
        (p["created_at"].as_str()?, "PR opened")
    } else {
        result.summary = "No matching pull request found. ".into();
        (d.commit_date.as_deref()?, "Last commit")
    };
    let date = since.get(..10)?;
    if !date.bytes().all(|c| c.is_ascii_digit() || c == b'-') {
        return None;
    }
    result.summary.push_str(&format!("{basis} {date}"));
    let count = api(&format!(
        "search/issues?q=repo:{slug}+is:pr+is:merged+merged:%3E{}&per_page=1",
        encode(since)
    ))
    .filter(|v| v["incomplete_results"] == false)
    .and_then(|v| v["total_count"].as_u64());
    if let Some(n) = count {
        let n = n.saturating_sub(u64::from(included_merge));
        result.summary.push_str(&format!(
            " · {n} {} merged since then",
            match (included_merge, n) {
                (true, 1) => "other PR",
                (true, _) => "other PRs",
                (false, 1) => "PR",
                _ => "PRs",
            }
        ));
    }
    Some(result)
}
