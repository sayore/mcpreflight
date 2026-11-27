use clap::{Parser, Subcommand, ValueEnum};
use mcpreflight_orchestration::{Components, scan};
use mcpreflight_reporting::{Detail, coverage, jsonl, project, terminal};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(about = "Read-only Minecraft Fabric static preflight")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Scan {
        path: PathBuf,
        #[arg(long, value_enum, default_value_t=Format::Terminal)]
        format: Format,
        #[arg(long, value_enum, default_value_t=Profile::Standard)]
        detail: Profile,
        #[arg(long, requires = "format")]
        compress: bool,
    },
    Coverage {
        path: PathBuf,
    },
    Explain {
        code: String,
    },
    Doctor,
    Repair {
        #[command(subcommand)]
        command: RepairCommand,
    },
    Validate {
        #[command(subcommand)]
        command: ValidateCommand,
    },
}

#[derive(Subcommand)]
enum ValidateCommand {
    /// Prepare a static plan and exercise the sandbox with a synthetic host probe.
    Plan { path: PathBuf },
    /// Run an explicitly approved offline sandbox session.
    Run {
        path: PathBuf,
        #[arg(long)]
        sandbox: bool,
        #[arg(long)]
        approve_runtime: bool,
        #[arg(long)]
        patch: Vec<PathBuf>,
        #[arg(long, requires = "fixture_sha256")]
        fixture: Option<PathBuf>,
        #[arg(long, requires = "fixture")]
        fixture_sha256: Option<String>,
        #[arg(long)]
        timeout_seconds: Option<u64>,
    },
    /// Print a saved run report from local validation state.
    Report { run_id: String },
    /// Run isolation and process-cleanup probes without starting Minecraft.
    Probe,
}

#[derive(Subcommand)]
enum RepairCommand {
    Plan {
        path: PathBuf,
    },
    Explain {
        finding_id: String,
    },
    Build {
        finding_id: String,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = ".")]
        instance: PathBuf,
        #[arg(long)]
        allow_local_adaptation: bool,
    },
    Verify {
        path: PathBuf,
    },
    Validate {
        patch_id: String,
        #[arg(long)]
        artifact: Option<PathBuf>,
        #[arg(long, default_value = ".")]
        instance: PathBuf,
        #[arg(long)]
        approve_runtime: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Json,
    Jsonl,
    Terminal,
}

#[derive(Clone, Copy, ValueEnum)]
enum Profile {
    Summary,
    Standard,
    Full,
}

impl From<Profile> for Detail {
    fn from(profile: Profile) -> Self {
        match profile {
            Profile::Summary => Self::Summary,
            Profile::Standard => Self::Standard,
            Profile::Full => Self::Full,
        }
    }
}

fn emit(format: Format, compression: bool, value: &serde_json::Value) -> anyhow::Result<()> {
    match format {
        Format::Json => {
            let mut out = io::stdout().lock();
            serde_json::to_writer(&mut out, value)?;
            out.write_all(b"\n")?;
        }
        Format::Jsonl if compression => {
            let mut out = flate2::GzBuilder::new()
                .mtime(0)
                .write(io::stdout().lock(), flate2::Compression::default());
            jsonl(&mut out, value)?;
            out.finish()?.flush()?;
        }
        Format::Jsonl => jsonl(io::stdout().lock(), value)?,
        Format::Terminal => terminal(value),
    }
    Ok(())
}

fn scan_command(
    path: PathBuf,
    format: Format,
    profile: Profile,
    compress: bool,
) -> anyhow::Result<u8> {
    if compress && !matches!(format, Format::Jsonl) {
        anyhow::bail!("--compress requires --format jsonl");
    }
    match scan(&path) {
        Ok(report) => {
            emit(format, compress, &project(&report, profile.into()))?;
            Ok(report["exit_code"].as_u64().unwrap_or(2) as u8)
        }
        Err(error) => {
            if matches!(format, Format::Terminal) {
                return Err(error);
            }
            emit(
                format,
                compress,
                &serde_json::json!({"schema":"mcpreflight/v2","exit_code":2,"error":format!("{error:#}")}),
            )?;
            Ok(2)
        }
    }
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Validate { command } => {
            let result = match command {
                ValidateCommand::Plan { path } => mcpreflight_validation::plan(&path),
                ValidateCommand::Run {
                    path,
                    sandbox,
                    approve_runtime,
                    patch,
                    fixture,
                    fixture_sha256,
                    timeout_seconds,
                } => mcpreflight_validation::run(
                    &path,
                    sandbox,
                    approve_runtime,
                    &patch,
                    fixture
                        .as_deref()
                        .zip(fixture_sha256.as_deref())
                        .map(|(path, sha256)| mcpreflight_validation::FixtureInput {
                            path,
                            sha256,
                        }),
                    timeout_seconds,
                ),
                ValidateCommand::Report { run_id } => mcpreflight_validation::report(&run_id),
                ValidateCommand::Probe => mcpreflight_validation::probe(),
            };
            result.and_then(|value| {
                emit(Format::Json, false, &value)?;
                Ok(value["exit_code"].as_u64().unwrap_or(0) as u8)
            })
        }
        Command::Repair { command } => {
            let value = match command {
                RepairCommand::Plan { path } => mcpreflight_repair::plan(&path),
                RepairCommand::Explain { finding_id } => mcpreflight_repair::explain(&finding_id),
                RepairCommand::Build {
                    finding_id,
                    output,
                    instance,
                    allow_local_adaptation,
                } => mcpreflight_repair::build(
                    &finding_id,
                    &instance,
                    &output,
                    allow_local_adaptation,
                ),
                RepairCommand::Verify { path } => mcpreflight_repair::verify(&path),
                RepairCommand::Validate {
                    patch_id,
                    artifact,
                    instance,
                    approve_runtime,
                } => mcpreflight_validation::repair_validate(
                    &patch_id,
                    &instance,
                    artifact.as_deref(),
                    approve_runtime,
                ),
            };
            value.and_then(|value| {
                emit(Format::Json, false, &value)?;
                Ok(value["exit_code"].as_u64().unwrap_or(0) as u8)
            })
        }
        Command::Scan {
            path,
            format,
            detail,
            compress,
        } => scan_command(path, format, detail, compress),
        Command::Coverage { path } => scan(&path).and_then(|report| {
            let value = serde_json::json!({"schema":"mcpreflight-coverage/v2",
                "input_sha256":report["input_sha256"], "exit_code":report["exit_code"],
                "coverage":coverage(&report,true)});
            emit(Format::Json, false, &value)?;
            Ok(report["exit_code"].as_u64().unwrap_or(2) as u8)
        }),
        Command::Doctor => Components::locate().map(|components| {
            println!("{}", components.doctor());
            0
        }),
        Command::Explain { code } => {
            if code == "FINAL_METHOD_OVERRIDE" {
                println!(
                    "FINAL_METHOD_OVERRIDE — A subclass declares the same JVM name and descriptor as an inherited final instance method. Fabric can widen a private method to public final, which can cause IncompatibleClassChangeError during class definition. Scan evidence links the causing mod and target archive to the measured access flags and crash. Minimal candidates are a publisher build without the override or a compatible widening strategy. Validate one change at a time in an isolated instance."
                );
                Ok(0)
            } else {
                Err(anyhow::anyhow!("unknown finding code: {code}"))
            }
        }
    };
    match result {
        Ok(status) => ExitCode::from(status),
        Err(error) => {
            eprintln!("mcpreflight: {error:#}");
            ExitCode::from(2)
        }
    }
}
