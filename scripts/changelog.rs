//! Changelog generator for Quanteon
//! Generates CHANGELOG.md from conventional commits

use std::collections::{BTreeMap, HashMap};
use std::process::Command;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    Added,
    Changed,
    Deprecated,
    Removed,
    Fixed,
    Security,
    Other(String),
}

impl Section {
    fn from_type(commit_type: &str) -> Self {
        match commit_type {
            "feat" => Section::Added,
            "fix" => Section::Fixed,
            "perf" => Section::Changed,
            "refactor" => Section::Changed,
            "style" => Section::Changed,
            "docs" => Section::Changed,
            "chore" => Section::Other("Internal".to_string()),
            "build" => Section::Other("Build".to_string()),
            "ci" => Section::Other("CI".to_string()),
            "test" => Section::Other("Tests".to_string()),
            "revert" => Section::Removed,
            "deprecate" => Section::Deprecated,
            "remove" => Section::Removed,
            "security" => Section::Security,
            _ => Section::Other(commit_type.to_string()),
        }
    }

    fn title(&self) -> &str {
        match self {
            Section::Added => "Added",
            Section::Changed => "Changed",
            Section::Deprecated => "Deprecated",
            Section::Removed => "Removed",
            Section::Fixed => "Fixed",
            Section::Security => "Security",
            Section::Other(s) => s,
        }
    }
}

// Defined scopes for Quanteon project
const QUANTEON_SCOPES: &[&str] = &[
    "distributions",
    "rng",
    "stats",
    "compute",
    "data",
    "portfolio",
    "calibration",
    "api",
    "cli",
    "viz",
    "backtest",
];

fn normalize_scope(scope: &str) -> String {
    let lower = scope.to_lowercase();
    // Map common variations to standard scopes
    match lower.as_str() {
        "distribution" | "dist" => "distributions".to_string(),
        "random" | "random-number-generator" => "rng".to_string(),
        "statistics" | "stat" => "stats".to_string(),
        "computation" | "kernel" => "compute".to_string(),
        "market-data" | "providers" | "ingestion" => "data".to_string(),
        "optimization" | "opt" => "portfolio".to_string(),
        "estimation" | "mle" | "bayesian" | "mcmc" => "calibration".to_string(),
        "rest" | "graphql" | "websocket" | "auth" => "api".to_string(),
        "command-line" | "command" => "cli".to_string(),
        "visualization" | "charts" | "plotting" => "viz".to_string(),
        "backtesting" | "backtest-engine" => "backtest".to_string(),
        _ => {
            // Check if it's a known scope
            if QUANTEON_SCOPES.contains(&lower.as_str()) {
                lower
            } else {
                // Default to core for unknown scopes
                "core".to_string()
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Commit {
    hash: String,
    short_hash: String,
    type_: String,
    scope: Option<String>,
    breaking: bool,
    description: String,
    body: Option<String>,
    footer: Option<String>,
    author: String,
    date: String,
}

#[derive(Debug, Clone)]
struct VersionEntry {
    version: String,
    date: String,
    commits: Vec<Commit>,
}

fn parse_conventional_commit(message: &str) -> Option<Commit> {
    // Conventional commit format: <type>(<scope>): <description>
    // Optional: ! for breaking change
    // Optional body and footer

    let lines: Vec<&str> = message.lines().collect();
    if lines.is_empty() {
        return None;
    }

    let header = lines[0];

    // Parse header: type(scope)!: description
    let re = regex::Regex::new(r"^(\w+)(?:\(([^)]+)\))?(!)?: (.+)$").ok()?;
    let caps = re.captures(header)?;

    let type_ = caps.get(1)?.as_str().to_string();
    let scope = caps.get(2).map(|m| normalize_scope(m.as_str()));
    let breaking = caps.get(3).is_some();
    let description = caps.get(4)?.as_str().to_string();

    // Parse body and footer
    let mut body = None;
    let mut footer = None;
    let mut in_body = false;
    let mut body_lines = Vec::new();
    let mut footer_lines = Vec::new();

    for line in &lines[1..] {
        if line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:") {
            in_body = false;
            footer_lines.push(line.to_string());
        } else if line.trim().is_empty() && !in_body {
            in_body = true;
        } else if in_body {
            body_lines.push(line.to_string());
        } else {
            footer_lines.push(line.to_string());
        }
    }

    if !body_lines.is_empty() {
        body = Some(body_lines.join("\n").trim().to_string());
    }
    if !footer_lines.is_empty() {
        footer = Some(footer_lines.join("\n").trim().to_string());
    }

    Some(Commit {
        hash: String::new(), // Will be filled later
        short_hash: String::new(),
        type_,
        scope,
        breaking,
        description,
        body,
        footer,
        author: String::new(),
        date: String::new(),
    })
}

fn get_git_log(since_tag: Option<&str>, until_tag: Option<&str>) -> Result<Vec<Commit>, Box<dyn std::error::Error>> {
    let mut cmd = Command::new("git");
    cmd.args(["log", "--pretty=format:%H|%h|%an|%ad|%s|%b", "--date=short"]);

    let range = match (since_tag, until_tag) {
        (Some(since), Some(until)) => format!("{}..{}", since, until),
        (Some(since), None) => format!("{}..HEAD", since),
        (None, Some(until)) => until.to_string(),
        (None, None) => "HEAD".to_string(),
    };
    cmd.args([&range]);

    let output = cmd.output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut commits = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.splitn(6, '|').collect();
        if parts.len() < 6 {
            continue;
        }

        let hash = parts[0].to_string();
        let short_hash = parts[1].to_string();
        let author = parts[2].to_string();
        let date = parts[3].to_string();
        let subject = parts[4];
        let body = parts[5];

        let full_message = if body.trim().is_empty() {
            subject.to_string()
        } else {
            format!("{}\n\n{}", subject, body)
        };

        if let Some(mut commit) = parse_conventional_commit(&full_message) {
            commit.hash = hash;
            commit.short_hash = short_hash;
            commit.author = author;
            commit.date = date;
            commits.push(commit);
        }
    }

    Ok(commits)
}

fn get_latest_tag() -> Option<String> {
    let output = Command::new("git")
        .args(["describe", "--tags", "--abbrev=0"])
        .output()
        .ok()?;

    let tag = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if tag.is_empty() {
        None
    } else {
        Some(tag)
    }
}

fn get_tag_date(tag: &str) -> Option<String> {
    let output = Command::new("git")
        .args(["log", "-1", "--format=%ad", "--date=short", tag])
        .output()
        .ok()?;

    let date = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if date.is_empty() {
        None
    } else {
        Some(date)
    }
}

fn group_commits_by_scope(commits: &[Commit]) -> BTreeMap<String, BTreeMap<Section, Vec<Commit>>> {
    let mut grouped: BTreeMap<String, BTreeMap<Section, Vec<Commit>>> = BTreeMap::new();

    for commit in commits {
        let scope = commit.scope.clone().unwrap_or_else(|| "core".to_string());
        let section = Section::from_type(&commit.type_);

        grouped
            .entry(scope)
            .or_default()
            .entry(section)
            .or_default()
            .push(commit.clone());
    }

    grouped
}

fn format_commit(commit: &Commit, repo_url: &str) -> String {
    let mut result = format!(
        "- {} ([{}]",
        commit.description,
        commit.short_hash
    );

    if let Some(ref scope) = commit.scope {
        result.push_str(&format!(" ({})", scope));
    }

    if commit.breaking {
        result.push_str(" **BREAKING**");
    }

    result.push_str(")");

    // Add PR/Issue links from footer and body
    let mut seen_refs = std::collections::HashSet::new();
    for source in [commit.footer.as_deref(), commit.body.as_deref()].into_iter().flatten() {
        for line in source.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("Closes ")
                || trimmed.starts_with("Fixes ")
                || trimmed.starts_with("Refs ")
                || trimmed.starts_with("Related to ")
            {
                // Convert issue/PR references to links
                let linked = linkify_references(trimmed, repo_url);
                // Avoid duplicates
                if seen_refs.insert(linked.clone()) {
                    result.push_str(&format!(" {}", linked));
                }
            }
        }
    }

    result
}

fn linkify_references(text: &str, repo_url: &str) -> String {
    let mut result = text.to_string();

    // Replace #123 with [#123](repo_url/issues/123)
    let issue_re = regex::Regex::new(r"#(\d+)").unwrap();
    result = issue_re
        .replace_all(&result, |caps: &regex::Captures| {
            let num = &caps[1];
            format!("[#{num}]({repo_url}/issues/{num})")
        })
        .to_string();

    // Replace PR #123 or pull/123 with [PR #123](repo_url/pull/123)
    let pr_re = regex::Regex::new(r"(?i)(?:PR|pull)[\s#/]+(\d+)").unwrap();
    result = pr_re
        .replace_all(&result, |caps: &regex::Captures| {
            let num = &caps[1];
            format!("[PR #{num}]({repo_url}/pull/{num})")
        })
        .to_string();

    result
}

fn generate_changelog_entry(version: &str, date: &str, commits: &[Commit], repo_url: &str, is_unreleased: bool) -> String {
    let mut output = String::new();

    let version_header = if is_unreleased {
        format!("## [Unreleased]")
    } else {
        format!("## [{}] - {}", version, date)
    };

    output.push_str(&version_header);
    output.push_str("\n\n");

    let grouped = group_commits_by_scope(commits);

    // Define section order per Keep a Changelog
    let section_order = [
        Section::Added,
        Section::Changed,
        Section::Deprecated,
        Section::Removed,
        Section::Fixed,
        Section::Security,
    ];

    for (scope, sections) in grouped {
        output.push_str(&format!("### {}\n\n", scope));

        for section in &section_order {
            if let Some(commits) = sections.get(section) {
                if !commits.is_empty() {
                    output.push_str(&format!("#### {}\n\n", section.title()));
                    for commit in commits {
                        output.push_str(&format_commit(commit, repo_url));
                        output.push_str("\n");
                    }
                    output.push_str("\n");
                }
            }
        }

        // Handle Other sections
        for (section, commits) in &sections {
            if !section_order.contains(section) && !commits.is_empty() {
                output.push_str(&format!("#### {}\n\n", section.title()));
                for commit in commits {
                    output.push_str(&format_commit(commit, repo_url));
                    output.push_str("\n");
                }
                output.push_str("\n");
            }
        }
    }

    output
}

fn generate_full_changelog(unreleased_commits: &[Commit], released_versions: &[VersionEntry], repo_url: &str) -> String {
    let mut output = String::new();

    output.push_str("# Changelog\n\n");
    output.push_str("All notable changes to this project will be documented in this file.\n\n");
    output.push_str("The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),\n");
    output.push_str("and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).\n\n");

    // Unreleased section
    if !unreleased_commits.is_empty() {
        output.push_str(&generate_changelog_entry("Unreleased", "", unreleased_commits, repo_url, true));
    } else {
        output.push_str("## [Unreleased]\n\n");
        output.push_str("No changes yet.\n\n");
    }

    // Released versions
    for version_entry in released_versions {
        output.push_str(&generate_changelog_entry(
            &version_entry.version,
            &version_entry.date,
            &version_entry.commits,
            repo_url,
            false,
        ));
    }

    output
}

fn get_released_versions(limit: usize) -> Result<Vec<VersionEntry>, Box<dyn std::error::Error>> {
    let output = Command::new("git")
        .args(["tag", "-l", "v*", "--sort=-v:refname"])
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let tags: Vec<&str> = stdout.lines().take(limit).collect();

    let mut versions = Vec::new();

    for (i, tag) in tags.iter().enumerate() {
        let since_tag = if i + 1 < tags.len() {
            Some(tags[i + 1].to_string())
        } else {
            None
        };

        // Get commits between since_tag and this tag (not HEAD)
        let commits = get_git_log(since_tag.as_deref(), Some(tag))?;
        let date = get_tag_date(tag).unwrap_or_else(|| "Unknown".to_string());

        versions.push(VersionEntry {
            version: tag.trim_start_matches('v').to_string(),
            date,
            commits,
        });
    }

    Ok(versions)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    let output_file = args.get(1).map(|s| s.as_str()).unwrap_or("CHANGELOG.md");
    let repo_url = args.get(2).map(|s| s.as_str()).unwrap_or("https://github.com/quanteon/quanteon");
    let limit: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(20);

    println!("Generating changelog...");
    println!("Output: {}", output_file);
    println!("Repo URL: {}", repo_url);
    println!("Version limit: {}", limit);

    // Get latest tag for unreleased commits
    let latest_tag = get_latest_tag();
    let unreleased_commits = get_git_log(latest_tag.as_deref(), None)?;
    println!("Found {} unreleased commits", unreleased_commits.len());

    // Get released versions
    let released_versions = get_released_versions(limit)?;
    println!("Found {} released versions", released_versions.len());

    // Generate changelog
    let changelog = generate_full_changelog(&unreleased_commits, &released_versions, repo_url);

    // Write to file
    fs::write(output_file, changelog)?;
    println!("Changelog written to {}", output_file);

    Ok(())
}