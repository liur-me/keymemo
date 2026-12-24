use anyhow::{bail, Context, Result};
use chrono::{Local, Utc};
use clap::{Parser, Subcommand, ValueEnum};
use keymemo_core::{
    build_period_sources, compute_pending_digests, init_vault_with_device, inspect_vault_state,
    list_day_keys_in_dir, local_day_key, DigestPeriod, DigestRecord, Exporter, KdfParams,
    KeyMemoConfig, KeyMemoPaths, PendingDigestReason, VaultInitState, VaultReader, VaultWriter,
};
use std::fs;
use std::io::{self, BufRead, Read};
use std::path::PathBuf;
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "keymemo",
    version,
    about = "KeyMemo 本地加密文字档案命令行工具（支持检索、导出与日/周/月/年整理驱动）"
)]
struct Cli {
    /// 指定 vault 目录（默认使用本机应用数据目录）
    #[arg(long, global = true)]
    vault: Option<PathBuf>,

    /// 从 stdin 第一行读取主密码（适用于脚本或外部 AI 管道调用）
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
    /// 管理日 / 周 / 月 / 年整理手记（供外部 AI 或脚本读取素材并加密写回）
    Digest {
        #[command(subcommand)]
        action: DigestCommands,
    },
}

#[derive(Subcommand)]
enum DigestCommands {
    /// 列出缺失或已过时的待整理周期（默认按 day -> week -> month -> year 排序，跳过未结束周期）
    Pending {
        /// 仅筛选指定周期：day / week / month / year
        #[arg(long, value_enum)]
        period: Option<CliDigestPeriod>,
        /// 包含当前尚未结束的周期（例如今天、本周、本月、今年）
        #[arg(long)]
        include_current: bool,
        /// 输出 JSON（方便外部 AI / 脚本解析）
        #[arg(long)]
        json: bool,
    },
    /// 导出指定周期的整理素材（自动按金字塔汇总下层整理，缺失时回退原始记录）
    Sources {
        /// 周期类型：day / week / month / year
        #[arg(value_enum)]
        period: CliDigestPeriod,
        /// 周期标识：YYYY-MM-DD / YYYY-Www / YYYY-MM / YYYY（省略则默认当前周期）
        period_key: Option<String>,
        /// 回退原始记录时包含编辑前的原始敲击序列
        #[arg(long)]
        raw: bool,
        /// 输出包含元信息的 JSON
        #[arg(long)]
        json: bool,
    },
    /// 加密保存一篇整理手记（仅需公钥，无需主密码；默认从 stdin 读取 Markdown 正文）
    Save {
        /// 周期类型：day / week / month / year
        #[arg(value_enum)]
        period: CliDigestPeriod,
        /// 周期标识：YYYY-MM-DD / YYYY-Www / YYYY-MM / YYYY
        period_key: String,
        /// 可选标题
        #[arg(long, default_value = "")]
        title: String,
        /// 可选逗号分隔标签（如 "架构,复盘"）
        #[arg(long, default_value = "")]
        tags: String,
        /// 可选生成来源标识（如 "ai", "script"）
        #[arg(long)]
        generator: Option<String>,
        /// 直接传入 Markdown 正文（否则从 --file 或 stdin 读取）
        #[arg(long)]
        content: Option<String>,
        /// 从指定 Markdown 文件读取正文
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// 列出已保存的整理手记
    List {
        /// 仅筛选指定周期：day / week / month / year
        #[arg(long, value_enum)]
        period: Option<CliDigestPeriod>,
        /// 输出 JSON
        #[arg(long)]
        json: bool,
    },
    /// 查看指定周期的整理手记正文
    Show {
        /// 周期类型：day / week / month / year
        #[arg(value_enum)]
        period: CliDigestPeriod,
        /// 周期标识：YYYY-MM-DD / YYYY-Www / YYYY-MM / YYYY
        period_key: String,
        /// 输出 JSON
        #[arg(long)]
        json: bool,
    },
    /// 逻辑删除指定周期的整理手记（写入加密 Tombstone）
    Delete {
        /// 周期类型：day / week / month / year
        #[arg(value_enum)]
        period: CliDigestPeriod,
        /// 周期标识：YYYY-MM-DD / YYYY-Www / YYYY-MM / YYYY
        period_key: String,
    },
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum CliDigestPeriod {
    Day,
    Week,
    Month,
    Year,
}

impl From<CliDigestPeriod> for DigestPeriod {
    fn from(value: CliDigestPeriod) -> Self {
        match value {
            CliDigestPeriod::Day => DigestPeriod::Day,
            CliDigestPeriod::Week => DigestPeriod::Week,
            CliDigestPeriod::Month => DigestPeriod::Month,
            CliDigestPeriod::Year => DigestPeriod::Year,
        }
    }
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
    let pw = if from_stdin {
        prompt_passphrase("", true)?
    } else if let Ok(val) = std::env::var("KEYMEMO_PASSPHRASE") {
        if val.is_empty() {
            prompt_passphrase("请输入 KeyMemo 主密码: ", false)?
        } else {
            Zeroizing::new(val)
        }
    } else {
        prompt_passphrase("请输入 KeyMemo 主密码: ", false)?
    };
    VaultReader::unlock_with_device(vault_dir, &pw, device_id).map_err(Into::into)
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
            let digests = reader.list_digests(None)?;
            let total_entries: usize = summaries.iter().map(|s| s.entry_count).sum();
            let total_chars: usize = summaries.iter().map(|s| s.char_count).sum();
            println!("Vault 路径: {}", vault_dir.display());
            println!("总天数:     {}", summaries.len());
            println!("总条数:     {}", total_entries);
            println!("总字数:     {}", total_chars);
            println!("整理手记:   {} 篇", digests.len());
        }
        Commands::Digest { action } => {
            handle_digest_command(&vault_dir, &cfg.device_id, cli.password_stdin, action)?;
        }
    }
    Ok(())
}

fn handle_digest_command(
    vault_dir: &PathBuf,
    device_id: &str,
    from_stdin: bool,
    action: DigestCommands,
) -> Result<()> {
    match action {
        DigestCommands::Pending {
            period,
            include_current,
            json: as_json,
        } => {
            let reader = unlock_reader(vault_dir, device_id, from_stdin)?;
            let days = reader.load_all_days()?;
            let digests = reader.load_all_digests()?;
            let today = Local::now().date_naive();
            let items = compute_pending_digests(
                &days,
                &digests,
                period.map(Into::into),
                include_current,
                today,
            );
            if as_json {
                println!("{}", serde_json::to_string_pretty(&items)?);
            } else if items.is_empty() {
                println!("所有已结束周期都已整理完毕。");
            } else {
                for item in items {
                    let reason = match item.reason {
                        PendingDigestReason::Missing => "missing",
                        PendingDigestReason::Stale => "stale  ",
                    };
                    println!(
                        "{:<5}  {:<10}  {}  ({} 条源记录)",
                        item.period.as_str(),
                        item.period_key,
                        reason,
                        item.source_entry_count
                    );
                }
            }
        }
        DigestCommands::Sources {
            period,
            period_key,
            raw,
            json: as_json,
        } => {
            let p: DigestPeriod = period.into();
            let pkey = period_key.unwrap_or_else(|| p.current_local_key());
            let reader = unlock_reader(vault_dir, device_id, from_stdin)?;
            let days = reader.load_all_days()?;
            let digests = reader.load_all_digests()?;
            let src = build_period_sources(&days, &digests, p, &pkey, raw)?;
            if as_json {
                println!("{}", serde_json::to_string_pretty(&src)?);
            } else {
                print!("{}", src.markdown);
            }
        }
        DigestCommands::Save {
            period,
            period_key,
            title,
            tags,
            generator,
            content,
            file,
        } => {
            if from_stdin && content.is_none() && file.is_none() {
                bail!("digest save 仅使用公钥加密，无需传 --password-stdin；请直接将 Markdown 正文通过 stdin 管道传入");
            }
            let p: DigestPeriod = period.into();
            if !p.validate_key(&period_key) {
                bail!("无效的 {p} 周期标识: {period_key}");
            }
            let body = if let Some(c) = content {
                c
            } else if let Some(path) = file {
                fs::read_to_string(&path)
                    .with_context(|| format!("读取整理正文文件失败: {}", path.display()))?
            } else {
                let mut buf = String::new();
                io::stdin()
                    .lock()
                    .read_to_string(&mut buf)
                    .context("从 stdin 读取整理正文失败")?;
                buf
            };
            if body.trim().is_empty() {
                bail!("整理正文不能为空");
            }
            let tag_list: Vec<String> = tags
                .split(|c| c == ',' || c == '，')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let writer = VaultWriter::open_with_device(vault_dir, device_id)?;
            let rec = DigestRecord::new(p, period_key.clone(), title, body, tag_list, generator);
            writer.save_digest(&rec)?;
            println!("已加密保存 {} 整理: {}", p, period_key);
        }
        DigestCommands::List {
            period,
            json: as_json,
        } => {
            let reader = unlock_reader(vault_dir, device_id, from_stdin)?;
            let items = reader.list_digests(period.map(Into::into))?;
            if as_json {
                println!("{}", serde_json::to_string_pretty(&items)?);
            } else if items.is_empty() {
                println!("暂无已保存的整理手记。");
            } else {
                for d in items {
                    let title = if d.title.is_empty() {
                        "(无标题)"
                    } else {
                        d.title.as_str()
                    };
                    let tags = if d.tags.is_empty() {
                        String::new()
                    } else {
                        format!("  [{}]", d.tags.join(", "))
                    };
                    println!(
                        "{:<5}  {:<10}  {:>5} 字  {}{}",
                        d.period.as_str(),
                        d.period_key,
                        d.content.chars().count(),
                        title,
                        tags
                    );
                }
            }
        }
        DigestCommands::Show {
            period,
            period_key,
            json: as_json,
        } => {
            let p: DigestPeriod = period.into();
            let reader = unlock_reader(vault_dir, device_id, from_stdin)?;
            let Some(rec) = reader.read_digest(p, &period_key)? else {
                bail!("未找到 {} 整理: {}", p, period_key);
            };
            if as_json {
                println!("{}", serde_json::to_string_pretty(&rec)?);
            } else {
                if !rec.title.is_empty() {
                    println!("# {} · {}\n", rec.period_key, rec.title);
                } else {
                    println!("# {}\n", rec.period_key);
                }
                if !rec.tags.is_empty() {
                    let tags: Vec<String> = rec.tags.iter().map(|t| format!("#{t}")).collect();
                    println!("{}\n", tags.join(" "));
                }
                println!("{}", rec.content);
            }
        }
        DigestCommands::Delete { period, period_key } => {
            let p: DigestPeriod = period.into();
            let reader = unlock_reader(vault_dir, device_id, from_stdin)?;
            if reader.delete_digest(p, &period_key)? {
                println!("已删除 {} 整理: {}", p, period_key);
            } else {
                println!("未找到 {} 整理: {}", p, period_key);
            }
        }
    }
    Ok(())
}
