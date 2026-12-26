macro_rules! tf {
    ($tpl:expr) => {
        $tpl.to_string()
    };
    ($tpl:expr, $($arg:expr),+ $(,)?) => {{
        let args: Vec<&dyn std::fmt::Display> = vec![
            $($crate::i18n::arg(&$arg)),+
        ];
        $crate::i18n::fmt($tpl, &args)
    }};
}

mod detect;
mod i18n;
mod ops;
mod state;
mod ui;

use std::process::exit;

use crate::i18n::T;
use crate::ui::Style;

fn print_help(t: &T) {
    eprintln!("{}", t.help_title);
    eprintln!();
    eprintln!("{}", t.help_privileges);
    eprintln!();
    eprintln!("{}", t.help_usage);
    eprintln!("  {} setup <pci-busid>     {}", t.app_name, t.help_setup);
    eprintln!("  {} status                 {}", t.app_name, t.help_status);
    eprintln!("  {} enable [pci-busid]     {}", t.app_name, t.help_enable);
    eprintln!("  {} switch [--yes]         {}", t.app_name, t.help_switch);
    eprintln!("  {} use <card>             {}", t.app_name, t.help_use);
    eprintln!("                                     {}", t.help_use_args);
    eprintln!();
    eprintln!("{}", t.help_options);
    eprintln!("  --yes, -y       {}", t.help_yes);
    eprintln!("  --dry-run, -n   {}", t.help_dry);
    eprintln!("  --help, -h      {}", t.help_help);
    eprintln!();
    eprintln!("  {} status", ops::invocation(t));
    eprintln!("{}", t.help_example);
}

fn main() {
    let lang = i18n::detect();
    let t = T::new(lang);
    let style = Style::new();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dry_run = false;
    let mut yes = false;
    let mut subcmd: Option<String> = None;
    let mut subargs: Vec<String> = Vec::new();

    for arg in &args {
        match arg.as_str() {
            "--dry-run" | "-n" => dry_run = true,
            "--yes" | "-y" => yes = true,
            "--help" | "-h" => {
                print_help(&t);
                exit(0);
            }
            s if s.starts_with('-') => {
                eprintln!("{} {}", t.err_prefix, tf!(t.err_unknown_option, s));
                print_help(&t);
                exit(2);
            }
            _ => {
                if subcmd.is_none() {
                    subcmd = Some(arg.clone());
                } else {
                    subargs.push(arg.clone());
                }
            }
        }
    }

    let subcmd = match subcmd {
        Some(c) => c,
        None => {
            print_help(&t);
            exit(2);
        }
    };

    if subargs.len() > 1 || (!subargs.is_empty() && matches!(subcmd.as_str(), "status" | "switch")) {
        print_help(&t);
        exit(2);
    }

    let result = match subcmd.as_str() {
        "setup" => match subargs.first() {
            Some(pci) => state::setup(&t, pci, dry_run),
            None => Err(t.err_setup.into()),
        },
        "login-device" => {
            let cards = detect::detect_cards();
            match subargs.first().and_then(|pci| state::login_device(&cards, pci)) {
                Some(node) => {
                    println!("{node}");
                    Ok(())
                }
                None => Err(t.err_node.into()),
            }
        }
        "status" => ops::status(&t, &style),
        "enable" => ops::enable(&t, &style, subargs.first().map(|s| s.as_str()), dry_run),
        "switch" => ops::switch(&t, &style, yes, dry_run),
        "use" => match subargs.first() {
            Some(c) => ops::use_card(&t, &style, c, yes, dry_run),
            None => {
                eprintln!("{} {}", t.err_prefix, t.err_use_needs_card);
                print_help(&t);
                exit(2);
            }
        },
        _ => {
            eprintln!("{} {}", t.err_prefix, tf!(t.err_unknown_command, subcmd));
            print_help(&t);
            exit(2);
        }
    };

    if let Err(e) = result {
        eprintln!("{} {}", t.err_prefix, e);
        if subcmd != "login-device" {
            let command = ops::invocation(&t);
            eprintln!("  {command} status");
            eprintln!("  {command} --help");
        }
        exit(1);
    }
    if matches!(subcmd.as_str(), "setup" | "enable") {
        println!("  {} status", ops::invocation(&t));
    }
}
