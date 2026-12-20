mod api;
mod docs;
use anyhow::{Context, Result, bail, ensure};
use api::*;
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
};

#[derive(Parser)]
#[command(version, about = "Manage Rosemary projects, draft files and releases")]
struct Cli {
    /// Project UUID or exact name (defaults to ROSEMARY_PROJECT)
    #[arg(short, long, global = true)]
    project: Option<String>,
    /// Confirm destructive operation
    #[arg(long, global = true)]
    yes: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Open the Rosemary account page and save a verified token
    Login {
        /// Print the token page URL instead of opening a browser
        #[arg(long, visible_alias = "headles")]
        headless: bool,
        /// Read one token from stdin without opening a browser
        #[arg(long)]
        stdin: bool,
    },
    /// Forget the local token
    Logout,
    Whoami,
    Limits,
    #[command(subcommand)]
    Docs(docs::Docs),
    #[command(subcommand)]
    Project(Project),
    #[command(subcommand)]
    Key(Key),
    #[command(subcommand)]
    File(Files),
    /// List draft or version paths and hashes
    Tree {
        #[arg(long)]
        version: Option<u32>,
        #[arg(long)]
        prefix: Option<String>,
        #[arg(long)]
        paths: bool,
    },
    /// Compare draft with live or --base, optionally compare two versions
    Diff {
        #[arg(long)]
        base: Option<u32>,
        #[arg(long)]
        target: Option<u32>,
    },
    /// Validate the draft
    Check,
    /// Publish the remote draft as a new version
    #[command(alias = "publish")]
    Deploy {
        #[arg(short, long)]
        message: String,
        #[arg(long)]
        at: Option<String>,
    },
    Unschedule,
    /// List deployment commits
    #[command(alias = "commits")]
    History,
    /// Inspect one deployment including its file manifest
    Version {
        number: u32,
    },
    Label {
        number: u32,
        label: String,
    },
    /// Switch live to an existing version
    Rollback {
        number: u32,
    },
    Pack {
        number: u32,
        output: PathBuf,
    },
    Archive {
        output: PathBuf,
        #[arg(long)]
        version: Option<u32>,
    },
}
#[derive(Subcommand)]
enum Project {
    List {
        #[arg(long)]
        trash: bool,
        #[arg(long)]
        search: Option<String>,
    },
    Create {
        name: String,
        #[arg(long,default_value="luau",value_parser=["luau","java","skript"])]
        language: String,
    },
    Import {
        name: String,
        zip: PathBuf,
    },
    Show,
    Duplicate {
        name: String,
    },
    Delete,
    Restore,
    Activity,
    Report,
    Update {
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        pinned: Option<bool>,
        #[arg(long)]
        archived: Option<bool>,
        #[arg(long)]
        keep_versions: Option<u32>,
        #[arg(long)]
        webhook_stdin: bool,
    },
    Thumbnail {
        output: PathBuf,
    },
    SetThumbnail {
        png: PathBuf,
    },
    ClearThumbnail,
    Share {
        #[arg(long)]
        remix: bool,
    },
    Unshare,
    Transfer {
        email: String,
    },
    CancelTransfer,
    Transfers,
    Accept,
    Decline,
}
#[derive(Subcommand)]
enum Files {
    /// Stream exact bytes or save to a new file
    Read {
        path: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        version: Option<u32>,
    },
    /// Create or replace a file from a local path or stdin (-)
    #[command(alias = "upload", alias = "edit")]
    Write {
        path: String,
        source: PathBuf,
        #[arg(long)]
        if_match: Option<String>,
    },
    Move {
        from: String,
        to: String,
    },
    Delete {
        #[arg(required = true)]
        paths: Vec<String>,
        #[arg(long)]
        backup: Option<PathBuf>,
    },
    /// Merge a local zip into the remote draft
    UploadZip {
        zip: PathBuf,
    },
    /// Extract a zip already in the project
    Unzip {
        path: String,
    },
    /// Download selected files as a zip
    Download {
        output: PathBuf,
        #[arg(required = true)]
        paths: Vec<String>,
    },
    Preview {
        #[arg(value_parser=["world","shader"])]
        kind: String,
        path: String,
        output: PathBuf,
    },
}
#[derive(Subcommand)]
enum Key {
    List {
        #[arg(long)]
        search: Option<String>,
    },
    /// Store the one-time server key in a new private file
    Create {
        name: String,
        #[arg(short, long)]
        output: PathBuf,
    },
    Rotate {
        id: String,
        #[arg(short, long)]
        output: PathBuf,
    },
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        pinned_version: Option<u32>,
    },
    Delete {
        id: String,
    },
    Live {
        id: String,
        #[arg(long, default_value_t = 0)]
        after: u64,
    },
    Command {
        id: String,
        #[arg(value_parser=["run","reload","rebuild"])]
        what: String,
        text: Option<String>,
    },
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Cmd::Docs(cmd) => docs::run(cmd),
        Cmd::Login { stdin, headless } => {
            let url = format!("{SITE}/account");
            if headless || (!stdin && webbrowser::open(&url).is_err()) {
                println!("{url}");
            }
            if !stdin {
                eprintln!("Select Where you're signed in → Create token.");
                if !io::stdin().is_terminal() {
                    eprintln!(
                        "No token saved. Run rosemary-cli login in a terminal or use --stdin."
                    );
                    return Ok(());
                }
            }
            let token = if stdin {
                let mut t = String::new();
                io::stdin().read_line(&mut t)?;
                t
            } else {
                rpassword::prompt_password("Rosemary account token: ")?
            };
            Api::new(&token)?.get("auth/me")?;
            let dir = config()?;
            fs::create_dir_all(&dir)?;
            let mut f = private_file(&dir.join("token"))?;
            f.write_all(token.trim().as_bytes())?;
            eprintln!("Token saved");
            Ok(())
        }
        Cmd::Logout => {
            fs::remove_file(config()?.join("token"))?;
            Ok(())
        }
        _ => execute(&Api::load()?, cli),
    }
}
fn confirm(yes: bool) -> Result<()> {
    ensure!(yes, "Confirm with --yes");
    Ok(())
}
fn filtered(mut data: Value, search: Option<String>) -> Result<Value> {
    if let Some(q) = search {
        let q = q.to_lowercase();
        data.as_array_mut().context("Expected list")?.retain(|v| {
            ["id", "name", "note", "hint", "description"]
                .iter()
                .any(|k| v[k].as_str().is_some_and(|s| s.to_lowercase().contains(&q)))
        })
    }
    Ok(data)
}
fn patch(req: reqwest::blocking::RequestBuilder, mut v: Value) -> Result<Value> {
    let fields = v.as_object_mut().unwrap();
    fields.retain(|_, val| !val.is_null());
    ensure!(!fields.is_empty(), "Choose at least one field");
    json(req.json(&v))
}
fn resolve(api: &Api, project: Option<String>, trash: bool) -> Result<String> {
    let p = project
        .or_else(|| std::env::var("ROSEMARY_PROJECT").ok())
        .context("Specify -p NAME or -p UUID")?;
    id(&p)?;
    if p.len() == 36 && p.as_bytes()[8] == b'-' {
        return Ok(p);
    }
    let list = json(api.req("GET", "projects")?.query(&[("trash", trash)]))?;
    let mut found = list
        .as_array()
        .context("Invalid projects")?
        .iter()
        .filter(|v| v["name"] == p);
    let project = found
        .next()
        .context("Project not found (use UUID for incoming transfers)")?;
    ensure!(found.next().is_none(), "Ambiguous project, use UUID");
    Ok(id(project["id"].as_str().context("Missing project ID")?)?.into())
}
fn execute(api: &Api, cli: Cli) -> Result<()> {
    use crate::Project as P;
    use Cmd::*;
    let yes = cli.yes;
    let request = |method, path: &str| api.req(method, path);
    let result = match cli.command {
        Whoami => api.get("auth/me")?,
        Limits => api.get("auth/limits")?,
        Project(P::List { trash, search }) => filtered(
            json(request("GET", "projects")?.query(&[("trash", trash)]))?,
            search,
        )?,
        Project(P::Create { name, language }) => {
            json(request("POST", "projects")?.json(&json!({ "name":name,"language":language })))?
        }
        Project(P::Import { name, zip }) => json(
            request("POST", "projects/import")?
                .query(&[("name", name)])
                .header("Content-Type", "application/zip")
                .body(fs::File::open(zip)?),
        )?,
        Project(P::Transfers) => api.get("transfers")?,
        cmd => {
            let pid = resolve(api, cli.project, matches!(cmd, Project(P::Restore)))?;
            let root = format!("projects/{pid}");
            let req = |m, path: &str| api.req(m, &format!("{root}/{path}"));
            let get = |path: &str| json(req("GET", path)?);
            let manifest = |v: Option<u32>| -> Result<Value> {
                match v {
                    Some(n) => Ok(get(&format!("versions/{n}"))?["files"].take()),
                    None => get("files"),
                }
            };
            match cmd {
                Project(p) => match p {
                    P::Show => api.get(&root)?,
                    P::Activity => get("activity")?,
                    P::Report => get("report")?,
                    P::Duplicate { name } => {
                        json(req("POST", "duplicate")?.json(&json!({"name":name})))?
                    }
                    P::Delete => {
                        confirm(yes)?;
                        json(request("DELETE", &root)?)?
                    }
                    P::Restore => json(req("POST", "restore")?)?,
                    P::Update {
                        name,
                        description,
                        pinned,
                        archived,
                        keep_versions,
                        webhook_stdin,
                    } => {
                        let webhook = if webhook_stdin {
                            let mut line = String::new();
                            io::stdin().read_line(&mut line)?;
                            Some(line.trim().to_owned())
                        } else {
                            None
                        };
                        patch(
                            request("PATCH", &root)?,
                            json!({"name":name,"description":description,"pinned":pinned,"archived":archived,"keep_versions":keep_versions,"webhook":webhook}),
                        )?
                    }
                    P::Thumbnail { output } => {
                        return download(req("GET", "thumbnail")?, Some(output));
                    }
                    P::SetThumbnail { png } => json(
                        req("PUT", "thumbnail")?
                            .header("Content-Type", "image/png")
                            .body(fs::File::open(png)?),
                    )?,
                    P::ClearThumbnail => {
                        confirm(yes)?;
                        json(req("DELETE", "thumbnail")?)?
                    }
                    P::Share { remix } => json(req("PUT", "share")?.json(&json!({"remix":remix})))?,
                    P::Unshare => {
                        confirm(yes)?;
                        json(req("DELETE", "share")?)?
                    }
                    P::Transfer { email } => {
                        confirm(yes)?;
                        json(req("PUT", "transfer")?.json(&json!({"email":email})))?
                    }
                    P::CancelTransfer => {
                        confirm(yes)?;
                        json(req("DELETE", "transfer")?)?
                    }
                    P::Accept => {
                        confirm(yes)?;
                        json(request("POST", &format!("transfers/{pid}/accept"))?)?
                    }
                    P::Decline => {
                        confirm(yes)?;
                        json(request("DELETE", &format!("transfers/{pid}"))?)?
                    }
                    _ => unreachable!(),
                },
                Tree {
                    version,
                    prefix,
                    paths,
                } => {
                    let mut data = manifest(version)?;
                    let files = data.as_array_mut().context("Invalid manifest")?;
                    files.retain(|v| {
                        v["path"]
                            .as_str()
                            .is_some_and(|p| p.starts_with(prefix.as_deref().unwrap_or("")))
                    });
                    files.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
                    if paths {
                        for v in files {
                            println!("{}", v["path"].as_str().unwrap())
                        }
                        return Ok(());
                    }
                    data
                }
                Diff { base, target } => {
                    let base = match base {
                        Some(n) => Some(n),
                        None => api.get(&root)?["live_version"].as_u64().map(|n| n as u32),
                    };
                    let before = if base.is_some() {
                        manifest(base)?
                    } else {
                        json!([])
                    };
                    diff(&before, &manifest(target)?)?
                }
                Check => {
                    let v = json(req("POST", "check")?)?;
                    print_json(&v)?;
                    ensure!(
                        v["problems"].as_array().is_some_and(Vec::is_empty),
                        "Draft validation failed"
                    );
                    return Ok(());
                }
                Deploy { message, at } => {
                    ensure!(!message.trim().is_empty(), "Empty deployment message");
                    if let Some(at) = at {
                        json(req("PUT", "schedule")?.json(&json!({"message":message,"at":at})))?
                    } else {
                        let v = json(req("POST", "versions")?.json(&json!({"message":message})))?;
                        print_json(&v)?;
                        ensure!(v["status"] == "ready", "Build not ready, inspect history");
                        return Ok(());
                    }
                }
                Unschedule => {
                    confirm(yes)?;
                    json(req("DELETE", "schedule")?)?
                }
                History => get("versions")?,
                Version { number } => get(&format!("versions/{number}"))?,
                Label { number, label } => json(
                    req("PATCH", &format!("versions/{number}"))?.json(&json!({"label":label})),
                )?,
                Rollback { number } => {
                    confirm(yes)?;
                    json(req("POST", &format!("versions/{number}/live"))?)?
                }
                Pack { number, output } => {
                    return download(
                        req("GET", &format!("versions/{number}/pack"))?,
                        Some(output),
                    );
                }
                Archive { output, version } => {
                    return download(
                        req("GET", "archive")?.query(&[("version", version)]),
                        Some(output),
                    );
                }
                File(f) => return files(api, &root, f, yes),
                Key(k) => keys(api, &root, k, yes)?,
                _ => unreachable!(),
            }
        }
    };
    print_json(&result)
}

fn diff(old: &Value, new: &Value) -> Result<Value> {
    fn index(v: &Value) -> Result<BTreeMap<&str, &str>> {
        v.as_array()
            .context("Expected files")?
            .iter()
            .map(|f| {
                Ok((
                    f["path"].as_str().context("Missing path")?,
                    f["sha256"].as_str().context("Missing hash")?,
                ))
            })
            .collect()
    }
    let a = index(old)?;
    let b = index(new)?;
    let mut changes = BTreeMap::new();
    for path in a.keys().chain(b.keys()) {
        let kind = match (a.get(path), b.get(path)) {
            (None, Some(_)) => "added",
            (Some(_), None) => "deleted",
            (x, y) if x != y => "modified",
            _ => continue,
        };
        changes.insert(path, kind);
    }
    Ok(json!(changes))
}

fn files(api: &Api, root: &str, cmd: Files, yes: bool) -> Result<()> {
    use Files::*;
    let req = |m, p: &str| api.req(m, &format!("{root}/{p}"));
    let result = match cmd {
        Read {
            path,
            version,
            output,
        } => {
            let prefix = version
                .map(|v| format!("versions/{v}/"))
                .unwrap_or_default();
            return download(req("GET", &format!("{prefix}files/{path}"))?, output);
        }
        Write {
            path,
            source,
            if_match,
        } => {
            let mut r = req("PUT", &format!("files/{path}"))?
                .header("Content-Type", "application/octet-stream");
            if let Some(tag) = if_match {
                ensure!(!tag.is_empty(), "Empty ETag");
                r = r.header("If-Match", tag)
            }
            if source.as_os_str() == "-" {
                let mut bytes = Vec::new();
                io::stdin().read_to_end(&mut bytes)?;
                r = r.body(bytes)
            } else {
                r = r.body(fs::File::open(source)?)
            }
            json(r)?
        }
        Move { from, to } => {
            parts(&from)?;
            parts(&to)?;
            json(req("POST", "move")?.json(&json!({"moves":[[from,to]]})))?
        }
        Delete { paths, backup } => {
            confirm(yes)?;
            for p in &paths {
                parts(p)?;
            }
            let mut out = backup.as_deref().map(private_file).transpose()?;
            let mut response = send(req("POST", "remove")?.json(&json!({"paths":paths})))?;
            if let Some(f) = &mut out {
                response.copy_to(f)?;
            }
            json!({"removed":paths,"backup":backup})
        }
        UploadZip { zip } => json(
            req("POST", "upload")?
                .header("Content-Type", "application/zip")
                .body(fs::File::open(zip)?),
        )?,
        Unzip { path } => {
            parts(&path)?;
            json(req("POST", "unzip")?.json(&json!({"path":path})))?
        }
        Download { output, paths } => {
            for p in &paths {
                parts(p)?;
            }
            return download(
                req("POST", "read")?.json(&json!({"paths":paths})),
                Some(output),
            );
        }
        Preview { kind, path, output } => {
            return download(req("GET", &format!("preview/{kind}/{path}"))?, Some(output));
        }
    };
    print_json(&result)
}

fn keys(api: &Api, root: &str, cmd: Key, yes: bool) -> Result<Value> {
    use Key::*;
    let base = format!("{root}/keys");
    let req = |m, k: &str, suffix: &str| api.req(m, &format!("{base}/{}{suffix}", id(k)?));
    let save = |request, output: PathBuf| -> Result<Value> {
        let mut file = private_file(&output)?;
        let mut data = match json(request) {
            Ok(v) => v,
            Err(err) => {
                let _ = fs::remove_file(output);
                return Err(err);
            }
        };
        let key = data["key"].take();
        file.write_all(key.as_str().context("Missing key")?.as_bytes())?;
        file.sync_all()?;
        data.as_object_mut().unwrap().remove("key");
        Ok(data)
    };
    match cmd {
        List { search } => filtered(api.get(&base)?, search),
        Create { name, output } => {
            save(api.req("POST", &base)?.json(&json!({"name":name})), output)
        }
        Rotate { id, output } => {
            confirm(yes)?;
            save(req("POST", &id, "/rotate")?, output)
        }
        Update {
            id,
            name,
            note,
            pinned_version,
        } => patch(
            req("PATCH", &id, "")?,
            json!({"name":name,"note":note,"pinned_version":pinned_version}),
        ),
        Delete { id } => {
            confirm(yes)?;
            json(req("DELETE", &id, "")?)
        }
        Live { id, after } => json(req("GET", &id, "/live")?.query(&[("after", after)])),
        Command { id, what, text } => {
            confirm(yes)?;
            let text = text.unwrap_or_default();
            if (what == "run") == text.trim().is_empty() {
                bail!("Supply command text only for run")
            };
            json(req("POST", &id, "/command")?.json(&json!({"what":what,"text":text})))
        }
    }
}

#[cfg(test)]
mod tests;
