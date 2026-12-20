use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder, Response},
    header,
};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const SITE: &str = "https://rosemary.meek-dev.com";

pub fn config() -> Result<PathBuf> {
    Ok(env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .context("Set HOME or XDG_CONFIG_HOME")?
        .join("rosemary-cli"))
}

pub fn private_file(path: &Path) -> Result<File> {
    let mut opts = File::options();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
        .with_context(|| format!("Cannot create {} (will not overwrite)", path.display()))
}

pub fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("rosemary-cli/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(180))
        .build()?)
}

pub struct Api {
    client: Client,
    base: Url,
}
impl Api {
    pub fn new(token: &str) -> Result<Self> {
        ensure!(!token.trim().is_empty(), "Empty token");
        let mut headers = header::HeaderMap::new();
        let mut auth = header::HeaderValue::from_str(&format!("Bearer {}", token.trim()))
            .context("Invalid token format")?;
        auth.set_sensitive(true);
        headers.insert(header::AUTHORIZATION, auth);
        let client = Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(300))
            .build()?;
        Ok(Self {
            client,
            base: Url::parse(&format!("{SITE}/api/"))?,
        })
    }
    pub fn load() -> Result<Self> {
        let token = match env::var("ROSEMARY_TOKEN") {
            Ok(t) => t,
            Err(_) => fs::read_to_string(config()?.join("token"))
                .context("Run rosemary-cli login or set ROSEMARY_TOKEN")?,
        };
        Self::new(&token)
    }
    pub fn req(&self, method: &str, path: &str) -> Result<RequestBuilder> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .unwrap()
            .pop_if_empty()
            .extend(parts(path)?);
        Ok(self.client.request(method.parse::<reqwest::Method>()?, url))
    }
    pub fn get(&self, path: &str) -> Result<Value> {
        json(self.req("GET", path)?)
    }
}

pub fn parts(path: &str) -> Result<Vec<&str>> {
    let v: Vec<_> = path.split('/').collect();
    ensure!(
        !path.contains('\\')
            && !path.chars().any(char::is_control)
            && v.iter().all(|s| !matches!(*s, "" | "." | "..")),
        "Expected a relative path without empty, . or .. segments"
    );
    Ok(v)
}
pub fn id(s: &str) -> Result<&str> {
    ensure!(parts(s)?.len() == 1, "Expected a single ID");
    Ok(s)
}
pub fn send(req: RequestBuilder) -> Result<Response> {
    let r = req.send()?;
    let status = r.status();
    if !status.is_success() {
        let data = r.json::<Value>().unwrap_or_default();
        let msg = data["detail"]
            .as_str()
            .or_else(|| data["detail"][0]["msg"].as_str())
            .unwrap_or("Request failed");
        bail!("HTTP {status} — {msg}")
    }
    Ok(r)
}
pub fn json(req: RequestBuilder) -> Result<Value> {
    let bytes = send(req)?.bytes()?;
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&bytes).context("Expected JSON from Rosemary")
}
pub fn download(req: RequestBuilder, out: Option<PathBuf>) -> Result<()> {
    let mut r = send(req)?;
    if let Some(etag) = r.headers().get(header::ETAG) {
        eprintln!("ETag: {}", etag.to_str()?);
    }
    if let Some(path) = out {
        let mut f = private_file(&path)?;
        if let Err(e) = r.copy_to(&mut f) {
            let _ = fs::remove_file(path);
            return Err(e.into());
        }
        f.flush()?;
    } else {
        io::copy(&mut r, &mut io::stdout().lock())?;
    }
    Ok(())
}
pub fn print_json(data: &Value) -> Result<()> {
    writeln!(
        io::stdout().lock(),
        "{}",
        serde_json::to_string_pretty(data)?
    )?;
    Ok(())
}

#[cfg(test)]
impl Api {
    pub fn mock(address: std::net::SocketAddr) -> Self {
        let mut api = Self::new("mock-token").unwrap();
        api.base = Url::parse(&format!("http://{address}/api/")).unwrap();
        api
    }
}
