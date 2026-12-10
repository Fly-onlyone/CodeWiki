//! The tools about the quality of the code: hotspots, health, decisions, tests, coverage, security and refactoring.

use cw_client::encode;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, tool, tool_router};
use serde_json::{Value, json};

use crate::bridge::{Bridge, text};
use crate::format::impacted_file_text;
use crate::params::{
    ChangeParams, ContextParams, CoverageParams, PlanParams, RepoParam, SecurityParams,
};

#[tool_router(router = quality_tools, vis = "pub(crate)")]
impl Bridge {
    #[tool(
        description = "Hotspots: files that are both large and frequently changed, highest first, with main author and bus factor. Defects concentrate here."
    )]
    pub(crate) async fn get_hotspots(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let rows = self
            .call(p.repo, |b, id| {
                b.get(&format!("/v1/repos/{id}/hotspots?limit=20"))
            })
            .await?;
        let mut body = String::from("score  commits  lines  bus  owner  path\n");
        for row in rows.as_array().into_iter().flatten() {
            body.push_str(&format!(
                "{:>5}  {:>7}  {:>5}  {:>3}  {}  {}\n",
                row["score"],
                row["commits"],
                row["lines"],
                row["bus_factor"],
                row["top_owner"].as_str().unwrap_or("-"),
                row["path"].as_str().unwrap_or("")
            ));
        }
        text(body)
    }

    #[tool(
        description = "Symbols nothing refers to. `likely` means private, unreferenced and carrying no attribute that could register it; `possible` means it could be reached in ways the index cannot see (attribute macros, trait dispatch, external callers). Verify before deleting."
    )]
    pub(crate) async fn get_dead_code(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let rows = self
            .call(p.repo, |b, id| b.get(&format!("/v1/repos/{id}/dead-code")))
            .await?;
        let rows: Vec<&Value> = rows.as_array().into_iter().flatten().collect();
        if rows.is_empty() {
            return text("No unreferenced symbols found.");
        }
        let mut body = String::new();
        for row in rows.iter().take(60) {
            body.push_str(&format!(
                "{}  {}:{}  {} ({}, {} lines) — {}\n",
                row["certainty"].as_str().unwrap_or(""),
                row["file"].as_str().unwrap_or(""),
                row["line"],
                row["qualified"].as_str().unwrap_or(""),
                row["kind"].as_str().unwrap_or(""),
                row["lines"],
                row["reason"].as_str().unwrap_or("")
            ));
        }
        if rows.len() > 60 {
            body.push_str(&format!("… and {} more\n", rows.len() - 60));
        }
        text(body)
    }

    #[tool(
        description = "Code health: files scoring below 10 with the findings that lowered the score (long files and functions, large types, high fan-out, undocumented public API, dead code), worst first, plus documentation coverage and drift (notes citing missing or changed sources, broken links)."
    )]
    pub(crate) async fn get_health(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let report = self
            .call(p.repo, |b, id| {
                Ok(json!({
                    "files": b.get(&format!("/v1/repos/{id}/health"))?,
                    "docs": b.get(&format!("/v1/repos/{id}/doc-drift"))?,
                }))
            })
            .await?;
        let mut body = String::from("File health (10 is best):\n");
        let mut listed = 0;
        for file in report["files"].as_array().into_iter().flatten() {
            let findings: Vec<&Value> = file["findings"].as_array().into_iter().flatten().collect();
            if findings.is_empty() || listed >= 25 {
                continue;
            }
            listed += 1;
            body.push_str(&format!(
                "{}/10  {}\n",
                file["score"],
                file["path"].as_str().unwrap_or("")
            ));
            for finding in findings {
                body.push_str(&format!(
                    "    [{}] {}\n",
                    finding["detector"].as_str().unwrap_or(""),
                    finding["message"].as_str().unwrap_or("")
                ));
            }
        }
        if listed == 0 {
            body.push_str("  every file scores 10\n");
        }
        let docs = &report["docs"];
        body.push_str(&format!(
            "\nDocumentation: {:.0}% of source files are cited by a note ({} of {}).\n",
            docs["coverage"].as_f64().unwrap_or(0.0) * 100.0,
            docs["documented_files"],
            docs["source_files"]
        ));
        for drift in docs["drift"].as_array().into_iter().flatten().take(30) {
            body.push_str(&format!(
                "  {}: {} — {}\n",
                drift["kind"].as_str().unwrap_or(""),
                drift["note"].as_str().unwrap_or(""),
                drift["detail"].as_str().unwrap_or("")
            ));
        }
        text(body)
    }

    #[tool(
        description = "Why a file or symbol is the way it is: decision records that cite it (with status and whether they are stale), rationale recorded in wiki notes (Why, Gotchas, Don't), and the most recent commits touching it. Call before changing behavior that looks deliberate."
    )]
    pub(crate) async fn get_why(
        &self,
        Parameters(p): Parameters<ContextParams>,
    ) -> Result<CallToolResult, McpError> {
        let target = p.target;
        let why = self
            .call(p.repo, move |b, id| {
                b.get(&format!("/v1/repos/{id}/why?target={}", encode(&target)))
            })
            .await?;
        let mut body = format!("{}\n", why["file"].as_str().unwrap_or(""));
        let decisions: Vec<&Value> = why["decisions"].as_array().into_iter().flatten().collect();
        if !decisions.is_empty() {
            body.push_str("\nDecisions:\n");
            for d in decisions {
                body.push_str(&format!(
                    "- [{}{}] {} — {} ({})\n",
                    d["status"].as_str().unwrap_or(""),
                    if d["stale"] == true { ", stale" } else { "" },
                    d["title"].as_str().unwrap_or(""),
                    d["summary"].as_str().unwrap_or(""),
                    d["path"].as_str().unwrap_or("")
                ));
            }
        }
        for r in why["rationale"].as_array().into_iter().flatten() {
            body.push_str(&format!(
                "\n{} (from {}):\n{}\n",
                r["section"].as_str().unwrap_or(""),
                r["note"].as_str().unwrap_or(""),
                r["text"].as_str().unwrap_or("")
            ));
        }
        let commits: Vec<&Value> = why["commits"].as_array().into_iter().flatten().collect();
        if !commits.is_empty() {
            body.push_str("\nRecent commits:\n");
            for c in commits {
                body.push_str(&format!(
                    "- {} {} {} — {}\n",
                    c["hash"].as_str().unwrap_or(""),
                    c["date"].as_str().unwrap_or(""),
                    c["author"].as_str().unwrap_or(""),
                    c["subject"].as_str().unwrap_or("")
                ));
            }
        }
        if body.lines().count() == 1 {
            body.push_str(
                "\nNo decision, recorded rationale or commit history found for this file.\n",
            );
        }
        text(body)
    }

    #[tool(
        description = "List decision records (ADR files and decision notes) with status, and which are stale because the code they cite changed afterwards."
    )]
    pub(crate) async fn list_decisions(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let rows = self
            .call(p.repo, |b, id| b.get(&format!("/v1/repos/{id}/decisions")))
            .await?;
        let rows: Vec<&Value> = rows.as_array().into_iter().flatten().collect();
        if rows.is_empty() {
            return text("No decision records found.");
        }
        let mut body = String::new();
        for d in rows {
            body.push_str(&format!(
                "[{}{}] {} — {}\n",
                d["status"].as_str().unwrap_or(""),
                if d["stale"] == true { ", stale" } else { "" },
                d["path"].as_str().unwrap_or(""),
                d["title"].as_str().unwrap_or("")
            ));
            for reason in d["stale_reasons"].as_array().into_iter().flatten() {
                body.push_str(&format!("    {}\n", reason.as_str().unwrap_or("")));
            }
        }
        text(body)
    }

    #[tool(
        description = "Tests to run after a change. With no `files`, uses the uncommitted changes in the working tree. Lists the test files that can reach the changed files through the dependency graph, nearest first, with the test names and the commands that run them (`cargo test` for Rust, `dotnet test` for C#, `go test` for Go, `gradle` or `mvn` for Java and Kotlin, `ctest` or the test executable for C and C++, `pytest` or `python -m unittest` for Python, the package's own runner through its package manager for TypeScript and JavaScript: `vitest`, `jest`, `mocha`, `playwright`, `ava`, `node --test` or `bun test`), plus changed files no test reaches. Every language CodeWiki maps is covered. Each test file names the wiki note of its suite, when it has one. Call after editing and before reporting work as done."
    )]
    pub(crate) async fn get_impacted_tests(
        &self,
        Parameters(p): Parameters<ChangeParams>,
    ) -> Result<CallToolResult, McpError> {
        let files = p.files.unwrap_or_default();
        let impact = self
            .call(p.repo, move |b, id| {
                b.post(
                    &format!("/v1/repos/{id}/impacted-tests"),
                    &json!({ "files": files }),
                )
            })
            .await?;
        let files: Vec<&Value> = impact["test_files"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        let mut body = format!(
            "{} changed files reach {} tests in {} files.\n",
            impact["changed"].as_array().map(Vec::len).unwrap_or(0),
            impact["tests_total"],
            files.len()
        );
        let commands: Vec<&str> = impact["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !commands.is_empty() {
            body.push_str(&format!("\nRun:\n{}\n", commands.join("\n")));
        }
        for file in files.iter().take(40) {
            body.push_str(&impacted_file_text(file));
        }
        if files.len() > 40 {
            body.push_str(&format!("\n… and {} more test files\n", files.len() - 40));
        }
        let untested: Vec<&str> = impact["untested_changes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !untested.is_empty() {
            body.push_str(&format!(
                "\nNo test reaches:\n- {}\n",
                untested.join("\n- ")
            ));
        }
        text(body)
    }

    #[tool(
        description = "Line coverage from an LCOV (`lcov.info`) or Cobertura XML report: repository total, and the least covered files ranked by how often they change (hotspot) and how much depends on them (rank). Pass `report` (a path inside the repository) to import a new report; without it the last imported report is used, or one found at a conventional path such as `lcov.info` or `coverage.xml`."
    )]
    pub(crate) async fn get_coverage(
        &self,
        Parameters(p): Parameters<CoverageParams>,
    ) -> Result<CallToolResult, McpError> {
        let report = p.report.filter(|r| !r.is_empty());
        let coverage = self
            .call(p.repo, move |b, id| match report {
                Some(report) => b.post(
                    &format!("/v1/repos/{id}/coverage"),
                    &json!({ "report": report, "limit": 20 }),
                ),
                None => b.get(&format!("/v1/repos/{id}/coverage?limit=20")),
            })
            .await?;
        let mut body = format!(
            "Line coverage {}% ({} of {} lines, {} files, {} report {}).\n",
            coverage["percent"],
            coverage["lines_hit"],
            coverage["lines_found"],
            coverage["files"].as_array().map(Vec::len).unwrap_or(0),
            coverage["format"].as_str().unwrap_or(""),
            coverage["source"].as_str().unwrap_or("")
        );
        let gaps: Vec<&Value> = coverage["least_covered"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        if !gaps.is_empty() {
            body.push_str(
                "\nGaps worth closing first:\npriority  covered  uncovered lines  hotspot  path\n",
            );
        }
        for gap in gaps {
            body.push_str(&format!(
                "{:>8}  {:>6}%  {:>15}  {:>7}  {}\n",
                gap["score"],
                gap["percent"],
                gap["uncovered_lines"],
                gap["hotspot"],
                gap["path"].as_str().unwrap_or("")
            ));
        }
        let absent: Vec<&str> = coverage["not_in_report"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !absent.is_empty() {
            body.push_str(&format!(
                "\nSource files the report does not mention:\n- {}\n",
                absent.join("\n- ")
            ));
        }
        text(body)
    }

    #[tool(
        description = "Security pattern findings in Rust source, test code excluded: hard-coded secrets, shell commands and SQL built with `format!`, disabled TLS verification, `std::env::set_var`, world-writable file modes, plain-HTTP URLs to remote hosts, and `unsafe` blocks with no `// SAFETY:` comment. Each finding has a rule id, level, file and line. `level` sets the lowest level returned (`note`, `warning` or `error`)."
    )]
    pub(crate) async fn get_security_findings(
        &self,
        Parameters(p): Parameters<SecurityParams>,
    ) -> Result<CallToolResult, McpError> {
        let level = p.level.filter(|l| !l.is_empty());
        let rows = self
            .call(p.repo, move |b, id| match level {
                Some(level) => b.get(&format!("/v1/repos/{id}/security?level={}", encode(&level))),
                None => b.get(&format!("/v1/repos/{id}/security")),
            })
            .await?;
        let rows: Vec<&Value> = rows.as_array().into_iter().flatten().collect();
        if rows.is_empty() {
            return text("No security findings.");
        }
        let mut body = String::new();
        for row in rows.iter().take(80) {
            body.push_str(&format!(
                "{}: {}:{}: [{}] {}\n",
                row["level"].as_str().unwrap_or(""),
                row["file"].as_str().unwrap_or(""),
                row["line"],
                row["rule"].as_str().unwrap_or(""),
                row["message"].as_str().unwrap_or("")
            ));
        }
        if rows.len() > 80 {
            body.push_str(&format!("… and {} more\n", rows.len() - 80));
        }
        text(body)
    }

    #[tool(
        description = "Refactoring suggestions derived from the index, highest priority first: split a long or far-reaching file, extract a type from one with many methods, break a dependency loop between files, move a function to the file it works with. Each has the evidence behind it and ordered steps. Deterministic; no model is involved."
    )]
    pub(crate) async fn get_refactoring_plan(
        &self,
        Parameters(p): Parameters<PlanParams>,
    ) -> Result<CallToolResult, McpError> {
        let limit = p.limit.unwrap_or(10).clamp(1, 50);
        let plan = self
            .call(p.repo, move |b, id| {
                b.get(&format!("/v1/repos/{id}/refactor?limit={limit}"))
            })
            .await?;
        let plan: Vec<&Value> = plan.as_array().into_iter().flatten().collect();
        if plan.is_empty() {
            return text("Nothing to suggest.");
        }
        let mut body = String::new();
        for (number, suggestion) in plan.iter().enumerate() {
            body.push_str(&format!(
                "{}. {} (priority {})\n",
                number + 1,
                suggestion["title"].as_str().unwrap_or(""),
                suggestion["priority"]
            ));
            for line in suggestion["evidence"].as_array().into_iter().flatten() {
                body.push_str(&format!("   - {}\n", line.as_str().unwrap_or("")));
            }
            for (step, line) in suggestion["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                body.push_str(&format!(
                    "   {}. {}\n",
                    step + 1,
                    line.as_str().unwrap_or("")
                ));
            }
            body.push('\n');
        }
        text(body)
    }
}
