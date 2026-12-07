//! SigmaOS-menus — XDG menu database CLI.
//!
//! Commands:
//!   scan <dir> [query]     parse all *.desktop files, list or search
//!   parse <file.desktop>   show parsed entry
//!   categories [dir]       entries grouped by primary category
//!
//! Scans are stateless: the database is rebuilt from the directory.

use sigmaos_menus::{parse_desktop, Category, DesktopEntry, MenuDatabase};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn collect(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "desktop") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn load_db(dir: &Path) -> (MenuDatabase, usize) {
    let mut db = MenuDatabase::new();
    let mut skipped = 0;
    for f in collect(dir) {
        let id = f
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        match std::fs::read_to_string(&f) {
            Ok(text) => match parse_desktop(&id, &text) {
                Ok(entry) => {
                    let _ = db.insert(entry);
                }
                Err(_) => skipped += 1,
            },
            Err(_) => skipped += 1,
        }
    }
    (db, skipped)
}

fn print_entry(e: &DesktopEntry) {
    println!(
        "{:<28} {:<20} {}",
        e.id,
        e.primary_category().label(),
        e.name
    );
    println!(
        "    exec={} cats={:?}{}{}",
        e.exec,
        e.categories.iter().map(|c| c.label()).collect::<Vec<_>>(),
        if e.no_display { " [no-display]" } else { "" },
        if e.terminal { " [terminal]" } else { "" }
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: menus scan <dir> [query] | parse <file> | categories <dir>");
        return ExitCode::from(2);
    }
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    match args[0].as_str() {
        "scan" => {
            let (db, skipped) = load_db(Path::new(&args[1]));
            if let Some(q) = args.get(2) {
                match db.search(q) {
                    Ok(hits) => {
                        for e in hits {
                            print_entry(e);
                        }
                        println!(
                            "-- {} match(es) for '{q}' ({} entries, {skipped} skipped)",
                            db.search(q).map(|v| v.len()).unwrap_or(0),
                            db.len()
                        );
                    }
                    Err(e) => return fail(e.to_string()),
                }
            } else {
                for e in db.all_visible() {
                    print_entry(e);
                }
                println!("-- {} entries ({skipped} skipped)", db.len());
            }
            ExitCode::SUCCESS
        }
        "parse" => {
            let f = Path::new(&args[1]);
            let id = f
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("entry")
                .to_string();
            match std::fs::read_to_string(f) {
                Ok(text) => match parse_desktop(&id, &text) {
                    Ok(e) => {
                        print_entry(&e);
                        if let Some(g) = &e.generic_name {
                            println!("    generic={g}");
                        }
                        if let Some(i) = &e.icon {
                            println!("    icon={i}");
                        }
                        if let Some(c) = &e.comment {
                            println!("    comment={c}");
                        }
                        if !e.keywords.is_empty() {
                            println!("    keywords={}", e.keywords.join(","));
                        }
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(format!("{}: {e}", args[1])),
            }
        }
        "categories" => {
            let dir = args
                .get(1)
                .map(String::as_str)
                .unwrap_or("/usr/share/applications");
            let (db, _) = load_db(Path::new(dir));
            for (cat, entries) in db.by_category() {
                println!("{} ({}):", cat.label(), entries.len());
                for e in entries {
                    println!("  {}", e.name);
                }
            }
            let _ = Category::Other;
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unknown command: {}", args[0]);
            ExitCode::from(2)
        }
    }
}
