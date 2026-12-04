//! `plinth-cli` 端到端集成测试：工作区读写、乐观锁冲突、归属追踪与 Agent Hook。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use plinth_config::Json;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_plinth-cli")
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plinth-cli-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_cli(
    workspace: &Path,
    lock_dir: &Path,
    args: &[&str],
    stdin_text: Option<&str>,
    envs: &[(&str, &str)],
) -> Output {
    let mut cmd = Command::new(bin());
    cmd.arg("--workspace")
        .arg(workspace)
        .args(args)
        .env("PLINTH_LOCK_DIR", lock_dir)
        .env_remove("CLAUDECODE")
        .env_remove("ANTHROPIC_MODEL")
        .env_remove("CODEX_MODEL")
        .env_remove("CODEX_SANDBOX")
        .env_remove("CODEX_THREAD_ID")
        .env_remove("CURSOR_AGENT")
        .env_remove("CURSOR_TRACE_ID")
        .env_remove("PLINTH_AGENT")
        .env_remove("PLINTH_MODEL")
        .env_remove("PLINTH_VENDOR");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    if stdin_text.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = cmd.spawn().unwrap();
    if let Some(input) = stdin_text {
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

#[test]
fn invalid_write_source_preserves_the_file_in_both_modes() {
    let ws = temp_dir("invalid-source");
    let note = ws.join("note.md");
    let original = b"Before\r\n";
    std::fs::write(&note, original).unwrap();
    for dry_run in [false, true] {
        let mut args = ["write", "note.md", "--text", "After", "--source", "invalid"].to_vec();
        if dry_run {
            args.push("--dry-run");
        }
        let result = run_cli(&ws, &ws.join("locks"), &args, None, &[]);
        assert_eq!(result.status.code(), Some(2));
        assert_eq!(std::fs::read(&note).unwrap(), original);
        assert!(!ws.join("locks").exists());
    }
    let _ = std::fs::remove_dir_all(ws);
}

#[test]
fn attribution_failure_reports_the_already_written_revision() {
    let ws = temp_dir("sidecar-failure");
    let path = ws.join("note.md");
    std::fs::write(&path, "before\n").unwrap();
    std::fs::create_dir(ws.join(".plinth")).unwrap();
    std::fs::write(
        ws.join(".plinth/attribution"),
        "blocks the metadata directory",
    )
    .unwrap();
    let updated = "after\n";
    let output = run_cli(
        &ws,
        &ws.join("locks"),
        &["write", "note.md", "--text", updated, "--source", "ai"],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), updated);
    let stderr = String::from_utf8(output.stderr).unwrap();
    let new_rev = plinth_core::attribution::AttributionMap::fingerprint(updated);
    assert!(
        stderr.contains(&format!("文件 note.md 已写入（rev:{new_rev}）")),
        "{stderr}"
    );
    let _ = std::fs::remove_dir_all(ws);
}

#[test]
fn init_ls_outline_read_and_write_with_expect_rev_conflict() {
    let ws = temp_dir("core");
    let locks = ws.join("_locks");
    std::fs::create_dir_all(ws.join("notes")).unwrap();
    std::fs::write(
        ws.join("notes/plan.md"),
        "# Plan\n\n```md\n# Not a heading\n```\n\n## Goals\n\nLine one.\n",
    )
    .unwrap();

    let init = run_cli(&ws, &locks, &["init", "--json"], None, &[]);
    assert!(init.status.success());
    assert!(ws.join(".plinth/.gitignore").is_file());

    let ls = run_cli(&ws, &locks, &["ls", "--json"], None, &[]);
    assert!(ls.status.success());
    let ls_json = Json::parse(std::str::from_utf8(&ls.stdout).unwrap()).unwrap();
    let files = ls_json
        .as_object()
        .unwrap()
        .get("files")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0].as_object().unwrap().get("file").unwrap().as_str(),
        Some("notes/plan.md")
    );

    let outline = run_cli(
        &ws,
        &locks,
        &["outline", "--json", "notes/plan.md"],
        None,
        &[],
    );
    assert!(outline.status.success());
    let outline_json = Json::parse(std::str::from_utf8(&outline.stdout).unwrap()).unwrap();
    let obj = outline_json.as_object().unwrap();
    let rev = obj.get("rev").unwrap().as_str().unwrap().to_owned();
    let headings = obj.get("headings").unwrap().as_array().unwrap();
    assert_eq!(headings.len(), 2);
    assert_eq!(
        headings[1]
            .as_object()
            .unwrap()
            .get("text")
            .unwrap()
            .as_str(),
        Some("Goals")
    );

    // dry-run 不改磁盘内容。
    let dry = run_cli(
        &ws,
        &locks,
        &[
            "write",
            "notes/plan.md",
            "--text",
            "# Plan\n\nUpdated.\n",
            "--dry-run",
        ],
        None,
        &[],
    );
    assert!(dry.status.success());
    assert!(
        std::fs::read_to_string(ws.join("notes/plan.md"))
            .unwrap()
            .contains("Line one.")
    );

    // 版本不匹配应返回退出码 4。
    let conflict = run_cli(
        &ws,
        &locks,
        &[
            "write",
            "notes/plan.md",
            "--text",
            "nope",
            "--expect-rev",
            "0000000000000000",
        ],
        None,
        &[],
    );
    assert_eq!(conflict.status.code(), Some(4));

    // 版本匹配 + AI 写入应生成归属 sidecar。
    let write_ai = run_cli(
        &ws,
        &locks,
        &[
            "write",
            "notes/plan.md",
            "--text",
            "# Plan\n\n## Goals\n\nLine one.\n\nAI drafted paragraph.\n",
            "--expect-rev",
            &rev,
            "--source",
            "ai",
            "--agent",
            "claude-code",
            "--model",
            "claude-sonnet-4-5",
            "--json",
        ],
        None,
        &[],
    );
    assert!(write_ai.status.success());

    let status = run_cli(
        &ws,
        &locks,
        &["attr", "status", "--json", "notes/plan.md"],
        None,
        &[],
    );
    assert!(status.status.success());
    let status_json = Json::parse(std::str::from_utf8(&status.stdout).unwrap()).unwrap();
    let spans = status_json
        .as_object()
        .unwrap()
        .get("spans")
        .unwrap()
        .as_array()
        .unwrap();
    assert!(!spans.is_empty());
    let contrib = spans[0]
        .as_object()
        .unwrap()
        .get("contributor")
        .unwrap()
        .as_object()
        .unwrap();
    assert_eq!(
        contrib.get("agent").and_then(Json::as_str),
        Some("claude-code")
    );
    assert_eq!(
        contrib.get("vendor").and_then(Json::as_str),
        Some("anthropic")
    );

    // clear --all 应清空归属记录。
    let cleared = run_cli(
        &ws,
        &locks,
        &["attr", "clear", "notes/plan.md", "--all"],
        None,
        &[],
    );
    assert!(cleared.status.success());
    let status_after = run_cli(
        &ws,
        &locks,
        &["attr", "status", "--json", "notes/plan.md"],
        None,
        &[],
    );
    let after_json = Json::parse(std::str::from_utf8(&status_after.stdout).unwrap()).unwrap();
    assert!(
        after_json
            .as_object()
            .unwrap()
            .get("spans")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );

    let _ = std::fs::remove_dir_all(&ws);
}

#[test]
fn claude_hook_and_env_sniffing_track_external_edits() {
    let ws = temp_dir("hook");
    let locks = ws.join("_locks");
    let target = ws.join("draft.md");
    std::fs::write(&target, "Human intro.\n").unwrap();

    // 1. PreToolUse 记录基线。
    let pre_payload = format!(
        r#"{{"hook_event_name":"PreToolUse","session_id":"sess-42","model":"claude-sonnet-4-5","tool_input":{{"file_path":"{}"}}}}"#,
        target.display().to_string().replace('\\', "\\\\")
    );
    let pre = run_cli(
        &ws,
        &locks,
        &["attr", "hook", "--harness", "claude"],
        Some(&pre_payload),
        &[("CLAUDECODE", "1")],
    );
    assert!(pre.status.success());

    // 2. 模拟外部 Agent 直接用内置 Edit 工具写磁盘文件。
    std::fs::write(&target, "Human intro.\n\nGenerated by Claude directly.\n").unwrap();

    // 3. PostToolUse 自动计算 diff 并记录 AI 归属。
    let post_payload = format!(
        r#"{{"hook_event_name":"PostToolUse","session_id":"sess-42","model":"claude-sonnet-4-5","tool_input":{{"file_path":"{}"}}}}"#,
        target.display().to_string().replace('\\', "\\\\")
    );
    let post = run_cli(
        &ws,
        &locks,
        &["attr", "hook", "--harness", "claude", "--json"],
        Some(&post_payload),
        &[("CLAUDECODE", "1")],
    );
    assert!(post.status.success());

    let status = run_cli(
        &ws,
        &locks,
        &["attr", "status", "--json", "draft.md"],
        None,
        &[],
    );
    assert!(status.status.success());
    let status_json = Json::parse(std::str::from_utf8(&status.stdout).unwrap()).unwrap();
    let root = status_json.as_object().unwrap();
    let spans = root.get("spans").unwrap().as_array().unwrap();
    assert_eq!(spans.len(), 1);
    let contrib = spans[0]
        .as_object()
        .unwrap()
        .get("contributor")
        .unwrap()
        .as_object()
        .unwrap();
    assert_eq!(
        contrib.get("agent").and_then(Json::as_str),
        Some("claude-code")
    );
    assert_eq!(
        contrib.get("model").and_then(Json::as_str),
        Some("claude-sonnet-4-5")
    );
    assert_eq!(
        contrib.get("vendor").and_then(Json::as_str),
        Some("anthropic")
    );

    // 4. 在未显式传 --source 时，若检测到 CLAUDECODE=1 也自动记录归属。
    let auto_write = run_cli(
        &ws,
        &locks,
        &["write", "env-note.md", "--text", "Auto detected AI text.\n"],
        None,
        &[("CLAUDECODE", "1"), ("ANTHROPIC_MODEL", "claude-opus-4-5")],
    );
    assert!(auto_write.status.success());
    let env_status = run_cli(
        &ws,
        &locks,
        &["attr", "status", "--json", "env-note.md"],
        None,
        &[],
    );
    let env_json = Json::parse(std::str::from_utf8(&env_status.stdout).unwrap()).unwrap();
    assert_eq!(
        env_json
            .as_object()
            .unwrap()
            .get("spans")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // 5. guide 输出 SKILL.md。
    let guide = run_cli(&ws, &locks, &["guide"], None, &[]);
    assert!(guide.status.success());
    assert!(
        std::str::from_utf8(&guide.stdout)
            .unwrap()
            .contains("name: plinth")
    );

    let _ = std::fs::remove_dir_all(&ws);
}

#[test]
fn theme_init_and_check_report_json_and_errors() {
    let root = temp_dir("theme");
    let directory = root.join("reader.test");
    let path = directory.to_str().unwrap();
    let cli = |args: &[&str]| Command::new(bin()).args(args).output().unwrap();

    let init = [
        "theme",
        "init",
        path,
        "--id",
        "reader.test",
        "--name",
        "Reading",
        "--scheme",
        "auto",
        "--json",
    ];
    assert!(cli(&init).status.success());
    assert!(
        !cli(&init).status.success(),
        "must preserve the original manifest"
    );
    let check = ["theme", "check", path, "--json"];
    let output = cli(&check);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(output.status.success(), "{json}");
    assert!(json["errors"].as_array().unwrap().is_empty());
    assert_eq!(json["contrast_ratios"].as_array().unwrap().len(), 60);

    let manifest = directory.join("theme.toml");
    let source = std::fs::read_to_string(&manifest).unwrap();
    for (updated, expected) in [
        (source.replace("#252725", "#faf9f6"), "text/editor_bg"),
        (source.replace("schema_version", "unknown"), "unknown"),
        (
            format!("{source}\n[[fonts]]\nfamily = 'Body'\nsrc = '../escape.ttf'\n"),
            "fonts.src",
        ),
    ] {
        std::fs::write(&manifest, updated).unwrap();
        let output = cli(&check);
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(json["errors"].to_string().contains(expected), "{json}");
    }
    std::fs::remove_dir_all(root).unwrap();
}
