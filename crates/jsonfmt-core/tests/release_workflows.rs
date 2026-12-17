//! Security contract of the release workflows (ADR 0013, ADR 0014), checked on the
//! workflow files as text so that a later edit cannot silently weaken it:
//!
//! - `release.yml` runs on release-tag pushes (and as a dry run by hand), never on pull
//!   requests or branch pushes, and has no secrets, no environment and no write access;
//! - `release-sign.yml` is started only by completed `Release` runs, holds the only reference
//!   to the signing secret, in one job of the `release` environment, which receives only
//!   `SHA256SUMS`;
//! - `publish-release.yml` stays manual, typed-confirmation and environment-gated;
//! - no workflow uses `pull_request_target`, and every action is pinned to a commit SHA.
//!
//! Comment lines are ignored, so the explanations in the files do not count.

use std::path::PathBuf;

fn workflow(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The file without comment lines and trailing comments after `uses:` pins.
fn code(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// The text of one top-level job (from `  <name>:` to the next job), comments removed.
fn job(text: &str, name: &str) -> String {
    let lines = code(text);
    let header = format!("  {name}:");
    let start = lines
        .iter()
        .position(|l| l == &header)
        .unwrap_or_else(|| panic!("job {name} not found"));
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.len() > 2 && l.starts_with("  ") && !l.starts_with("   "))
        .map_or(lines.len(), |i| start + 1 + i);
    lines[start..end].join("\n")
}

/// The `on:` block (until the next top-level key).
fn triggers(text: &str) -> String {
    let lines = code(text);
    let start = lines
        .iter()
        .position(|l| l == "on:")
        .expect("no `on:` block");
    lines[start + 1..]
        .iter()
        .take_while(|l| l.is_empty() || l.starts_with(' '))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
}

const ALL: [&str; 5] = [
    "ci.yml",
    "packaging.yml",
    "release.yml",
    "release-sign.yml",
    "publish-release.yml",
];

#[test]
fn no_workflow_uses_pull_request_target_or_unpinned_actions() {
    for name in ALL {
        let text = workflow(name);
        let code = code(&text).join("\n");
        assert!(
            !code.contains("pull_request_target"),
            "{name} must not use pull_request_target"
        );
        for line in code.lines().filter(|l| {
            l.trim_start().starts_with("- uses:") || l.trim_start().starts_with("uses:")
        }) {
            let reference = line.split('@').nth(1).unwrap_or("");
            let sha = reference.split_whitespace().next().unwrap_or("");
            assert!(
                sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
                "{name}: action not pinned to a full commit SHA: {line}"
            );
        }
    }
}

#[test]
fn the_signing_secret_appears_only_in_the_sign_job_of_release_sign() {
    for name in ALL {
        let code = code(&workflow(name)).join("\n");
        let uses = code.matches("JSONFMT_RELEASE_SIGNING_KEY").count();
        if name == "release-sign.yml" {
            assert_eq!(
                uses, 2,
                "release-sign.yml: the secret must be passed exactly once (name + value)"
            );
            let sign = job(&workflow(name), "sign");
            assert_eq!(
                sign.matches("secrets.JSONFMT_RELEASE_SIGNING_KEY").count(),
                1
            );
            assert!(
                sign.contains("environment: release"),
                "sign job must use the release environment"
            );
        } else {
            assert_eq!(uses, 0, "{name} must not reference the signing secret");
        }
    }
}

#[test]
fn release_runs_on_tags_and_by_hand_only_and_never_sees_secrets() {
    let text = workflow("release.yml");
    let on = triggers(&text);
    assert!(
        on.contains("  push:\n    tags:"),
        "release.yml must run on tag pushes"
    );
    assert!(
        on.contains("workflow_dispatch:"),
        "the manual dry run must stay available"
    );
    assert!(
        !on.contains("branches"),
        "release.yml must not run on branch pushes"
    );
    assert!(
        !on.contains("pull_request"),
        "release.yml must not run on pull requests"
    );
    let code = code(&text).join("\n");
    assert!(
        !code.contains("secrets."),
        "release.yml must not use secrets"
    );
    assert!(
        !code.contains("environment:"),
        "release.yml must not use an environment"
    );
    assert!(
        !code.contains("contents: write"),
        "release.yml must not write to the repository"
    );
    assert!(
        !code.contains("gh release"),
        "release.yml must not create or change releases"
    );
    assert!(
        code.contains(
            "release-tag.sh check \"$GITHUB_REPOSITORY\" \"$TAG\" \"$GITHUB_SHA\" --require"
        ) && code.contains("release-tag.sh on-main \"$GITHUB_REPOSITORY\" \"$GITHUB_SHA\""),
        "tag runs must check the tag and that its commit is on main"
    );
    let prepare = job(&text, "prepare");
    assert!(
        prepare.contains("release-tag.sh ci-passed \"$GITHUB_REPOSITORY\" \"$GITHUB_SHA\"")
            && prepare.contains("actions: read"),
        "tag runs must require green CI"
    );
    // ADR 0019: release candidates are optional, so a final tag needs no earlier candidate.
    assert!(
        !code.contains("rc-validated"),
        "release.yml must not require a release candidate (ADR 0019)"
    );
    assert!(
        job(&text, "assemble").contains("compliance"),
        "assemble needs the compliance job, for final tags and candidates alike"
    );
    let assemble = job(&text, "assemble");
    assert!(
        assemble.contains("if: needs.prepare.outputs.mode == 'release'"),
        "attestations only for tag runs: a dry run must never verify as a release build"
    );
    assert!(
        assemble.contains("--complete --unsigned"),
        "assemble verifies the 12 unsigned files"
    );
}

#[test]
fn release_sign_is_started_only_by_release_runs_and_gated() {
    let text = workflow("release-sign.yml");
    let on = triggers(&text);
    assert!(on.contains("workflow_run:\n    workflows: [Release]\n    types: [completed]"));
    for other in ["push", "pull_request", "workflow_dispatch", "schedule"] {
        assert!(
            !on.contains(other),
            "release-sign.yml must not run on {other}"
        );
    }
    let code = code(&text).join("\n");
    assert!(
        code.contains("permissions: {}"),
        "default permissions must be empty"
    );
    let gate = job(&text, "gate");
    for condition in [
        "github.event.workflow_run.conclusion == 'success'",
        "github.event.workflow_run.event == 'push'",
        "github.event.workflow_run.path == '.github/workflows/release.yml'",
        "github.event.workflow_run.head_repository.full_name == github.repository",
    ] {
        assert!(gate.contains(condition), "gate must require {condition}");
    }
    for check in [
        "--require",
        "on-main",
        "release-absent",
        "refs/heads/main",
        "release-tag.sh ci-passed \"$GITHUB_REPOSITORY\" \"$sha\"",
    ] {
        assert!(gate.contains(check), "gate must run the {check} check");
    }
    assert!(
        !code.contains("rc-validated"),
        "release-sign.yml must not require a release candidate (ADR 0019)"
    );
    assert!(
        !gate.contains("${{ github.event.workflow_run.head_branch }}\"")
            && !gate
                .lines()
                .any(|l| l.contains("run:") && l.contains("${{")),
        "event values must reach scripts through env, not the script text"
    );

    let verify = job(&text, "verify");
    assert!(
        verify.contains("--complete --unsigned") && !verify.contains("--run"),
        "verify reads the files and never runs them"
    );
    for flag in [
        "--signer-workflow",
        "--source-ref \"refs/tags/$TAG\"",
        "--source-digest \"$SHA\"",
        "--deny-self-hosted-runners",
    ] {
        assert!(verify.contains(flag), "provenance check must use {flag}");
    }

    let sign = job(&text, "sign");
    assert!(sign.contains("needs: [gate, verify]"));
    assert!(
        sign.contains("name: release-checksums")
            && !sign.contains("release-assets-unsigned")
            && !sign.contains("run-id"),
        "the sign job receives only SHA256SUMS from this run"
    );
    assert!(
        !sign.contains("contents: write") && !sign.contains("id-token"),
        "sign job has read-only permissions"
    );

    // Digests and provenance are checked before the verifier extracts anything, and the
    // digest of SHA256SUMS is pinned for the sign and draft jobs.
    let pin = verify.find("id: pin").expect("verify pins the digests");
    let provenance = verify.find("gh attestation verify").unwrap();
    let extraction = verify.find("verify-release-assets.sh").unwrap();
    assert!(pin < provenance && provenance < extraction);
    assert!(verify.contains("sha256sum --check --strict"));
    assert!(sign.contains("$SUMS_SHA256") && sign.contains("needs.verify.outputs.sums_sha256"));

    let draft = job(&text, "draft");
    assert!(draft.contains("needs: [gate, verify, sign]"));
    assert!(!draft.contains("environment:") && !draft.contains("secrets."));
    assert!(
        !draft.contains("verify-release-assets.sh")
            && draft.contains("sha256sum --check --strict")
            && draft.contains("openssl dgst -sha256 -verify packaging/release-signing/")
            && draft.contains("\"$SUMS_SHA256\"")
            && draft.contains("\"$MANIFEST_SHA256\""),
        "the job with the write token checks the 14 files without extracting them"
    );
    assert!(
        !draft.lines().any(|l| l.starts_with("      GH_TOKEN:")),
        "the write token is passed only to the steps that call gh"
    );

    // Artifacts are data: no cache, nothing executed or sourced from the downloads.
    for forbidden in [
        "actions/cache",
        "rust-cache",
        "cache:",
        "bash dist/",
        " sh dist/",
        "./dist",
        "source dist",
        ". dist/",
        "chmod",
        "--run",
        "release-inputs/*.sh",
    ] {
        assert!(
            !code.contains(forbidden),
            "release-sign.yml must not contain `{forbidden}`"
        );
    }
    assert!(draft.contains("--draft") && draft.contains("--verify-tag"));
    assert!(
        !code.contains("--draft=false"),
        "release-sign.yml never publishes"
    );
    for name in ["gate", "verify", "sign", "draft"] {
        assert!(
            job(&text, name).contains("persist-credentials: false"),
            "{name}: no git credentials on disk"
        );
    }
}

#[test]
fn publication_stays_manual_confirmed_and_environment_gated() {
    let text = workflow("publish-release.yml");
    let on = triggers(&text);
    assert!(on.starts_with("  workflow_dispatch:"));
    for other in ["push", "pull_request", "workflow_run", "schedule"] {
        assert!(
            !on.contains(other),
            "publish-release.yml must not run on {other}"
        );
    }
    let code = code(&text).join("\n");
    assert!(code.contains("environment: release"));
    assert!(code.contains("[[ \"$CONFIRM\" == \"publish $TAG\" ]]"));
    assert!(code.contains("--complete"));
    assert!(
        code.contains("--source-ref \"refs/tags/$TAG\"")
            && code.contains("--source-digest \"$TARGET_SHA\"")
    );
    assert!(code.contains("release-tag.sh on-main"));
}

fn repo_file(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn codeowners_protect_the_release_security_files() {
    let text = repo_file(".github/CODEOWNERS");
    let owner = "@ZuhaibSohail163";
    let rules: Vec<(&str, Vec<&str>)> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut parts = l.split_whitespace();
            (parts.next().unwrap(), parts.collect())
        })
        .collect();
    for path in [
        "/.github/",
        "/.github/CODEOWNERS",
        "/scripts/",
        "/install.sh",
        "/install.ps1",
        "/packaging/",
        "/crates/jsonfmt-gui/Cargo.toml",
        "/Cargo.toml",
        "/Cargo.lock",
        "/deny.toml",
        "/crates/jsonfmt-core/tests/release_workflows.rs",
    ] {
        let rule = rules.iter().find(|(p, _)| *p == path);
        assert!(
            rule.is_some_and(|(_, owners)| owners == &vec![owner]),
            "CODEOWNERS must assign {path} to {owner}"
        );
    }
    // GitHub applies the last matching rule: nothing after the general rules may remove the
    // owner, so every rule must name the owner.
    for (path, owners) in &rules {
        assert!(
            owners.contains(&owner),
            "CODEOWNERS rule {path} lacks {owner}"
        );
    }
}

#[test]
fn required_ci_jobs_match_the_documented_required_checks() {
    let script = repo_file("scripts/release-tag.sh");
    let start = script.find("REQUIRED_CI_JOBS=(").expect("REQUIRED_CI_JOBS");
    let end = start + script[start..].find("\n)").unwrap();
    let mut in_script: Vec<&str> = script[start..end]
        .lines()
        .skip(1)
        .map(|l| l.trim().trim_matches('"'))
        .collect();
    let checklist = repo_file("docs/RELEASE_CHECKLIST.md");
    let gate0 = checklist
        .split("## Gate 0")
        .nth(1)
        .and_then(|s| s.split("stays optional").next())
        .expect("Gate 0 lists the required checks");
    let mut documented: Vec<&str> = gate0
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|c| *c != "main")
        .collect();
    in_script.sort_unstable();
    documented.sort_unstable();
    documented.retain(|c| *c != "coverage (informational)");
    assert_eq!(in_script, documented);
    assert_eq!(in_script.len(), 8);
}

#[test]
fn the_committed_release_key_file_is_a_public_key_only() {
    // .gitignore ignores *.pem except this one path, so it must never hold a private key.
    let pem = repo_file("packaging/release-signing/jsonfmt-release-signing.pub.pem");
    let pem = pem.replace('\r', "");
    assert!(pem.starts_with("-----BEGIN PUBLIC KEY-----\n"));
    assert!(pem.trim_end().ends_with("-----END PUBLIC KEY-----"));
    assert_eq!(pem.matches("-----BEGIN").count(), 1);
    assert!(!pem.contains("PRIVATE"));
    let ignore = repo_file(".gitignore");
    assert!(
        ignore.contains("\n*.pem\n"),
        "private keys (*.pem) stay ignored"
    );
    let exceptions: Vec<&str> = ignore
        .lines()
        .filter(|l| l.starts_with('!') && l.contains(".pem"))
        .collect();
    assert_eq!(
        exceptions,
        ["!/packaging/release-signing/jsonfmt-release-signing.pub.pem"]
    );
}

/// An archive or package listing is never piped into a consumer that can stop reading early
/// (`grep -q`, `head`): workflow steps that set `shell: bash` run with `pipefail`, so the
/// listing program then fails with "write error" although the entry was found (CI run
/// 48811747116, packages (x86_64-unknown-linux-gnu)). Write the listing to a file instead.
#[test]
fn no_workflow_pipes_an_archive_listing_into_an_early_exiting_consumer() {
    let listing = [
        "tar -t",
        "tar -xOf",
        "dpkg-deb -c",
        "unzip -l",
        "hdiutil imageinfo",
    ];
    let early = |stage: &str| {
        let words: Vec<&str> = stage.split_whitespace().collect();
        match words.first() {
            Some(&"head") => true,
            Some(&"grep") => words[1..].iter().any(|w| {
                (w.starts_with('-') && !w.starts_with("--") && w.contains(['q', 'm']))
                    || *w == "--quiet"
                    || w.starts_with("--max-count")
            }),
            _ => false,
        }
    };
    for name in ALL {
        for line in code(&workflow(name)) {
            let mut stages = line.split('|').map(str::trim);
            let Some(first) = stages.next() else { continue };
            if listing.iter().any(|l| first.contains(l)) && stages.any(&early) {
                panic!(
                    "{name}: an archive listing is piped into an early-exiting consumer: {line}"
                );
            }
        }
    }
}

/// Task 1126: the Linux binaries are built in an `ubuntu:22.04` container on an `ubuntu-24.04`
/// runner (GitHub retires the `ubuntu-22.04` runner on 2027-04-17) and must not need a glibc
/// newer than 2.35 (decision D3). The release and CI builds both enforce the floor, the checks
/// that need the runner itself stay in place, and no job is left on the retiring runner.
#[test]
fn linux_builds_keep_the_glibc_2_35_floor_in_an_ubuntu_22_04_container() {
    for name in ALL {
        assert!(
            !code(&workflow(name)).join("\n").contains("ubuntu-22.04"),
            "{name}: no job may run on the retiring ubuntu-22.04 runner"
        );
    }
    let release = workflow("release.yml");
    let ci = workflow("ci.yml");
    for (file, text, build, host) in [
        ("release.yml", &release, "build-linux", "linux-host-checks"),
        ("ci.yml", &ci, "packages-linux", "packages-linux-host"),
    ] {
        let job_text = job(text, build);
        assert!(
            job_text.contains("runs-on: ubuntu-24.04")
                && job_text.contains("container:\n      image: ubuntu:22.04"),
            "{file} {build}: builds in an ubuntu:22.04 container on ubuntu-24.04"
        );
        assert!(
            job_text.contains("scripts/check-glibc.sh 2.35 \"target/$TARGET/release/jsonfmt\" \"target/$TARGET/release/jsonfmt-gui\""),
            "{file} {build}: both binaries are checked against the glibc 2.35 floor"
        );
        assert!(
            job_text.contains("--target \"$TARGET\" --run --gui")
                && job_text.contains("GUI_LAUNCH_WRAPPER: xvfb-run -a"),
            "{file} {build}: release verifier with CLI smoke and GUI launch"
        );
        let host_text = job(text, host);
        assert!(
            host_text.contains("runs-on: ubuntu-24.04")
                && !host_text.contains("container:")
                && host_text.contains("scripts/test-deb-clean.sh")
                && host_text.contains("scripts/test-install-e2e.sh"),
            "{file} {host}: clean-container .deb test and install.sh end to end on the runner"
        );
    }
    let assemble = job(&release, "assemble");
    assert!(
        assemble.contains("needs: [prepare, build, build-linux, linux-host-checks, compliance]"),
        "the release assets are assembled only after every Linux check and the compliance suite passed"
    );
    let build = job(&release, "build-linux");
    for kept in [
        "formats deb",
        "jsonfmt-${VERSION}-${PLATFORM}.deb",
        "name: dist-x86_64-unknown-linux-gnu",
        "cargo test --workspace --locked --release --target \"$TARGET\"",
        "sudo apt-get install -y \"$deb\"",
    ] {
        assert!(
            build.contains(kept),
            "release.yml build-linux keeps: {kept}"
        );
    }
}

/// Task 1127: the required status checks (REQUIRED_CI_JOBS in release-tag.sh) must report on
/// every pull request and push. A job condition or a dependency on the path filter could skip
/// them, and a workflow-level `paths` filter would leave them pending; neither is allowed.
#[test]
fn required_ci_jobs_always_run() {
    let ci = workflow("ci.yml");
    let on = triggers(&ci);
    assert!(
        on.contains("  pull_request:\n") && on.contains("  push:\n    branches: [main]"),
        "CI runs on every pull request and every push to main"
    );
    assert!(
        !on.contains("paths"),
        "no workflow-level path filter: it would leave required checks pending"
    );
    for id in [
        "lint",
        "test",
        "headless",
        "release-scripts",
        "msrv",
        "supply-chain",
    ] {
        // Job-level keys only (4 spaces); step conditions such as `if: runner.os == …` are fine.
        let text = job(&ci, id);
        assert!(
            !text
                .lines()
                .any(|l| l.starts_with("    if:") || l.starts_with("    needs:")),
            "ci.yml {id}: a required job must run unconditionally"
        );
    }
    let cts = job(&ci, "jsonpath-cts");
    assert!(
        cts.contains(
            "if: github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'"
        ) && cts.contains("bash scripts/jsonpath-cts.sh"),
        "the pinned compliance suite runs weekly and by hand, never on pushes to main"
    );
    let script = repo_file("scripts/jsonpath-cts.sh");
    assert!(
        script.contains("CTS_REVISION=9c3681e0822c4ac3c806c5c9b07c3737bc7d82be")
            && script.contains(
                "CTS_SHA256=9041d15d892e65c6ded600581abed3c2fa988c3987e4dff91db90e5a2eede858"
            ),
        "the compliance suite is pinned by revision and SHA-256"
    );
    // Pre-release requirement: every Release run (tag or dry run) runs the same script, with no
    // condition and no way to continue on failure, and `assemble` waits for it.
    let release = workflow("release.yml");
    let gate = job(&release, "compliance");
    assert!(
        gate.contains("bash scripts/jsonpath-cts.sh")
            && !gate.contains("continue-on-error")
            && !gate.lines().any(|l| l.starts_with("    if:")),
        "release.yml runs the pinned compliance suite unconditionally"
    );
    assert!(
        job(&release, "assemble").contains("compliance]"),
        "no unsigned release set without a passing compliance suite"
    );
}

/// Task 1127: `CI result` waits for every other CI job, and `scripts/ci-result.sh` knows exactly
/// those jobs, so a job added later cannot be left out of the aggregate result (the script
/// reports a missing or unknown job as a failure).
#[test]
fn the_ci_result_covers_every_ci_job() {
    let ci = workflow("ci.yml");
    let ids: Vec<&str> = ci
        .lines()
        .skip_while(|l| *l != "jobs:")
        .filter_map(|l| l.strip_prefix("  ")?.strip_suffix(':'))
        .filter(|id| !id.starts_with([' ', '#']) && *id != "ci-ok")
        .collect();
    assert!(ids.len() >= 13, "ci.yml jobs found: {ids:?}");
    let aggregate = job(&ci, "ci-ok");
    assert!(
        aggregate.contains("if: always()"),
        "CI result runs after failures too"
    );
    let needs = aggregate
        .lines()
        .find_map(|l| l.strip_prefix("    needs: ["))
        .and_then(|l| l.strip_suffix(']'))
        .expect("ci-ok needs list");
    let mut needed: Vec<&str> = needs.split(", ").collect();
    let mut all = ids.clone();
    needed.sort_unstable();
    all.sort_unstable();
    assert_eq!(needed, all, "CI result needs every CI job");
    let script = repo_file("scripts/ci-result.sh");
    for id in &ids {
        assert!(
            aggregate.contains(&format!("{id}=${{{{ needs.{id}.result }}}}")),
            "CI result passes the result of {id}"
        );
        assert!(
            script
                .lines()
                .filter(|l| ["ALWAYS=(", "PACKAGING_JOBS=(", "ALL=("]
                    .iter()
                    .any(|p| l.starts_with(p)))
                .any(|l| l.split(['(', ')', ' ']).any(|w| w == *id)),
            "scripts/ci-result.sh lists {id}"
        );
    }
}
