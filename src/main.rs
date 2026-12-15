#![forbid(unsafe_code)]
//! SigmaOS-animation-tool CLI.
//!
//!   anim-tool list                 Show animation settings + reduced-motion
//!   anim-tool get SETTING          Show one setting (on|off|n/a)
//!   anim-tool set SETTING on|off   Toggle a setting
//!   anim-tool all on|off           Toggle all managed settings
//!   anim-tool settings             List managed settings
//!
//! SETTING may be "schema key", label, or unique bare key.
//! Env: SIGMAOS_GSETTINGS, SIGMAOS_XDG_CONFIG_HOME.

use std::process::ExitCode;

use animation_tool::{find_setting, get, prefers_reduced_motion, set, set_all, snapshot, SETTINGS};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-animation-tool: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-animation-tool <command>\n\
         \n\
         commands:\n\
         \x20 list\n\
         \x20 get SETTING\n\
         \x20 set SETTING on|off\n\
         \x20 all on|off\n\
         \x20 settings";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn bool_arg(s: &str) -> Result<bool, String> {
    match s {
        "on" | "true" | "1" | "yes" | "enable" => Ok(true),
        "off" | "false" | "0" | "no" | "disable" => Ok(false),
        other => Err(format!("want on|off, got '{other}'")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        help();
    }
    match args[0].as_str() {
        "list" => {
            match snapshot() {
                Ok(rows) => {
                    for (s, v) in rows {
                        println!(
                            "{}\t{}\t{}",
                            s.label,
                            if v { "on" } else { "off" },
                            s.schema
                        );
                    }
                }
                Err(e) => return fail(e),
            }
            match prefers_reduced_motion() {
                Some(true) => println!("prefers-reduced-motion\ton"),
                Some(false) => println!("prefers-reduced-motion\toff"),
                None => println!("prefers-reduced-motion\tn/a"),
            }
            ExitCode::SUCCESS
        }
        "get" => {
            let Some(name) = args.get(1) else { usage() };
            let Some(s) = find_setting(name) else {
                return fail(format_args!("unknown setting '{name}' (see 'settings')"));
            };
            match get(s) {
                Ok(Some(v)) => {
                    println!("{}", if v { "on" } else { "off" });
                    ExitCode::SUCCESS
                }
                Ok(None) => {
                    println!("n/a");
                    ExitCode::from(1)
                }
                Err(e) => fail(e),
            }
        }
        "set" => {
            if args.len() < 3 {
                usage();
            }
            // Setting name may contain spaces — split at last arg.
            let name = args[1..args.len() - 1].join(" ");
            let enabled = match bool_arg(&args[args.len() - 1]) {
                Ok(v) => v,
                Err(e) => return fail(e),
            };
            let Some(s) = find_setting(&name) else {
                return fail(format_args!("unknown setting '{name}' (see 'settings')"));
            };
            match set(s, enabled) {
                Ok(()) => {
                    println!("{} = {}", s.label, if enabled { "on" } else { "off" });
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "all" => {
            let Some(v) = args.get(1).and_then(|a| bool_arg(a).ok()) else {
                usage();
            };
            match set_all(v) {
                Ok(failed) => {
                    if failed.is_empty() {
                        println!("all animations {}", if v { "enabled" } else { "disabled" });
                        ExitCode::SUCCESS
                    } else {
                        for f in &failed {
                            eprintln!("failed: {f}");
                        }
                        ExitCode::from(1)
                    }
                }
                Err(e) => fail(e),
            }
        }
        "settings" => {
            for s in SETTINGS {
                println!("{}\t{}", s.label, s.schema);
            }
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}
