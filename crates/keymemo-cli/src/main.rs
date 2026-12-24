use anyhow::{bail, Context, Result};
use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};
use keymemo_core::{
    init_vault_with_device, inspect_vault_state, list_day_keys_in_dir, local_day_key, Exporter,
    KdfParams, KeyMemoConfig, KeyMemoPaths, VaultInitState, VaultReader,
};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "keymemo",
    version,
    about = "KeyMemo 加密本地文字档案命令行工具（支持个人回顾、CLI 导出与只读 MCP AI 接入）"
)]
struct Cli {
    /// 指定 vault 目录（默认使用本机应用数据目录）
    #[arg(long, global = true)]
    vault: Option<PathBuf>,

    /// 从 stdin 第一行读取主密码（适用于已授权的脚本或 AI 管道调用）
    #[arg(long, global = true)]
    password_stdin: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 初始化新的加密档案库（设置主密码）
    Init,
    /// 修改主密码（毫秒重包裹主密钥，不重加密历史数据）
    Passwd,
    /// 查看档案库状态（无需输入密码）
    Status,
    /// 列出所有已记录日期
    Days,
    /// 查看指定日期（默认今天）的记录
    Show {
        /// 日期 YYYY-MM-DD（默认今天）
        day: Option<String>,
        /// 同时展示编辑前的原始敲击序列
        #[arg(long)]
        raw: bool,
    },
    /// 全文搜索历史记录
    Search {
        /// 搜索关键词
        query: String,
        /// 按应用名过滤
        #[arg(long)]
        app: Option<String>,
        /// 最多返回条数
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// 输出 JSONL 格式（方便 AI 消费）
        #[arg(long)]
        jsonl: bool,
    },
    /// 导出指定日期（或全部日期）为 Markdown 或 JSONL
    Export {
        /// 日期 YYYY-MM-DD（不传则导出全部日期）
        #[arg(long)]
        day: Option<String>,
        #[arg(long, value_enum, default_value_t = ExportFormat::Markdown)]
        format: ExportFormat,
        #[arg(long)]
        raw: bool,
    },
    /// 查看统计概览
    Stats,
    /// 启动只读 stdio MCP Server，供 Claude / Cursor 等兼容 MCP 的 AI 工具检索本机档案
    Mcp {
        /// 从指定环境变量读取主密码（默认检查 KEYMEMO_PASSPHRASE）
        #[arg(long, default_value = "KEYMEMO_PASSPHRASE")]
        password_env: String,
    },
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum ExportFormat {
    Markdown,
    Jsonl,
}

fn load_config_and_vault(cli_vault: Option<PathBuf>) -> (KeyMemoConfig, PathBuf) {
    let cfg = KeyMemoConfig::load_or_default(&KeyMemoPaths::config_file());
    let vault_dir = cli_vault.unwrap_or_else(|| KeyMemoPaths::resolve_vault_dir(&cfg));
    (cfg, vault_dir)
}

fn prompt_passphrase(prompt: &str, from_stdin: bool) -> Result<Zeroizing<String>> {
    if from_stdin {
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .context("读取标准输入密码失败")?;
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]).to_string();
        return Ok(Zeroizing::new(trimmed));
    }
    let pw = rpassword::prompt_password(prompt).context("读取终端密码失败")?;
    Ok(Zeroizing::new(pw))
}

fn unlock_reader(vault_dir: &PathBuf, device_id: &str, from_stdin: bool) -> Result<VaultReader> {
    let pw = prompt_passphrase("请输入 KeyMemo 主密码: ", from_stdin)?;
    VaultReader::unlock_with_device(vault_dir, &pw, device_id).map_err(Into::into)
}

fn run_mcp_server(
    vault_dir: &PathBuf,
    device_id: &str,
    from_stdin: bool,
    password_env: &str,
) -> Result<()> {
    let passphrase = if from_stdin {
        prompt_passphrase("", true)?
    } else if let Ok(val) = std::env::var(password_env) {
        if val.is_empty() {
            bail!("环境变量 {password_env} 为空，请提供主密码或使用 --password-stdin");
        }
        Zeroizing::new(val)
    } else {
        prompt_passphrase("请输入 KeyMemo 主密码以启动只读 MCP 服务: ", false)?
    };

    let reader = VaultReader::unlock_with_device(vault_dir, &passphrase, device_id)
        .context("解锁 KeyMemo Vault 失败，无法启动 MCP 服务")?;
    drop(passphrase);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                writeln!(out, "{err_resp}")?;
                out.flush()?;
                continue;
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        // JSON-RPC notifications (no `id`) receive no response.
        let Some(req_id) = id else {
            continue;
        };

        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "keymemo",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }),
            "ping" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {}
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "tools": [
                        {
                            "name": "list_days",
                            "description": "只读列出 KeyMemo 本地加密档案中所有已记录日期、条数、字数及涉及应用。",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "limit": { "type": "integer", "minimum": 1, "maximum": 365, "description": "最多返回最近天数，默认 60" }
                                }
                            }
                        },
                        {
                            "name": "read_day",
                            "description": "只读获取指定日期（YYYY-MM-DD，默认今天）的全部输入记录，可选择 markdown 或 jsonl 格式。",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "day_key": { "type": "string", "description": "日期 YYYY-MM-DD，不传则默认今天" },
                                    "format": { "type": "string", "enum": ["markdown", "jsonl"], "description": "输出格式，默认 markdown" },
                                    "include_raw": { "type": "boolean", "description": "是否包含编辑前的原始敲击序列，默认 false" }
                                }
                            }
                        },
                        {
                            "name": "search_entries",
                            "description": "只读跨日期全文检索 KeyMemo 历史文字记录，支持按应用名过滤。",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "query": { "type": "string", "description": "搜索关键词（可为空以配合 app 过滤）" },
                                    "app": { "type": "string", "description": "按应用名模糊过滤（可选）" },
                                    "limit": { "type": "integer", "minimum": 1, "maximum": 500, "description": "最多返回条数，默认 50" },
                                    "format": { "type": "string", "enum": ["jsonl", "text"], "description": "输出格式，默认 jsonl" }
                                },
                                "required": ["query"]
                            }
                        },
                        {
                            "name": "stats",
                            "description": "只读获取 KeyMemo 档案库的总体统计信息（总天数、总条数、总字数、最近日期）。",
                            "inputSchema": {
                                "type": "object",
                                "properties": {}
                            }
                        }
                    ]
                }
            }),
            "tools/call" => {
                let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match dispatch_mcp_tool(&reader, tool_name, &args) {
                    Ok(text) => json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }
                    }),
                    Err(e) => json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{ "type": "text", "text": format!("错误: {e}") }],
                            "isError": true
                        }
                    }),
                }
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {method}")
                }
            }),
        };

        writeln!(out, "{resp}")?;
        out.flush()?;
    }

    Ok(())
}

fn dispatch_mcp_tool(reader: &VaultReader, name: &str, args: &Value) -> Result<String> {
    match name {
        "list_days" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(1, 365) as usize)
                .unwrap_or(60);
            let mut summaries = reader.day_summaries()?;
            summaries.truncate(limit);
            Ok(serde_json::to_string_pretty(&summaries)?)
        }
        "read_day" => {
            let day_key = args
                .get("day_key")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| local_day_key(Utc::now()));
            let format = args
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("markdown");
            let include_raw = args
                .get("include_raw")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let entries = reader.read_day(&day_key)?;
            Ok(match format {
                "jsonl" => Exporter::to_jsonl(&entries),
                _ => Exporter::to_markdown(&day_key, &entries, include_raw),
            })
        }
        "search_entries" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let app = args.get("app").and_then(Value::as_str);
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(1, 500) as usize)
                .unwrap_or(50);
            let format = args
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("jsonl");
            let entries = reader.search(query, app, limit)?;
            if format == "text" {
                let mut out = String::new();
                for e in entries {
                    out.push_str(&format!(
                        "{} {} [{}] {}\n",
                        e.day_key,
                        e.local_time_hms(),
                        e.app_name,
                        e.edited_text
                    ));
                }
                Ok(out)
            } else {
                Ok(Exporter::to_jsonl(&entries))
            }
        }
        "stats" => {
            let summaries = reader.day_summaries()?;
            let total_entries: usize = summaries.iter().map(|s| s.entry_count).sum();
            let total_chars: usize = summaries.iter().map(|s| s.char_count).sum();
            let latest_day = summaries.first().map(|s| s.day_key.clone());
            Ok(serde_json::to_string_pretty(&json!({
                "vaultDir": reader.vault_dir().display().to_string(),
                "totalDays": summaries.len(),
                "totalEntries": total_entries,
                "totalChars": total_chars,
                "latestDay": latest_day
            }))?)
        }
        other => bail!("未知只读工具: {other}"),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (cfg, vault_dir) = load_config_and_vault(cli.vault);

    match cli.command {
        Commands::Status => {
            let state = inspect_vault_state(&vault_dir);
            let days = list_day_keys_in_dir(&vault_dir);
            println!("Vault 路径: {}", vault_dir.display());
            println!("设备分片ID: {}", cfg.device_id);
            println!("初始化状态: {:?}", state);
            println!("已记录天数: {}", days.len());
            if let Some(latest) = days.first() {
                println!("最近一天:   {latest}");
            }
        }
        Commands::Init => {
            if inspect_vault_state(&vault_dir) != VaultInitState::Uninitialized {
                bail!(
                    "Vault 目录已初始化或存在未关联的密文文件: {}",
                    vault_dir.display()
                );
            }
            let pw1 = prompt_passphrase("设置主密码（非空即可）: ", cli.password_stdin)?;
            if !cli.password_stdin {
                let pw2 = prompt_passphrase("再次确认主密码: ", false)?;
                if *pw1 != *pw2 {
                    bail!("两次输入的密码不一致");
                }
            }
            let _ = init_vault_with_device(&vault_dir, &pw1, &cfg.device_id, KdfParams::default())?;
            println!("Vault 初始化完成: {}", vault_dir.display());
            println!("换电脑只需同步此目录并输入主密码，无需额外密钥文件。");
        }
        Commands::Passwd => {
            if cli.password_stdin {
                bail!("passwd 命令请交互式运行");
            }
            let old_pw = prompt_passphrase("请输入当前主密码: ", false)?;
            let new_pw1 = prompt_passphrase("请输入新主密码（非空即可）: ", false)?;
            let new_pw2 = prompt_passphrase("再次确认新主密码: ", false)?;
            if *new_pw1 != *new_pw2 {
                bail!("两次输入的新密码不一致");
            }
            VaultReader::change_passphrase(&vault_dir, &old_pw, &new_pw1)?;
            println!("主密码已更新（历史密文保持兼容，无需重新加密）。");
        }
        Commands::Days => {
            let reader = unlock_reader(&vault_dir, &cfg.device_id, cli.password_stdin)?;
            let summaries = reader.day_summaries()?;
            if summaries.is_empty() {
                println!("暂无记录。");
                return Ok(());
            }
            for s in summaries {
                println!(
                    "{}  {:>4} 条  {:>6} 字  [{}]",
                    s.day_key,
                    s.entry_count,
                    s.char_count,
                    s.apps.join(", ")
                );
            }
        }
        Commands::Show { day, raw } => {
            let day_key = day.unwrap_or_else(|| local_day_key(Utc::now()));
            let reader = unlock_reader(&vault_dir, &cfg.device_id, cli.password_stdin)?;
            let entries = reader.read_day(&day_key)?;
            print!("{}", Exporter::to_markdown(&day_key, &entries, raw));
        }
        Commands::Search {
            query,
            app,
            limit,
            jsonl,
        } => {
            let reader = unlock_reader(&vault_dir, &cfg.device_id, cli.password_stdin)?;
            let entries = reader.search(&query, app.as_deref(), limit)?;
            if jsonl {
                print!("{}", Exporter::to_jsonl(&entries));
            } else if entries.is_empty() {
                println!("未找到匹配记录。");
            } else {
                for e in entries {
                    let ctx = match e.window_title.as_deref().map(str::trim) {
                        Some(t) if !t.is_empty() && !t.eq_ignore_ascii_case(&e.app_name) => {
                            format!("{} · {}", e.app_name, t)
                        }
                        _ => e.app_name.clone(),
                    };
                    println!(
                        "{} {} [{}] {}",
                        e.day_key,
                        e.local_time_hms(),
                        ctx,
                        e.edited_text
                    );
                }
            }
        }
        Commands::Export { day, format, raw } => {
            let reader = unlock_reader(&vault_dir, &cfg.device_id, cli.password_stdin)?;
            let days = match day {
                Some(d) => vec![d],
                None => {
                    let mut all = reader.list_day_keys();
                    all.reverse();
                    all
                }
            };
            for d in days {
                let entries = reader.read_day(&d)?;
                match format {
                    ExportFormat::Markdown => {
                        print!("{}", Exporter::to_markdown(&d, &entries, raw));
                        println!();
                    }
                    ExportFormat::Jsonl => {
                        print!("{}", Exporter::to_jsonl(&entries));
                    }
                }
            }
        }
        Commands::Stats => {
            let reader = unlock_reader(&vault_dir, &cfg.device_id, cli.password_stdin)?;
            let summaries = reader.day_summaries()?;
            let total_entries: usize = summaries.iter().map(|s| s.entry_count).sum();
            let total_chars: usize = summaries.iter().map(|s| s.char_count).sum();
            println!("Vault 路径: {}", vault_dir.display());
            println!("总天数:     {}", summaries.len());
            println!("总条数:     {}", total_entries);
            println!("总字数:     {}", total_chars);
        }
        Commands::Mcp { password_env } => {
            run_mcp_server(&vault_dir, &cfg.device_id, cli.password_stdin, &password_env)?;
        }
    }
    Ok(())
}
