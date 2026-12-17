//! String pins on the release machinery of ADR 0025 as amended by ADR 0029 (unit 138-1 of
//! `docs/specs/138-github-publication.md`): `.github/workflows/release.yml`, `.github/workflows/ci.yml`'s
//! trigger block and `docs/releasing.md`.
//!
//! The workflow cannot be run from a test (no runner, and publishing a release is the owner's act),
//! so what is checked is what a text can show and what a careless edit would silently lose: the
//! **trigger** (a release is cut on request, never by a push, a pull request, a schedule or another
//! workflow), the **permissions** (`contents: write` on the publishing job only, `contents: read`
//! everywhere else), the absence of any secret but the run's own `GITHUB_TOKEN`, the absence of anything
//! that turns a failure into a pass, the **no-overwrite** rule of §5 (a checksum that has been pinned
//! must stay true: no `--clobber`, no delete, no edit), that the Linux tarball comes out of
//! `scripts/build-release.sh` (the script that proves a binary before it writes one) and that the
//! token never reaches a command line.
//!
//! Pins read the file with whole-line comments removed, so a comment may say "no `continue-on-error`"
//! without tripping the pin on `continue-on-error`. The pins are text, not a parse of YAML, and say
//! so: they catch the edits this repository has already had to take back, not every possible one.
//! Each one has been mutation-checked (the change that must turn it red is in the unit's envelope).
//! **None of this shows a green GitHub run**: that is the owner's first-run checklist in the spec.

use std::path::{Path, PathBuf};

const RELEASE: &str = ".github/workflows/release.yml";
const CI: &str = ".github/workflows/ci.yml";
const RUNBOOK: &str = "docs/releasing.md";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// A whole file, or a panic that names the file: "it is missing" is the failure these pins exist for.
fn read(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "{rel} must exist and be readable ({}): {error}",
            path.display()
        )
    })
}

/// The file without its whole-line comments (a line whose first non-blank character is `#`).
fn code(rel: &str) -> String {
    read(rel)
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The keys directly under the top-level `on:` mapping, in order. A key is an indented
/// `name:` line at the first indentation level inside `on:`.
fn trigger_keys(rel: &str) -> Vec<String> {
    let text = code(rel);
    let mut inside = false;
    let mut keys = Vec::new();
    for line in text.lines() {
        if line.starts_with("on:") {
            assert!(
                line.trim_end() == "on:",
                "{rel}: the `on:` mapping must be written as a block, one trigger per line (found `{line}`)"
            );
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        // The next top-level key ends the block.
        if !line.is_empty() && !line.starts_with(' ') {
            break;
        }
        if let Some(rest) = line.strip_prefix("  ")
            && !rest.starts_with(' ')
            && !rest.trim().is_empty()
        {
            let key = rest.split(':').next().unwrap_or("").trim();
            keys.push(key.to_owned());
        }
    }
    keys
}

/// The lines of the `inputs:` block of `workflow_dispatch`, as the input names it declares.
fn input_names(rel: &str) -> Vec<String> {
    let text = code(rel);
    let mut in_inputs = false;
    let mut indent = 0;
    let mut names = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        if trimmed == "inputs:" {
            in_inputs = true;
            indent = lead;
            continue;
        }
        if in_inputs {
            if trimmed.is_empty() {
                continue;
            }
            if lead <= indent {
                break;
            }
            if lead == indent + 2 {
                names.push(trimmed.split(':').next().unwrap_or("").to_owned());
            }
        }
    }
    names
}

fn require(rel: &str, text: &str, needle: &str, why: &str) {
    assert!(
        text.contains(needle),
        "{rel} must contain `{needle}` — {why}"
    );
}

fn forbid(rel: &str, text: &str, needle: &str, why: &str) {
    assert!(
        !text.contains(needle),
        "{rel} must not contain `{needle}` — {why}"
    );
}

/// The block of one job: the lines under `  <name>:` up to the next line indented two spaces or less.
fn job_block(text: &str, name: &str) -> String {
    let header = format!("  {name}:");
    let mut inside = false;
    let mut block = Vec::new();
    for line in text.lines() {
        if line == header {
            inside = true;
            continue;
        }
        if inside {
            let indent = line.len() - line.trim_start().len();
            if !line.trim().is_empty() && indent <= 2 {
                break;
            }
            block.push(line);
        }
    }
    assert!(inside, "a job named `{name}` must exist");
    block.join("\n")
}

/// The top-level `permissions:` block, as its `key: value` lines (a job's own sits deeper).
fn top_level_permissions(text: &str) -> Vec<String> {
    let mut inside = false;
    let mut entries = Vec::new();
    for line in text.lines() {
        if line.trim_end() == "permissions:" {
            inside = true;
            continue;
        }
        if inside {
            if !line.is_empty() && !line.starts_with(' ') {
                break;
            }
            if !line.trim().is_empty() {
                entries.push(line.trim().to_owned());
            }
        }
    }
    entries
}

#[test]
fn the_release_is_dispatch_only() {
    assert_eq!(
        trigger_keys(RELEASE),
        vec!["workflow_dispatch".to_owned()],
        "{RELEASE}: a release is cut on request — `workflow_dispatch` is the only trigger \
         (no push, pull_request, schedule, release or workflow_run)"
    );
}

#[test]
fn ci_runs_on_pull_request_push_and_dispatch_and_never_on_pull_request_target() {
    // `pull_request_target` runs the base repository's workflow with its secrets against code the
    // pull request supplies; the CI job must never be reachable that way (ADR 0029 §3).
    assert_eq!(
        trigger_keys(CI),
        vec![
            "pull_request".to_owned(),
            "push".to_owned(),
            "workflow_dispatch".to_owned()
        ],
        "{CI}: the `on:` block holds exactly pull_request, push and workflow_dispatch"
    );
    for rel in [CI, RELEASE] {
        forbid(
            rel,
            &code(rel),
            "pull_request_target",
            "it would hand the repository's token to a fork's code",
        );
    }
}

#[test]
fn ci_cancels_a_superseded_pull_request_run_and_never_a_run_on_main() {
    // A new push to a pull request makes the older run of that pull request pointless, so it is cancelled.
    // A run on `main` (or a manual dispatch) is a verdict on a commit and always completes: the post-merge
    // run is the only proof that `main` itself is green.
    let text = code(CI);
    let group = text
        .lines()
        .find(|line| line.trim_start().starts_with("group:"))
        .unwrap_or_else(|| panic!("{CI}: a top-level `concurrency:` block with a `group:`"));
    assert!(
        group.contains("github.workflow")
            && group.contains("github.event.pull_request.number")
            && group.contains("github.run_id"),
        "{CI}: the group is per workflow and per pull request, and a non-pull-request run gets its own group \
         (github.run_id) so a run on main is never cancelled by another: {group}"
    );
    let cancel = text
        .lines()
        .find(|line| line.trim_start().starts_with("cancel-in-progress:"))
        .unwrap_or_else(|| panic!("{CI}: `cancel-in-progress:` is stated"));
    assert_eq!(
        cancel.trim(),
        "cancel-in-progress: ${{ github.event_name == 'pull_request' }}",
        "{CI}: only a pull_request run may be cancelled"
    );
}

#[test]
fn the_release_takes_exactly_one_input_the_rev() {
    assert_eq!(
        input_names(RELEASE),
        vec!["rev".to_owned()],
        "{RELEASE}: exactly one input, `rev`"
    );
}

#[test]
fn write_permission_is_the_publishing_jobs_alone() {
    let text = code(RELEASE);
    assert_eq!(
        top_level_permissions(&text),
        vec!["contents: read".to_owned()],
        "{RELEASE}: the workflow's default is `contents: read` and nothing else"
    );
    let build = job_block(&text, "build");
    let publish = job_block(&text, "publish");
    assert!(
        build.contains("contents: read") && !build.contains(": write"),
        "{RELEASE}: the build job runs the rev's code and holds `contents: read`, never write:\n{build}"
    );
    assert!(
        publish.contains("contents: write"),
        "{RELEASE}: the publishing job holds `contents: write`:\n{publish}"
    );
    assert_eq!(
        text.matches(": write").count(),
        1,
        "{RELEASE}: exactly one write permission in the whole workflow, the publishing job's"
    );
    for broader in [
        "write-all",
        "id-token",
        "packages:",
        "actions:",
        "pull-requests:",
    ] {
        forbid(
            RELEASE,
            &text,
            broader,
            "the publishing job needs `contents: write` and no other scope",
        );
    }
    // The job that holds the token runs none of the rev's code.
    forbid(
        RELEASE,
        &publish,
        "actions/checkout",
        "the publishing job checks out nothing: it must not be able to run the rev's code",
    );
    forbid(
        RELEASE,
        &publish,
        "scripts/",
        "the publishing job runs no script from the tree",
    );
    forbid(
        RELEASE,
        &build,
        "GITHUB_TOKEN",
        "the job that runs the rev's code does not receive the token",
    );
    forbid(
        RELEASE,
        &build,
        "GH_TOKEN",
        "the job that runs the rev's code does not receive the token",
    );
}

#[test]
fn ci_is_read_only_and_references_no_secret() {
    let text = code(CI);
    assert_eq!(
        top_level_permissions(&text),
        vec!["contents: read".to_owned()],
        "{CI}: `permissions: contents: read` at the top level, nothing broader"
    );
    let gate = job_block(&text, "gate");
    assert!(
        gate.contains("contents: read") && !gate.contains(": write"),
        "{CI}: the `gate` job runs the PR's code and holds `contents: read`, never write:\n{gate}"
    );
    forbid(
        CI,
        &gate,
        "secrets.",
        "the `gate` job references no secret: a fork's pull request must not reach one",
    );
    forbid(
        CI,
        &gate,
        "GITHUB_TOKEN",
        "the `gate` job does not use the token",
    );
    forbid(
        CI,
        &gate,
        "GH_TOKEN",
        "the `gate` job does not use the token",
    );
    // Every `secrets.` reference in ci.yml must be the run's own GITHUB_TOKEN (never a repository secret).
    for (at, _) in text.match_indices("secrets.") {
        assert!(
            text[at..].starts_with("secrets.GITHUB_TOKEN"),
            "{CI}: no repository secret may be referenced; only secrets.GITHUB_TOKEN is allowed, found `{}`",
            text[at..].lines().next().unwrap_or("")
        );
    }
    assert!(
        text.lines().any(|line| line.trim() == "gate:"),
        "{CI}: the job id stays `gate`, the name branch protection requires"
    );
}

#[test]
fn ci_publish_artifact_job_is_isolated_and_fork_guarded() {
    let text = code(CI);
    let gate = job_block(&text, "gate");
    let publish = job_block(&text, "publish-artifact");

    // Gate uploads the verification report summary unconditionally (even on red).
    require(
        CI,
        &gate,
        "actions/upload-artifact@",
        "the `gate` job uploads the verification report for the isolated publisher",
    );
    require(
        CI,
        &gate,
        "retention-days: 1",
        "transient CI hand-off artifacts use 1-day retention",
    );

    // Downstream publish-artifact job is isolated, fork-guarded, and holds only pull-requests: write.
    require(
        CI,
        &publish,
        "needs: [gate]",
        "publish-artifact runs strictly after `gate`",
    );
    require(
        CI,
        &publish,
        "github.event.pull_request.head.repo.full_name == github.repository",
        "publish-artifact must never run with write permissions on fork PRs",
    );
    require(
        CI,
        &publish,
        "github.event_name == 'pull_request'",
        "publish-artifact only runs on pull_request events",
    );
    require(
        CI,
        &publish,
        "always()",
        "publish-artifact still publishes RED verification reports when `gate` fails",
    );
    assert!(
        publish.contains("contents: read") && publish.contains("pull-requests: write"),
        "{CI}: `publish-artifact` holds `contents: read` and `pull-requests: write`:\n{publish}"
    );
    assert_eq!(
        text.matches(": write").count(),
        1,
        "{CI}: exactly one write permission in the whole workflow (`pull-requests: write` in `publish-artifact`)"
    );
    for broader in [
        "contents: write",
        "write-all",
        "id-token",
        "packages:",
        "actions:",
    ] {
        forbid(
            CI,
            &text,
            broader,
            "CI must never hold broader write scopes than `pull-requests: write` in `publish-artifact`",
        );
    }
    // Isolation: publish-artifact never checks out or executes repository code.
    forbid(
        CI,
        &publish,
        "actions/checkout",
        "publish-artifact checks out nothing: it must not be able to run untrusted PR code",
    );
    forbid(
        CI,
        &publish,
        "scripts/",
        "publish-artifact runs no script from the repository tree",
    );
    require(
        CI,
        &publish,
        "actions/download-artifact@",
        "publish-artifact downloads the report uploaded by `gate`",
    );
    require(
        CI,
        &publish,
        "gh extension install github/gh-pr-artifact",
        "publish-artifact installs the official gh-pr-artifact extension",
    );
    require(
        CI,
        &publish,
        "gh pr-artifact publish",
        "publish-artifact publishes the commit-pinned verification-report",
    );
    require(
        CI,
        &publish,
        "--name verification-report",
        "publish-artifact uses the standard fixed slot name `verification-report`",
    );
    require(
        CI,
        &publish,
        "github.event.pull_request.head.sha",
        "publish-artifact pins the artifact to the PR head commit SHA",
    );
}

#[test]
fn every_download_of_a_tool_in_ci_retries_a_transient_error_and_still_checks_the_hash() {
    let text = code(CI);
    for line in text.lines().filter(|line| line.contains("curl ")) {
        assert!(
            line.contains("--retry 3 --retry-all-errors"),
            "{CI}: a download retries a transient server error (a 504 failed the first run once):\n{line}"
        );
    }
    assert!(
        text.matches("curl ").count() >= 2,
        "{CI}: the rustup installer and the nextest tarball are both downloaded with curl"
    );
    // The hash is compared after the download, and a mismatch is never retried around.
    require(
        CI,
        &text,
        "sha256sum -c -",
        "the nextest tarball is verified against its pinned SHA-256",
    );
    require(
        CI,
        &text,
        "SHA256=32d1d8c0567b7a80bee2bad8bb09125c846da96bc009b2de11ec08557290c770",
        "the pin of the nextest tarball is unchanged by the move",
    );
    forbid(
        CI,
        &text,
        "|| true",
        "it would swallow the failure it follows",
    );
}

#[test]
fn the_nextest_download_falls_back_to_the_api_asset_route_and_is_still_hash_checked() {
    // 2026-11-09: `github.com/.../releases/download/...` answered 504 for this asset on every try
    // (reproduced from outside CI) while GitHub's status page was green, and the same asset came
    // down intact through the API asset route. The fallback is the same file, so it changes where
    // the bytes come from and nothing about what is accepted: the pin below still decides.
    let text = code(CI);
    require(
        CI,
        &text,
        "https://api.github.com/repos/nextest-rs/nextest/releases/assets/660814555",
        "the fallback names the pinned asset by id, so a name cannot be re-pointed",
    );
    require(
        CI,
        &text,
        "Accept: application/octet-stream",
        "the API asset route serves the bytes only for this Accept header",
    );
    let primary = text
        .find("releases/download/cargo-nextest")
        .expect("primary url");
    let fallback = text
        .find("releases/assets/660814555")
        .expect("fallback url");
    // The first hash check AFTER the primary: another tool's step (minisign's) may check its own
    // tarball earlier in the file.
    let check = primary + text[primary..].find("sha256sum -c -").expect("hash check");
    assert!(
        primary < fallback && fallback < check,
        "{CI}: the primary is tried first and the hash is checked after BOTH routes, never between"
    );
    forbid(
        CI,
        &text,
        "Authorization",
        "the fallback is anonymous: CI does not use the token (ci_is_read_only_and_references_no_secret)",
    );
}

#[test]
fn no_step_turns_a_failure_into_a_pass() {
    for rel in [RELEASE, CI] {
        let text = code(rel);
        forbid(
            rel,
            &text,
            "continue-on-error",
            "a release or a gate that fails must fail the run",
        );
        forbid(
            rel,
            &text,
            "|| true",
            "it would swallow the failure it follows",
        );
        forbid(
            rel,
            &text,
            "||true",
            "it would swallow the failure it follows",
        );
        forbid(rel, &text, "set +e", "it would let a failed command pass");
    }
    // The release has no pipe into `tee`: the pipeline's status is tee's, not the command's
    // (AGENTS.md). ci.yml uses one on purpose and reads PIPESTATUS, which the release does not need.
    forbid(
        RELEASE,
        &code(RELEASE),
        "| tee",
        "the pipeline's status is tee's, not the command's (AGENTS.md)",
    );
}

#[test]
fn neither_workflow_names_the_old_host() {
    for rel in [RELEASE, CI] {
        let text = read(rel);
        for old in [
            "xantu-barb",
            ".ts.net",
            "FORGEJO",
            "forgejo",
            "Forgejo",
            "RELEASE_TOKEN",
        ] {
            forbid(
                rel,
                &text,
                old,
                "the public workflows know nothing of the private host or its credentials (ADR 0029)",
            );
        }
    }
}

#[test]
fn the_release_builds_with_the_script_that_proves_the_binary() {
    let text = code(RELEASE);
    require(
        RELEASE,
        &text,
        "scripts/build-release.sh",
        "the binary is built, proved and bundled by one script (ADR 0025 §2), not by steps of the workflow",
    );
    require(
        RELEASE,
        &text,
        "--rev",
        "the script is told which rev to release",
    );
    require(
        RELEASE,
        &text,
        "--out",
        "the script is told where the assets go",
    );
    require(
        RELEASE,
        &text,
        "!= refs/heads/main",
        "the tooling that proves the binary is main's: a dispatch from another ref is refused",
    );
    require(
        RELEASE,
        &text,
        "merge-base --is-ancestor",
        "only a rev on main is released (the script proves the Baseline with the trust anchor of the rev it builds)",
    );
    require(
        RELEASE,
        &text,
        "case $REV_INPUT in",
        "the rev input is a name, never a command: its alphabet is checked before it reaches git",
    );
    require(
        RELEASE,
        &text,
        "\"$full\" != \"$REL_FULL\"",
        "what is published is the rev that was checked to be on main",
    );
    require(
        RELEASE,
        &text,
        "sha256sum \"$RELEASE_OUT/$tarball\"",
        "the sidecar is re-checked against the tarball after the artifact hand-over",
    );
    forbid(
        RELEASE,
        &text,
        "cargo build",
        "a build here would bypass the proofs the script runs before writing a tarball",
    );
    forbid(
        RELEASE,
        &text,
        "tar -c",
        "a tarball made here would not be the one that passed the proofs",
    );
}

#[test]
fn the_release_keeps_the_runner_prerequisites_of_ci() {
    let text = code(RELEASE);
    require(
        RELEASE,
        &text,
        "command -v cc",
        "a rustup toolchain is not sufficient: build scripts need a linker (ci.yml)",
    );
    require(
        RELEASE,
        &text,
        "command -v minisign",
        "the Baseline proof has no SKIP: no verifier is UNVERIFIABLE and blocks (ci.yml)",
    );
    require(
        RELEASE,
        &text,
        "rustup toolchain install",
        "the pinned toolchain must be present before the script builds",
    );
    require(
        RELEASE,
        &text,
        "GITHUB_PATH",
        "a step's `export` does not reach the next step; the toolchain is published through the runner",
    );
    require(
        RELEASE,
        &text,
        "fetch-depth: 0",
        "the rev to release is resolved in the checkout's history",
    );
    for line in text.lines().filter(|line| line.contains("curl ")) {
        assert!(
            line.contains("--retry 3 --retry-all-errors"),
            "{RELEASE}: the rustup download retries a transient error:\n{line}"
        );
    }
}

#[test]
fn the_upload_cannot_overwrite_an_asset() {
    let text = code(RELEASE);
    // It looks before it writes, and a name that is already there is an error, not a replacement.
    require(
        RELEASE,
        &text,
        "--json assets",
        "the release's existing assets are listed before anything is uploaded",
    );
    require(
        RELEASE,
        &text,
        "already exists on release $tag — refusing to replace it",
        "an asset name that already exists is an error naming the rule (ADR 0025 §5)",
    );
    // And the refusal comes first: the check is before the first byte is uploaded, not after.
    let refusal = text.find("already exists on release").unwrap_or(usize::MAX);
    require(
        RELEASE,
        &text,
        "gh release upload \"$tag\"",
        "the upload the ordering below is measured against",
    );
    let first_upload = text
        .find("gh release upload \"$tag\"")
        .unwrap_or(usize::MAX);
    assert!(
        refusal < first_upload,
        "{RELEASE}: the existing-asset check must come before the first upload, not after it"
    );
    // The tarball goes last: a visible tarball means the other two assets are there.
    require(
        RELEASE,
        &text,
        "names=\"req-$rev-$target.build-info req-$rev-$target.tar.gz.sha256 $tarball\"",
        "the tarball is uploaded last, so it is the signal that the release is complete",
    );
    // And the count afterwards, which is what a racing second run shows up in.
    require(
        RELEASE,
        &text,
        "after the upload; expected exactly once",
        "each name exactly once after the upload",
    );
    // A draft release is refused, not published into or edited.
    require(
        RELEASE,
        &text,
        "exists as a draft",
        "an asset uploaded into a draft is invisible to adopters",
    );
    for spelling in [
        // replacing, deleting or editing what is published
        "--clobber",
        "gh release delete",
        "gh release delete-asset",
        "gh release edit",
        "gh release create --draft",
        // raw API access, which could do any of the above under another name. `gh api` is allowed in exactly one
        // spelling, the read of a tag's commit (ADR 0055 decision 5), pinned in `the_tag_is_the_version_...` below.
        "-X PUT",
        "-X PATCH",
        "-X DELETE",
        "--method",
        "--request",
        "--upload-file",
        "-T ",
        // ending a step green after a failure, or printing the credential
        "|| :",
        "|| exit 0",
        "set -ex",
        "set -x",
        "set -eux",
        "set -euxo",
        "GH_DEBUG",
        "--verbose",
        "--trace",
    ] {
        forbid(
            RELEASE,
            &text,
            spelling,
            "a spelling that deletes or replaces an asset, ends the step green after a failure, or prints the credential",
        );
    }
}

/// ADR 0055 decisions 3, 4 and 5, as far as a text can show them (`tests/release_publish.rs` runs the publish script,
/// `tests/release_version.rs` runs the version check).
#[test]
fn the_version_is_checked_in_the_build_job_before_anything_is_built_and_never_by_checking_the_rev_out()
 {
    let text = code(RELEASE);
    let build = job_block(&text, "build");
    require(
        RELEASE,
        &build,
        "version: ${{ steps.version.outputs.version }}",
        "the build job hands the version to the publish job as an output",
    );
    require(
        RELEASE,
        &build,
        "- name: the version the rev declares is checked against the previous release",
        "a step of its own, named for what it decides",
    );
    require(
        RELEASE,
        &build,
        "id: version",
        "the step's output is the job's output",
    );
    require(
        RELEASE,
        &build,
        "bash scripts/release-version-check.sh check --rev \"$REL_FULL\" --facts",
        "the comparison is one tested script reading the rev's Cargo.toml from git (AGENTS.md: no check logic in workflow YAML)",
    );
    require(
        RELEASE,
        &build,
        "--facts \"$RUNNER_TEMP/release-facts/facts\"",
        "the facts are release-notes.sh's, read once, never computed a second time in the workflow",
    );
    let notes = build.find("scripts/release-notes.sh").unwrap_or(usize::MAX);
    let check = build
        .find("scripts/release-version-check.sh")
        .unwrap_or(usize::MAX);
    let built = build.find("scripts/build-release.sh").unwrap_or(0);
    assert!(
        notes < check && check < built,
        "{RELEASE}: the facts are written, then the version is judged, then anything is built: a refusal costs no build"
    );
    // The refusal is a failed step, and it names the reason (the script's stderr) before the job ends.
    require(
        RELEASE,
        &build,
        "release-version-check.sh refused this release",
        "a failed check is a red job that says whose refusal it is",
    );
    // Never check the rev out: the workflow and its proofs stay main's.
    for jobname in ["build", "build-macos"] {
        let block = job_block(&text, jobname);
        for spelling in [
            "git checkout",
            "git switch",
            "git restore",
            "git worktree",
            "git reset",
            "ref:",
        ] {
            forbid(
                RELEASE,
                &block,
                spelling,
                "the rev is never checked out here: its version is read with `git show <rev>:Cargo.toml` and scripts/build-release.sh builds a clean copy itself",
            );
        }
    }
    // The hand-over of the facts to the publish job is the version output alone, not a file or an artifact.
    forbid(
        RELEASE,
        &text,
        "name: release-facts",
        "the facts are the build job's; the publishing job receives only the version",
    );
}

#[test]
fn the_tag_is_the_version_and_it_is_bound_to_the_rev_on_every_path() {
    let text = code(RELEASE);
    let publish = job_block(&text, "publish");
    require(
        RELEASE,
        &publish,
        "REL_VERSION: ${{ needs.build.outputs.version }}",
        "the publish job takes the version from the build job's output",
    );
    require(
        RELEASE,
        &publish,
        "- name: publish the release v<VERSION>, refusing to replace any asset",
        "the step is named for the tag it publishes",
    );
    require(
        RELEASE,
        &publish,
        "tag=\"v$REL_VERSION\"",
        "the tag is v<VERSION>",
    );
    forbid(
        RELEASE,
        &text,
        "tag=\"rev-$rev\"",
        "a release is no longer tagged by its rev (ADR 0055 decision 3)",
    );
    // The one `gh api` there is, in the one spelling: a read of the tag's commit.
    let wanted = "gh api \"repos/$GH_REPO/commits/$tag\" --jq .sha";
    let mut seen = 0;
    for line in publish.lines().filter(|l| l.contains("gh api")) {
        seen += 1;
        assert!(
            line.contains(wanted),
            "{RELEASE}: `gh api` appears only as `{wanted}`, found `{line}`"
        );
        for write in [
            "-X",
            "--method",
            "--request",
            "-f ",
            "-F ",
            "--field",
            "--raw-field",
            "--input",
        ] {
            assert!(
                !line.contains(write),
                "{RELEASE}: the API call is a read: `{line}`"
            );
        }
    }
    assert_eq!(
        seen, 1,
        "{RELEASE}: exactly one `gh api` call, the tag's commit"
    );
    assert!(
        !code(RELEASE).replace(&publish, "").contains("gh api"),
        "{RELEASE}: no other job calls the API"
    );
    // The tag check comes before the release is looked up or created, and before the first upload.
    let tag_check = publish.find(wanted).unwrap_or(usize::MAX);
    let lookup = publish
        .find("gh release view \"$tag\" --json isDraft")
        .unwrap_or(0);
    let create = publish.find("gh release create").unwrap_or(0);
    let upload = publish.find("gh release upload \"$tag\"").unwrap_or(0);
    assert!(
        tag_check < lookup && lookup < create && create < upload,
        "{RELEASE}: tag, then release lookup, then creation, then upload"
    );
    require(
        RELEASE,
        &publish,
        "gh release create \"$tag\" --target \"$full\"",
        "a new release is created at the rev",
    );
    require(
        RELEASE,
        &publish,
        "echo \"released $tag\"",
        "the log ends with `released v<VERSION>`",
    );
    require(
        RELEASE,
        &publish,
        "pin ($target): VERSION=$REL_VERSION REV=$rev SHA256=$sum TARGET=$target",
        "the pin line the owner copies carries the version",
    );
    // It still checks out no code and runs no script (write_permission_is_the_publishing_jobs_alone).
    forbid(
        RELEASE,
        &publish,
        "actions/checkout",
        "the publishing job checks out nothing",
    );
}

#[test]
fn the_runbook_covers_the_version_bump_and_the_version_dispatch() {
    let text = read(RUNBOOK);
    for (needle, why) in [
        (
            "## Bump the version",
            "the bump is its own pull request, and the runbook says how",
        ),
        (
            "scripts/release-version-check.sh",
            "the check the dispatch will make, run before it",
        ),
        (
            "lock-exception",
            "the Cargo.lock exception a bump commit is held to",
        ),
        ("docs/sbom.cdx.json", "the one other file a bump moves"),
        ("v<VERSION>", "the tag of a release"),
        (
            "rev-3294a46",
            "the first real run of the workflow's own macOS job and release notes",
        ),
        (
            "43868208448",
            "the duplicate dispatch that exercised the no-overwrite refusal",
        ),
        ("half an hour", "a first dispatch can sit queued"),
        ("VERSION=", "the pin line carries the version"),
    ] {
        require(RUNBOOK, &text, needle, why);
    }
}

#[test]
fn the_only_credential_is_the_runs_own_token_and_it_is_never_on_a_command_line() {
    let text = code(RELEASE);
    // Every `secrets.` reference is the token the run mints for itself: no repository secret
    // (no RELEASE_TOKEN, no REQ_RELEASE_TOKEN) is read, so there is nothing for the owner to provision.
    let mut seen = 0;
    for (at, _) in text.match_indices("secrets.") {
        seen += 1;
        assert!(
            text[at..].starts_with("secrets.GITHUB_TOKEN"),
            "{RELEASE}: the only secrets reference allowed is secrets.GITHUB_TOKEN, found `{}`",
            text[at..].lines().next().unwrap_or("")
        );
    }
    assert!(
        seen >= 1,
        "{RELEASE}: the publishing job authenticates with secrets.GITHUB_TOKEN"
    );
    forbid(
        RELEASE,
        &text,
        "RELEASE_TOKEN",
        "no repository secret is read by the release",
    );
    // The token is mapped into one environment variable `gh` reads, and into no argument list.
    for line in text.lines().filter(|line| line.contains("GH_TOKEN")) {
        assert!(
            line.trim_start() == "GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}",
            "{RELEASE}: GH_TOKEN appears only as the env mapping of the token, found `{line}`"
        );
    }
    for line in text.lines().filter(|line| line.contains("GITHUB_TOKEN")) {
        assert!(
            line.trim_start() == "GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}",
            "{RELEASE}: GITHUB_TOKEN appears only in that mapping, found `{line}`"
        );
    }
    forbid(RELEASE, &text, "xtrace", "a trace would print the token");
    forbid(
        RELEASE,
        &text,
        "gh auth",
        "the token stays in the environment, never written by a login",
    );
    forbid(
        RELEASE,
        &text,
        "curl -v",
        "a verbose curl prints request headers",
    );
}

#[test]
fn the_runbook_is_for_github_and_names_the_machinery_and_the_first_run() {
    let text = read(RUNBOOK);
    for name in [
        "scripts/build-release.sh",
        "examples/install-req.sh",
        ".github/workflows/release.yml",
        "gh release upload",
        "GITHUB_TOKEN",
        "contents: write",
        "REQ_RELEASE_TOKEN",
        "glibc",
        "-dirty",
        "## First run on GitHub",
        "## Install timing",
        "https://github.com/autox-my/req",
    ] {
        require(
            RUNBOOK,
            &text,
            name,
            "the runbook names every part of the release machinery and the owner's first-run checklist",
        );
    }
    for old in [
        "xantu-barb",
        ".ts.net",
        ".forgejo",
        "Forgejo",
        "install-timing.yml",
        "write:repository",
        "read:repository",
    ] {
        forbid(
            RUNBOOK,
            &text,
            old,
            "the runbook is for the GitHub repository; the old host is history (ADR 0029)",
        );
    }
    // The only token variable it names is the install's optional one, never a `RELEASE_TOKEN` secret.
    for (at, _) in text.match_indices("RELEASE_TOKEN") {
        assert!(
            text[..at].ends_with("REQ_"),
            "{RUNBOOK}: a bare RELEASE_TOKEN secret no longer exists (GITHUB_TOKEN is the credential)"
        );
    }
}

#[test]
fn agents_md_points_at_the_runbook() {
    let text = read("AGENTS.md");
    let line = text
        .lines()
        .find(|l| l.contains("docs/releasing.md"))
        .unwrap_or_else(|| {
            panic!("AGENTS.md must name docs/releasing.md under \"Where things live\"")
        });
    assert!(
        line.trim_start().starts_with("- "),
        "AGENTS.md: the pointer to docs/releasing.md is one bullet line: `{line}`"
    );
}

#[test]
fn the_release_notes_are_made_in_the_build_job_and_only_read_by_the_publishing_job() {
    let text = code(RELEASE);
    let build = job_block(&text, "build");
    let publish = job_block(&text, "publish");
    // Made by main's script, in the job that holds no token and reads history (ADR 0031).
    require(
        RELEASE,
        &build,
        "scripts/release-notes.sh",
        "the notes are written by one tested script in the read-only build job, not by a step of the workflow",
    );
    require(
        RELEASE,
        &build,
        "name: release-notes",
        "the notes travel as their own artifact, apart from the assets the publish job re-checks",
    );
    // Before the build script, so notes that cannot be written fail the release before anything is built.
    let notes_at = build.find("scripts/release-notes.sh").unwrap_or(usize::MAX);
    let build_at = build.find("scripts/build-release.sh").unwrap_or(0);
    assert!(
        notes_at < build_at,
        "{RELEASE}: the notes step must come before the build script"
    );
    // The publishing job reads a file and hands it to `gh`; it runs no script and writes no notes of its own.
    require(
        RELEASE,
        &publish,
        "name: release-notes",
        "the publishing job downloads the notes artifact",
    );
    require(
        RELEASE,
        &publish,
        "--notes-file \"$NOTES_FILE\"",
        "the release is created with the notes file",
    );
    forbid(
        RELEASE,
        &publish,
        "release-notes.sh",
        "the publishing job holds the token and runs no script",
    );
    for spelling in [
        "--generate-notes",
        "--notes \"",
        "--notes '",
        "--notes-start-tag",
    ] {
        forbid(
            RELEASE,
            &text,
            spelling,
            "notes come from the tested script only: GitHub's generator would drop the identity block, and an inline string would be a second source",
        );
    }
    // A missing or empty file is a refusal before the first write.
    require(
        RELEASE,
        &publish,
        "refusing to publish without them",
        "the publishing job refuses a release whose notes did not arrive",
    );
}

#[test]
fn the_macos_tarball_is_built_by_a_read_only_job_of_the_same_run() {
    let text = code(RELEASE);
    let mac = job_block(&text, "build-macos");
    let publish = job_block(&text, "publish");
    require(
        RELEASE,
        &mac,
        "runs-on: macos-15",
        "an Apple-silicon runner: the one macOS target ADR 0025 supports",
    );
    // It runs the rev's code, so it holds no write permission and no credential, like the Linux job.
    require(
        RELEASE,
        &mac,
        "contents: read",
        "the job that runs the rev's code is read-only",
    );
    for forbidden in [": write", "GITHUB_TOKEN", "GH_TOKEN", "secrets."] {
        forbid(
            RELEASE,
            &mac,
            forbidden,
            "the macOS job runs the rev's code: no write permission, no token, no secret",
        );
    }
    // It builds the commit the Linux job resolved and proved to be on main, with main's script.
    require(
        RELEASE,
        &mac,
        "needs: build",
        "it waits for the resolved SHA",
    );
    require(
        RELEASE,
        &mac,
        "needs.build.outputs.full",
        "both targets are the same commit: a ref input could move between two resolutions",
    );
    require(
        RELEASE,
        &mac,
        "!= refs/heads/main",
        "only main's tooling runs",
    );
    require(
        RELEASE,
        &mac,
        "merge-base --is-ancestor",
        "the commit is re-checked to be on main",
    );
    require(
        RELEASE,
        &mac,
        "scripts/build-release.sh",
        "the same script that proves a binary before it writes a tarball",
    );
    require(
        RELEASE,
        &mac,
        "command -v minisign",
        "the Baseline proof has no SKIP on this runner either",
    );
    forbid(
        RELEASE,
        &mac,
        "cargo build",
        "a build here would bypass the proofs the script runs before writing a tarball",
    );
    // Its assets travel under their own artifact name; the publishing job needs both targets.
    require(
        RELEASE,
        &mac,
        "name: release-out-aarch64-apple-darwin",
        "the macOS assets are their own artifact",
    );
    require(
        RELEASE,
        &text,
        "name: release-out-x86_64-unknown-linux-gnu",
        "the Linux assets are their own artifact",
    );
    require(
        RELEASE,
        &publish,
        "needs: [build, build-macos]",
        "a release has both targets or none: the publishing job waits for both builds",
    );
    require(
        RELEASE,
        &publish,
        "pattern: release-out-*",
        "it receives both artifacts",
    );
    require(
        RELEASE,
        &publish,
        "merge-multiple: true",
        "into one directory it re-checks",
    );
    require(
        RELEASE,
        &publish,
        "for target in x86_64-unknown-linux-gnu aarch64-apple-darwin; do",
        "both targets are checked before the first write",
    );
}

#[test]
fn each_build_job_reproduces_its_tarball_before_handing_it_on() {
    // ADR 0035: a binary the runner cannot derive again from the rev is not released. The step sits
    // between the build and the artifact upload of the same job, so a DIFFERS verdict fails the job
    // before the publishing job can receive the assets.
    let text = code(RELEASE);
    for (job, target, artifact) in [
        (
            "build",
            "x86_64-unknown-linux-gnu",
            "release-out-x86_64-unknown-linux-gnu",
        ),
        (
            "build-macos",
            "aarch64-apple-darwin",
            "release-out-aarch64-apple-darwin",
        ),
    ] {
        let block = job_block(&text, job);
        let built = block
            .find("bash scripts/build-release.sh")
            .unwrap_or_else(|| panic!("{job}: no build step"));
        let reproduced = block
            .find("bash scripts/reproduce.sh --rev \"$REL_FULL\" --against")
            .unwrap_or_else(|| {
                panic!("{job}: does not run scripts/reproduce.sh --against the tarball it built")
            });
        let handed = block
            .find(&format!("name: {artifact}"))
            .unwrap_or_else(|| panic!("{job}: no hand-over of {artifact}"));
        assert!(
            built < reproduced && reproduced < handed,
            "{job}: the reproduction check must run after the build and before the hand-over to the publishing job"
        );
        require(
            RELEASE,
            &block,
            &format!("req-*-{target}.tar.gz"),
            "the check compares the tarball of this job's own target",
        );
    }
    // The publishing job runs none of the rev's code, so the check cannot live there.
    forbid(
        RELEASE,
        &job_block(&text, "publish"),
        "reproduce.sh",
        "the publishing job runs none of the rev's code",
    );
}

/// 2026-11-11: the runners could not resolve any Ubuntu archive host for over half an hour, so `apt-get
/// install minisign` failed every pull request for a reason that was not the change. Both workflows now
/// take the pinned prebuilt release, hash-checked after either download route, as nextest is.
#[test]
fn minisign_is_the_pinned_release_hash_checked_never_apt() {
    for file in [CI, RELEASE] {
        let text = code(file);
        forbid(
            file,
            &text,
            "apt-get install -y -o Acquire::Retries=3 minisign",
            "a package mirror outage must not make the verifier unavailable",
        );
        require(
            file,
            &text,
            "SHA256=9a599b48ba6eb7b1e80f12f36b94ceca7c00b7a5173c95c3efc88d9822957e73",
            "the tarball is pinned by hash: a swapped artefact must not become the verifier",
        );
        let primary = text
            .find("releases/download/${VERSION}/minisign-")
            .expect("primary url");
        let fallback = text
            .find("releases/assets/220886623")
            .expect("fallback url");
        let check = primary + text[primary..].find("sha256sum -c -").expect("hash check");
        assert!(
            primary < fallback && fallback < check,
            "{file}: the hash is checked after BOTH routes, never between"
        );
        require(
            file,
            &text,
            "command -v minisign",
            "the effect is verified after the install, naming the reason when it is absent",
        );
    }
}
