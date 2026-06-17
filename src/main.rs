use anyhow::{anyhow, Result};
use clap::{Parser, ValueEnum};
use reqwest::blocking::Client;
use serde_json::json;
use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Mode {
    /// コードを簡潔に説明する
    Explain,
    /// バグ・危険箇所・仕様逸脱・保守性を指摘する
    Review,
    /// 改善後コードから unified diff patch を生成する
    Refactor,
    /// 正しさ・前提・不変条件・境界・停止性・反例を検討する
    Proof,
}

#[derive(Parser)]
struct Args {
    /// 実行モード
    mode: Mode,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;

    if input.trim().is_empty() {
        return Err(anyhow!("no input from stdin"));
    }

    let prompt = build_prompt(args.mode, &input);

    let base_url = env::var("VAI_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8080/v1/chat/completions".to_string());

    let model = env::var("VAI_MODEL").unwrap_or_else(|_| "local-model".to_string());

    let body = json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": "You are a careful coding assistant. Answer in Japanese unless code output is required."
            },
            {
                "role": "user",
                "content": prompt
            }
        ],
        "temperature": 0.2
    });

    let client = Client::new();
    let resp = client.post(base_url).json(&body).send()?;

    let status = resp.status();
    let text = resp.text()?;
    if !status.is_success() {
        return Err(anyhow!("server returned {}: {}", status, text.trim()));
    }

    let res: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| anyhow!("invalid JSON response ({}): {}", e, text.trim()))?;

    let content = res["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| anyhow!("invalid response: {}", res))?;

    let output = clean_output(args.mode, &input, content)?;
    let output = output.trim_end();
    // refactor で差分が無いときは空文字になる。余計な改行を出さず、
    // .vimrc 側の「変更なし」判定 (getfsize <= 0) を成立させる。
    if !output.is_empty() {
        println!("{output}");
    }

    Ok(())
}

fn build_prompt(mode: Mode, code: &str) -> String {
    let task = match mode {
        Mode::Explain => "次のコードを簡潔に説明してください。",
        Mode::Review => concat!(
            "次のコードをレビューしてください。",
            "\nバグ、危険な箇所、仕様とのズレ、保守上の問題を優先して指摘してください。",
            "\n指摘は具体的な箇所と理由を添えて、重要度の高い順に簡潔に書いてください。"
        ),
        Mode::Refactor => concat!(
            "次のコードをリファクタリングし、改善後のコード全体だけを出力してください。",
            "\n出力には、入力された範囲全体を置き換えるコードだけを含めてください。",
            "\n元コードのインデント(字下げ)はそのまま維持してください。",
            "\n説明文、作業指示、変更理由、Markdown、コードフェンス、diff は出力しないでください。",
            "\nコードとして意味のある既存コメントや、保守に必要な通常のコードコメントは残してかまいません。",
            "\nただし、AIの作業メモ、TODOではない作業指示、レビューコメント、応答文は含めないでください。"
        ),
        Mode::Proof => concat!(
            "次のコードや論理について、正しさを検討してください。",
            "\n前提条件、不変条件、境界条件、停止性、例外ケース、破綻する入力を中心に確認してください。",
            "\n証明できること、証明に足りない仮定、反例になり得るケースを分けて簡潔に書いてください。"
        ),
    };

    format!("{task}\n\n```text\n{code}\n```")
}

fn clean_output(mode: Mode, original: &str, content: &str) -> Result<String> {
    if mode != Mode::Refactor {
        return Ok(content.trim().to_string());
    }

    // refactor では生の content から処理する。content.trim() は先頭行の
    // インデント(字下げ)まで削ってしまい、元コードとの不要な差分を生む。
    let refactored = strip_markdown_fence(content);
    let refactored = strip_fence_lines(refactored);
    // 先頭・末尾の空行だけ取り除く。行頭インデントは保持する。
    let refactored = trim_blank_outer_lines(&refactored);
    make_patch(original, &refactored)
}

fn trim_blank_outer_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(first) = lines.iter().position(|line| !line.trim().is_empty()) else {
        return String::new();
    };
    let last = lines
        .iter()
        .rposition(|line| !line.trim().is_empty())
        .unwrap_or(first);
    lines[first..=last].join("\n")
}

fn strip_markdown_fence(text: &str) -> &str {
    let Some(start) = text.find("```") else {
        return text;
    };

    let rest = &text[start + 3..];
    let Some(first_newline) = rest.find('\n') else {
        return text;
    };

    let body = &rest[first_newline + 1..];
    let Some(end) = body.find("```") else {
        return text;
    };

    &body[..end]
}

fn strip_fence_lines(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();

    while lines
        .first()
        .is_some_and(|line| line.trim_start().starts_with("```"))
    {
        lines.remove(0);
    }

    while lines
        .last()
        .is_some_and(|line| line.trim_start().starts_with("```"))
    {
        lines.pop();
    }

    lines.join("\n")
}

fn make_patch(original: &str, refactored: &str) -> Result<String> {
    let dir = env::temp_dir();
    let pid = std::process::id();
    let original_path = unique_temp_path(&dir, pid, "old");
    let refactored_path = unique_temp_path(&dir, pid, "new");

    fs::write(&original_path, ensure_trailing_newline(original))?;
    fs::write(&refactored_path, ensure_trailing_newline(refactored))?;

    let output = Command::new("diff")
        .args(["-u", "--label", "old", "--label", "new"])
        .arg(&original_path)
        .arg(&refactored_path)
        .output()?;

    let _ = fs::remove_file(&original_path);
    let _ = fs::remove_file(&refactored_path);

    match output.status.code() {
        Some(0) | Some(1) => String::from_utf8(output.stdout)
            .map_err(|e| anyhow!("diff output was not valid UTF-8: {}", e)),
        _ => Err(anyhow!(
            "diff failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

fn unique_temp_path(dir: &std::path::Path, pid: u32, suffix: &str) -> PathBuf {
    dir.join(format!("vai-refactor-{}-{}", pid, suffix))
}

fn ensure_trailing_newline(text: &str) -> String {
    if text.ends_with('\n') {
        text.to_string()
    } else {
        format!("{text}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::{strip_fence_lines, strip_markdown_fence, trim_blank_outer_lines};

    #[test]
    fn trims_outer_blank_lines_but_keeps_indentation() {
        let text = "\n\n    foo();\n    bar();\n\n";
        assert_eq!(trim_blank_outer_lines(text), "    foo();\n    bar();");
    }

    #[test]
    fn trim_blank_outer_lines_handles_all_blank() {
        assert_eq!(trim_blank_outer_lines("\n  \n"), "");
    }

    #[test]
    fn strips_language_tagged_code_fence() {
        let text = "```python\nprint('hello')\n```";
        assert_eq!(strip_markdown_fence(text).trim(), "print('hello')");
    }

    #[test]
    fn strips_prefaced_code_fence() {
        let text = "修正版です:\n```c\nint main(void) { return 0; }\n```";
        assert_eq!(
            strip_markdown_fence(text).trim(),
            "int main(void) { return 0; }"
        );
    }

    #[test]
    fn strips_remaining_fence_lines() {
        let text = "  ```pascal\nbegin\nend.\n```";
        assert_eq!(strip_fence_lines(text), "begin\nend.");
    }
}
