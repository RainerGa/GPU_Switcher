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
mod drm;
mod outputs;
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
    for (command, description) in [
        ("", t.help_start),
        ("auto [pci-busid]", t.help_auto),
        ("setup <pci-busid>", t.help_setup),
        ("status", t.help_status),
        ("outputs", t.help_outputs),
        ("enable [pci-busid]", t.help_enable),
        ("plasma-login <card>", t.help_login),
        ("switch [--yes]", t.help_switch),
        ("use <card>", t.help_use),
    ] {
        eprintln!("  {} {command:21} {description}", t.app_name);
    }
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

    let subcmd = match subcmd.as_deref() {
        Some(c) => c,
        None if args.is_empty() => {
            if !ops::offer_auto(&t) {
                print_help(&t);
                return;
            }
            yes = true;
            "auto"
        }
        None if dry_run => "auto",
        None => {
            print_help(&t);
            exit(2);
        }
    };

    if subargs.len() > 1 || (!subargs.is_empty() && matches!(subcmd, "status" | "switch" | "outputs" | "hold-outputs")) {
        print_help(&t);
        exit(2);
    }

    let result = match subcmd {
        "auto" => ops::auto(&t, &style, subargs.first().map(String::as_str), yes, dry_run),
        "setup" => match subargs.first() {
            Some(pci) => state::setup(&t, pci, dry_run),
            None => Err(t.err_setup.into()),
        },
        "outputs" => outputs::start(&t, dry_run, None),
        "login-outputs" => match subargs.first() {
            Some(node) => outputs::start(&t, dry_run, Some(node)),
            None => Err(t.err_node.into()),
        },
        "hold-outputs" => outputs::hold(&t, dry_run),
        "login-audio" if dry_run => Ok(()),
        "login-audio" => match subargs.first() {
            Some(node) => ops::login_audio(&t, &style, node),
            None => Err(t.err_node.into()),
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
        "use" | "plasma-login" => match subargs.first() {
            Some(c) if subcmd == "plasma-login" => ops::plasma_login(&t, c, dry_run),
            Some(c) => ops::use_card(&t, &style, c, yes, dry_run),
            None => {
                eprintln!("{} {} ({subcmd} <card>)", t.err_prefix, t.err_card);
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
    if matches!(subcmd, "setup" | "enable" | "plasma-login") {
        println!("  {} status", ops::invocation(&t));
    }
}
