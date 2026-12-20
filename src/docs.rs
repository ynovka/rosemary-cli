// The public docs are embedded in SvelteKit assets. Extract literals as data,
// without executing any JavaScript or sending account credentials.
use crate::api::{SITE, client, config, print_json};
use anyhow::{Context, Result, bail, ensure};
use clap::Subcommand;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs};

#[derive(Subcommand)]
pub enum Docs {
    /// Refresh local guide and reference index
    Refresh,
    List,
    Show {
        topic: String,
    },
    Search {
        query: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}
type Index = BTreeMap<String, String>;

fn literal(s: &str) -> Result<String> {
    let mut chars = s.chars();
    let quote = chars.next().context("Missing string")?;
    ensure!(matches!(quote, '\'' | '"' | '`'), "Invalid docs string");
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == quote {
            return Ok(out);
        }
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next().context("Missing escape")? {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '\n' => continue,
            c @ ('u' | 'x') => {
                let hex: String = chars.by_ref().take(if c == 'u' { 4 } else { 2 }).collect();
                char::from_u32(u32::from_str_radix(&hex, 16)?).context("Bad character")?
            }
            c => c,
        });
    }
    bail!("Unterminated docs string")
}
fn guides(source: &str, index: &mut Index) -> Result<()> {
    let mapping = source
        .split_once("Object.assign({\"./guides/")
        .context("Guide map changed")?
        .1;
    for pair in mapping
        .split_once('}')
        .context("Missing guides")?
        .0
        .split(",\"./guides/")
    {
        let (slug, var) = pair.split_once(".md\":").context("Invalid guide map")?;
        let body = source
            .split_once(&format!("var {var}="))
            .or_else(|| source.split_once(&format!(",{var}=")))
            .context("Guide not found")?
            .1;
        index.insert(format!("guides/{slug}"), literal(body)?);
    }
    Ok(())
}
fn reference(source: &str, index: &mut Index) -> Result<()> {
    for section in ["script", "project", "shader"] {
        let raw = source
            .split_once(&format!("{section}:JSON.parse("))
            .context("Reference format changed")?
            .1;
        let data: Value = serde_json::from_str(&literal(raw)?)?;
        if section == "script" {
            for (name, item) in data.as_object().context("Invalid script reference")? {
                index.insert(
                    format!("script/{name}"),
                    serde_json::to_string_pretty(item)?,
                );
            }
        } else {
            index.insert(section.into(), serde_json::to_string_pretty(&data)?);
        }
    }
    Ok(())
}
fn refresh() -> Result<Index> {
    let client = client()?;
    let fetch = |path: &str| -> Result<String> {
        ensure!(
            path.starts_with('/') && !path.contains(".."),
            "Invalid docs path"
        );
        Ok(client
            .get(format!("{SITE}{path}"))
            .send()?
            .error_for_status()?
            .text()?)
    };
    let html = fetch("/docs/guides/gui")?;
    let entry = html
        .split_once("/_app/immutable/entry/app.")
        .context("No app entry")?
        .1
        .split('"')
        .next()
        .unwrap();
    let app = fetch(&format!("/_app/immutable/entry/app.{entry}"))?;
    let node = |n: &str| -> Result<String> {
        let name = app
            .split_once(&format!("nodes/{n}."))
            .context("Missing docs route")?
            .1
            .split('"')
            .next()
            .unwrap();
        fetch(&format!("/_app/immutable/nodes/{n}.{name}"))
    };
    let layout = node("2")?;
    let mut index = Index::new();
    let mut found = (false, false);
    for import in layout
        .split("from\"../chunks/")
        .skip(1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let name = import.split('"').next().unwrap();
        let src = fetch(&format!("/_app/immutable/chunks/{name}"))?;
        if src.contains("script:JSON.parse(") {
            reference(&src, &mut index)?;
            found.0 = true
        }
        if src.contains("Object.assign({\"./guides/") {
            guides(&src, &mut index)?;
            found.1 = true
        }
        if found == (true, true) {
            return Ok(index);
        }
    }
    bail!("Rosemary docs bundle format changed")
}
pub fn run(cmd: Docs) -> Result<()> {
    let dir = config()?;
    let path = dir.join("docs.json");
    let index: Index = if matches!(cmd, Docs::Refresh) || !path.exists() {
        let index = refresh()?;
        fs::create_dir_all(&dir)?;
        let temp = dir.join(format!("docs-{}.tmp", std::process::id()));
        crate::api::private_file(&temp).and_then(|f| Ok(serde_json::to_writer(f, &index)?))?;
        fs::rename(temp, path)?;
        index
    } else {
        serde_json::from_slice(&fs::read(path)?)?
    };
    match cmd {
        Docs::Refresh => println!("Indexed {} topics", index.len()),
        Docs::List => {
            for topic in index.keys() {
                println!("{topic}")
            }
        }
        Docs::Show { topic } => println!(
            "{}",
            index.get(&topic).context("Unknown topic, see docs list")?
        ),
        Docs::Search { query, limit } => {
            let q = query.trim().to_lowercase();
            ensure!(!q.is_empty(), "Empty query");
            let mut hits = Vec::new();
            for (topic, body) in index {
                let title = topic.to_lowercase().contains(&q);
                let line = body.lines().find(|line| line.to_lowercase().contains(&q));
                if title || line.is_some() {
                    let snippet = line
                        .unwrap_or_else(|| {
                            body.lines()
                                .find(|line| line.trim().len() > 2)
                                .unwrap_or("")
                        })
                        .chars()
                        .take(360)
                        .collect::<String>();
                    hits.push((!title,json!({"topic":topic,"url":format!("{SITE}/docs/{topic}"),"snippet":snippet})));
                }
            }
            hits.sort_by_key(|h| h.0);
            print_json(&Value::Array(
                hits.into_iter().take(limit).map(|h| h.1).collect(),
            ))?;
        }
    }
    Ok(())
}

#[test]
fn parse_guides_without_evaluating_code() {
    let mut index = Index::new();
    guides(r#"var a='# First\nIt\'s ok',b="Привет";x=Object.assign({"./guides/start.md":a,"./guides/gui.md":b})"#,&mut index).unwrap();
    assert_eq!(index["guides/start"], "# First\nIt's ok");
    assert_eq!(index["guides/gui"], "Привет");
}
