use space_browser::directory::{
    crawl_and_validate_space_url, default_seed_entries, extract_entries_from_sml,
    write_directory_artifacts, DirectoryCategory, DirectoryIndex, RegistryEntry,
};
use std::path::{Path, PathBuf};

fn load_or_seed_index(root: &Path) -> DirectoryIndex {
    let reg_path = root.join("directory").join("registry.sml");
    if reg_path.exists() {
        if let Ok(raw) = std::fs::read_to_string(&reg_path) {
            if let Ok(entries) = extract_entries_from_sml(&raw, "https://spacelist.space") {
                if !entries.is_empty() {
                    return DirectoryIndex::from_entries(entries);
                }
            }
        }
    }
    DirectoryIndex::from_entries(default_seed_entries())
}

fn print_usage() {
    println!(
        "SpacePages Directory Indexer & Search Engine v0.9 (space-directory)\n\
         Usage:\n\
         \x20 space-directory build [workspace_dir]               Compile registry.sml -> directory.json, directory.sml, spacelist.space\n\
         \x20 space-directory search <query> [--category <slug>]  Query the Inverted Index & Prefix Trie\n\
         \x20 space-directory crawl <url-or-file> [--register]    Fetch & validate a .space URL/file and extract SML metadata\n\
         \x20 space-directory add --title <T> --url <U> [--category <C>] [--author <A>] [--tags <k,v>] [--desc <D>]"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("build");
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    match cmd {
        "build" => {
            let root = args.get(1).map(PathBuf::from).unwrap_or(cwd);
            let index = load_or_seed_index(&root);
            match write_directory_artifacts(&index, &root) {
                Ok(()) => {
                    println!(
                        "✔ SpacePages Index compiled ({} sites, {} unique keywords):",
                        index.entries.len(),
                        index.inverted_index.len()
                    );
                    println!("  • {}/directory/registry.sml", root.display());
                    println!("  • {}/directory/directory.json", root.display());
                    println!("  • {}/directory/directory.sml", root.display());
                    println!("  • {}/spacelist.space", root.display());
                    println!("  • {}/yellowpages.space", root.display());
                }
                Err(e) => {
                    eprintln!("✖ Build error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "search" => {
            let mut query_parts = Vec::new();
            let mut cat: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                if (args[i] == "--category" || args[i] == "-c") && i + 1 < args.len() {
                    cat = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    query_parts.push(args[i].clone());
                    i += 1;
                }
            }
            let query = query_parts.join(" ");
            let index = load_or_seed_index(&cwd);
            let hits = index.search(&query, cat.as_deref());
            println!(
                "📒 SpacePages Results for {:?} (category: {}): {} match(es)",
                query,
                cat.as_deref().unwrap_or("all"),
                hits.len()
            );
            for h in hits {
                println!(
                    "  • [{}] {} — {} ({})\n    {}\n    Tags: {}",
                    h.category_label,
                    h.title,
                    h.url,
                    h.author,
                    h.description,
                    h.tags_csv()
                );
            }
        }
        "crawl" => {
            let Some(target) = args.get(1) else {
                eprintln!("Usage: space-directory crawl <url-or-file> [--register]");
                std::process::exit(1);
            };
            let should_register = args.iter().any(|a| a == "--register");
            match crawl_and_validate_space_url(target) {
                Ok(entries) => {
                    println!("✔ Validated {} entry/entries from '{}':\n", entries.len(), target);
                    let mut index = load_or_seed_index(&cwd);
                    for entry in entries {
                        println!("{}", entry.to_registry_sml_block(2));
                        if should_register {
                            index.add_entry(entry);
                        }
                    }
                    if should_register {
                        if let Err(e) = write_directory_artifacts(&index, &cwd) {
                            eprintln!("✖ Failed updating directory artifacts: {}", e);
                            std::process::exit(1);
                        }
                        println!("✔ Registered and rebuilt directory.json + spacelist.space!");
                    }
                }
                Err(e) => {
                    eprintln!("✖ Crawl/validation failed: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "add" => {
            let mut title = String::new();
            let mut url = String::new();
            let mut category = String::from("Webrings & Portals");
            let mut author = String::from("Independent Creator");
            let mut tags = String::new();
            let mut desc = String::from("Registered Spatial Web site.");

            let mut i = 1;
            while i + 1 < args.len() {
                match args[i].as_str() {
                    "--title" => title = args[i + 1].clone(),
                    "--url" => url = args[i + 1].clone(),
                    "--category" => category = args[i + 1].clone(),
                    "--author" => author = args[i + 1].clone(),
                    "--tags" => tags = args[i + 1].clone(),
                    "--desc" | "--description" => desc = args[i + 1].clone(),
                    _ => {
                        i += 1;
                        continue;
                    }
                }
                i += 2;
            }
            if title.trim().is_empty() || url.trim().is_empty() {
                eprintln!("Usage: space-directory add --title <Title> --url <URL> [--category <Cat>] [--author <Author>] [--tags <tags>] [--desc <Description>]");
                std::process::exit(1);
            }
            let cat = DirectoryCategory::from_raw(&category);
            let space_uri = if url.starts_with("space://") {
                url.clone()
            } else if let Some(rest) = url.strip_prefix("https://") {
                format!("space://{}", rest)
            } else if let Some(rest) = url.strip_prefix("http://") {
                format!("space://{}", rest)
            } else {
                format!("space://{}", url)
            };
            let tag_vec: Vec<String> = tags
                .split([',', ';'])
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();

            let mut index = load_or_seed_index(&cwd);
            index.add_entry(RegistryEntry {
                id: RegistryEntry::slug_id(&title, &url),
                title: title.clone(),
                url: url.clone(),
                space_uri,
                category: cat,
                category_label: cat.display_name().to_string(),
                author,
                version: "0.9.0".into(),
                tags: tag_vec,
                description: desc,
                verified: true,
                peer_portals: Vec::new(),
            });
            if let Err(e) = write_directory_artifacts(&index, &cwd) {
                eprintln!("✖ Failed writing directory artifacts: {}", e);
                std::process::exit(1);
            }
            println!("✔ Added '{}' ({}) and rebuilt spacelist.space + directory.json!", title, url);
        }
        _ => print_usage(),
    }
}
