use antigravity_switcher_lib::commands;
use antigravity_switcher_lib::types::{AccountSummary, SwitchTarget};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "agysw",
    version,
    about = "Antigravity Switcher CLI v2 — manage, inspect quota, and switch Google Antigravity accounts"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Clone, Copy, ValueEnum)]
enum TargetArg {
    Unified,
    Cli,
    Shared,
}

impl From<TargetArg> for SwitchTarget {
    fn from(value: TargetArg) -> Self {
        match value {
            TargetArg::Unified => SwitchTarget::Unified,
            TargetArg::Cli => SwitchTarget::CliOnly,
            TargetArg::Shared => SwitchTarget::SharedOnly,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// List all saved Antigravity accounts with 5h/weekly quota summaries
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show currently active saved account and live session status
    Current {
        #[arg(long)]
        json: bool,
    },
    /// Sign in with Google OAuth via browser link (prints copyable URL)
    Login {
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        plan: Option<String>,
        #[arg(long)]
        no_browser: bool,
        #[arg(long)]
        json: bool,
    },
    /// Capture the currently signed-in live Antigravity session
    Capture {
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        plan: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Switch to an account by ID, name, or email (auto-refreshes expired OAuth tokens)
    Switch {
        query: String,
        #[arg(long, value_enum, default_value_t = TargetArg::Unified)]
        target: TargetArg,
        #[arg(long)]
        json: bool,
    },
    /// Rollback to the previously active account
    Rollback {
        #[arg(long, value_enum, default_value_t = TargetArg::Unified)]
        target: TargetArg,
        #[arg(long)]
        json: bool,
    },
    /// Fetch and display 5-hour, weekly, and per-model quota usage
    Quota {
        query: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Refresh OAuth token & quota for one account or all accounts
    Refresh {
        query: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Run full environment health doctor check
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Show installed surfaces, running processes, and live credential health
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Show recent switch history
    History {
        #[arg(long)]
        json: bool,
    },
    /// Switch to the next ready account in the smart rotation queue
    Next {
        #[arg(long, default_value = "balanced")]
        pool: String,
        #[arg(long, value_enum, default_value_t = TargetArg::Unified)]
        target: TargetArg,
        #[arg(long)]
        json: bool,
    },
    /// Show combined pool capacity, active burn rate, and reset timeline
    Analytics {
        #[arg(long)]
        json: bool,
    },
    /// Pre-start 5-hour quota timers for idle 100% accounts (like Codex Switcher warm-up)
    Warmup {
        query: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        json: bool,
    },
    /// Run a scheduled encrypted auto-backup immediately
    AutoBackup {
        #[arg(long)]
        json: bool,
    },
    /// Export a slim backup string (agysw-slim-v1:...)
    Export,
    /// Import accounts from a slim backup string
    Import {
        text: String,
        #[arg(long)]
        json: bool,
    },
}

fn find_account(accounts: Vec<AccountSummary>, query: &str) -> anyhow::Result<AccountSummary> {
    let q = query.trim().to_ascii_lowercase();
    accounts
        .into_iter()
        .find(|a| {
            a.id.to_ascii_lowercase() == q
                || a.name.to_ascii_lowercase() == q
                || a.email.as_deref().is_some_and(|e| e.to_ascii_lowercase() == q)
        })
        .ok_or_else(|| anyhow::anyhow!("No account matched '{query}'"))
}

fn format_quota_brief(acc: &AccountSummary) -> String {
    let Some(ref q) = acc.quota else {
        return "quota: -".to_string();
    };
    let h5 = q
        .five_hour_remaining_percent
        .map(|p| format!("5h:{:.0}%", p))
        .unwrap_or_else(|| "5h:-".into());
    let wk = q
        .weekly_remaining_percent
        .map(|p| format!("W:{:.0}%", p))
        .unwrap_or_else(|| "W:-".into());
    let mut parts = vec![format!("Gemini {h5} {wk}")];
    if q.claude_gpt_5h_remaining_percent.is_some() || q.claude_gpt_weekly_remaining_percent.is_some() {
        let c5 = q
            .claude_gpt_5h_remaining_percent
            .map(|p| format!("5h:{:.0}%", p))
            .unwrap_or_else(|| "5h:-".into());
        let cw = q
            .claude_gpt_weekly_remaining_percent
            .map(|p| format!("W:{:.0}%", p))
            .unwrap_or_else(|| "W:-".into());
        parts.push(format!("Claude/GPT {c5} {cw}"));
    }
    parts.join(" | ")
}

fn main() {
    let cli = Cli::parse();
    let rt = tokio::runtime::Runtime::new().expect("Failed to start Tokio runtime");
    let exit_code = match rt.block_on(run(cli)) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Error: {err}");
            1
        }
    };
    std::process::exit(exit_code);
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Commands::List { json } => {
            let accounts = commands::op_list_accounts()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&accounts)?);
            } else if accounts.is_empty() {
                println!("No saved Antigravity accounts. Run `agysw login` or `agysw capture`.");
            } else {
                for acc in accounts {
                    let marker = if acc.is_active { "*" } else { " " };
                    let email = acc.email.as_deref().unwrap_or("-");
                    let plan = acc.plan_label.as_deref().unwrap_or("-");
                    println!(
                        "{marker} {} <{}> [{plan}] ({}) [{}]",
                        acc.name,
                        email,
                        format_quota_brief(&acc),
                        acc.health_status
                    );
                }
            }
        }
        Commands::Current { json } => {
            let active = commands::op_get_active_account()?;
            let live = commands::op_poll_live_session()?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "active": active,
                        "live_session": live
                    }))?
                );
            } else {
                match active {
                    Some(a) => println!(
                        "Active: {} ({}) — {}",
                        a.name,
                        a.email.as_deref().unwrap_or("no email"),
                        format_quota_brief(&a)
                    ),
                    None => println!("Active: none"),
                }
                if live.present {
                    println!(
                        "Live credential: {} via {}",
                        live.email.as_deref().unwrap_or("unknown"),
                        live.source.as_deref().unwrap_or("unknown")
                    );
                } else {
                    println!("Live credential: not present");
                }
            }
        }
        Commands::Login {
            name,
            plan,
            no_browser,
            json,
        } => {
            let info = commands::op_start_oauth_login(
                name,
                plan,
                None,
                None,
                None,
                !no_browser,
                None,
                None,
            )
            .await?;
            if !json {
                println!("Open this Google sign-in link in any browser:");
                println!("{}\n", info.auth_url);
                println!("Waiting for callback on http://localhost:{}/oauth-callback ...", info.callback_port);
            }
            let saved = commands::op_complete_oauth_login().await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&saved)?);
            } else {
                println!(
                    "Saved {} ({}) [{}]",
                    saved.name,
                    saved.email.as_deref().unwrap_or("-"),
                    format_quota_brief(&saved)
                );
            }
        }
        Commands::Capture { name, plan, json } => {
            let saved = commands::op_capture_active_account_async(name, plan, None, None, None).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&saved)?);
            } else {
                println!(
                    "Captured {} ({}) [id: {}]",
                    saved.name,
                    saved.email.as_deref().unwrap_or("-"),
                    saved.id
                );
            }
        }
        Commands::Switch {
            query,
            target,
            json,
        } => {
            let found = find_account(commands::op_list_accounts()?, &query)?;
            let outcome = commands::op_switch_account_async(found.id, Some(target.into())).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                println!("{}", outcome.message);
                for w in outcome.warnings {
                    println!("Warning: {w}");
                }
            }
        }
        Commands::Rollback { target, json } => {
            let outcome = commands::op_rollback_account_async(Some(target.into())).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                println!("{}", outcome.message);
            }
        }
        Commands::Quota { query, all, json } => {
            let updated = if all || query.is_none() {
                commands::op_refresh_all_quotas().await?
            } else {
                let found = find_account(commands::op_list_accounts()?, query.as_deref().unwrap())?;
                vec![commands::op_fetch_account_quota(found.id).await?]
            };
            if json {
                println!("{}", serde_json::to_string_pretty(&updated)?);
            } else {
                for acc in updated {
                    println!(
                        "{} <{}> [{}]: {}",
                        acc.name,
                        acc.email.as_deref().unwrap_or("-"),
                        acc.plan_label.as_deref().unwrap_or("-"),
                        format_quota_brief(&acc)
                    );
                    if let Some(q) = acc.quota {
                        for m in q.models.iter().take(6) {
                            println!("  - {}: {:.0}%", m.display_name, m.remaining_percent);
                        }
                    }
                }
            }
        }
        Commands::Refresh { query, all, json } => {
            if all || query.is_none() {
                let list = commands::op_refresh_all_quotas().await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&list)?);
                } else {
                    println!("Refreshed {} accounts.", list.len());
                }
            } else {
                let found = find_account(commands::op_list_accounts()?, query.as_deref().unwrap())?;
                let updated = commands::op_fetch_account_quota(found.id).await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&updated)?);
                } else {
                    println!("Refreshed {}: {}", updated.name, format_quota_brief(&updated));
                }
            }
        }
        Commands::Doctor { json } | Commands::Status { json } => {
            let diag = commands::op_get_diagnostics()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&diag)?);
            } else {
                println!("Antigravity Switcher Doctor");
                println!("  Data dir: {}", diag.data_dir);
                println!(
                    "  Antigravity App: {} (running: {})",
                    diag.app_path.as_deref().unwrap_or("not found"),
                    diag.app_running
                );
                println!(
                    "  Antigravity IDE: {} (running: {})",
                    diag.ide_path.as_deref().unwrap_or("not found"),
                    diag.ide_running
                );
                println!(
                    "  Antigravity CLI: {} (session dir: {})",
                    diag.cli_path.as_deref().unwrap_or("not found"),
                    diag.cli_session_initialized
                );
                println!(
                    "  Credential Store: {} ({})",
                    if diag.credential_store_present { "present" } else { "empty" },
                    diag.live_session.email.as_deref().unwrap_or("no email")
                );
                println!("  Saved accounts: {}", diag.total_accounts);
                println!("  Brain conversations: {}", diag.brain_conversation_count);
            }
        }
        Commands::History { json } => {
            let hist = commands::op_get_switch_history()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&hist)?);
            } else if hist.is_empty() {
                println!("No switches recorded yet.");
            } else {
                for entry in hist.iter().take(20) {
                    println!(
                        "[{}] {} -> {} ({:?})",
                        entry.timestamp.to_rfc3339(),
                        entry.from_name.as_deref().unwrap_or("none"),
                        entry.to_name,
                        entry.target
                    );
                }
            }
        }
        Commands::Next { pool, target, json } => {
            let outcome = commands::op_switch_next_ready_async(Some(pool), Some(target.into())).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                println!(
                    "Rotated to {} ({}) — {}",
                    outcome.switched_to.name,
                    outcome.switched_to.email.as_deref().unwrap_or("-"),
                    outcome.message
                );
            }
        }
        Commands::Analytics { json } => {
            let a = commands::op_get_quota_analytics()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&a)?);
            } else {
                println!(
                    "Combined capacity ({} healthy accounts): Gemini 5h {:.0}% / W {:.0}% | Claude/GPT 5h {:.0}% / W {:.0}%",
                    a.healthy_account_count,
                    a.combined_gemini_5h,
                    a.combined_gemini_weekly,
                    a.combined_claude_5h,
                    a.combined_claude_weekly
                );
                if let Some(b) = a.active_gemini_burn {
                    println!(
                        "Active Gemini burn: {:.1}%/hr (ETA: {})",
                        b.percent_per_hour,
                        b.eta_minutes
                            .map(|m| format!("{}m", m))
                            .unwrap_or_else(|| "stable".into())
                    );
                }
                for r in a.reset_timeline.iter().take(6) {
                    println!(
                        "  Reset: {} [{} {}] ({:.0}%) at {}",
                        r.account_name, r.pool, r.window, r.remaining_percent, r.reset_at
                    );
                }
            }
        }
        Commands::Warmup {
            query,
            all,
            force,
            json,
        } => {
            if all || query.is_none() {
                let outcomes = commands::op_warmup_all_accounts(force).await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&outcomes)?);
                } else {
                    for o in outcomes {
                        if !o.warmed_pools.is_empty() {
                            println!("Warmed {}: {}", o.account_name, o.warmed_pools.join(", "));
                        } else if let Some(err) = o.error {
                            println!("Warmup failed for {}: {err}", o.account_name);
                        } else {
                            println!(
                                "Skipped {}: {}",
                                o.account_name,
                                o.skipped_reason.unwrap_or_else(|| "already active".into())
                            );
                        }
                    }
                }
            } else if let Some(q) = query {
                let found = find_account(commands::op_list_accounts()?, &q)?;
                let o = commands::op_warmup_account(found.id, None, force).await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&o)?);
                } else if !o.warmed_pools.is_empty() {
                    println!("Warmed {}: {}", o.account_name, o.warmed_pools.join(", "));
                } else {
                    println!(
                        "{}: {}",
                        o.account_name,
                        o.error
                            .or(o.skipped_reason)
                            .unwrap_or_else(|| "already active".into())
                    );
                }
            }
        }
        Commands::AutoBackup { json } => {
            let status = commands::op_run_auto_backup(true)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!(
                    "{} ({})",
                    status.message,
                    status.file_path.as_deref().unwrap_or("-")
                );
            }
        }
        Commands::Export => {
            let slim = commands::op_export_slim_text()?;
            println!("{slim}");
        }
        Commands::Import { text, json } => {
            let (added, updated) = commands::op_import_slim_text(text)?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "added": added,
                        "updated": updated
                    }))?
                );
            } else {
                println!("Imported: {added} added, {updated} updated.");
            }
        }
    }
    Ok(())
}
