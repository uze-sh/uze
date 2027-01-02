//! The remote services UZE signs in to and calls, on loopback: nobody signs
//! in, and nothing leaves this machine.
//!
//! A [`Market`] is one listener serving many hosts by name, as the services
//! it stands in for do: [`McpServer`]s in the shapes vendors give them, and
//! the [`AuthorizationServer`] some of them send the operator to. The
//! product names them as it names the real ones, `https://<host>/...`, and
//! reaches them through [`Market::curl`]: a `curl` in place of the system's
//! that takes the same arguments and the same standard input, and connects
//! every name to this listener without TLS. So the product's own rule,
//! `https` only, is in every argument line a test reads back, and nothing in
//! the product knows of a stand-in.

use std::{
    collections::HashMap,
    io::{BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use crate::http::{Request, read_request};

mod authorization;
mod server;

pub use authorization::{AuthorizationServer, Issued, Knobs as AuthorizationKnobs};
pub use server::{Admission, Ending, Knobs as ServerKnobs, McpServer, Received};

/// What a host answers a request with.
#[derive(Clone, Debug)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

/// How an answer's body is sent.
#[derive(Clone, Debug)]
pub enum Body {
    Whole(Vec<u8>),
    /// Sent a few bytes at a time, then ended as said.
    Stream(Vec<u8>, Ending),
}

impl Answer {
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Body::Whole(Vec::new()),
        }
    }

    pub fn json(status: u16, value: &serde_json::Value) -> Self {
        Self {
            body: Body::Whole(value.to_string().into_bytes()),
            ..Self::empty(status).with("Content-Type", "application/json")
        }
    }

    pub fn redirect(status: u16, location: &str) -> Self {
        Self::empty(status).with("Location", location)
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

/// What answers for a host.
pub trait Site: Send + Sync {
    /// Answers `request`, or `None` where this site serves nothing at its
    /// path.
    fn answer(&self, request: &Request) -> Option<Answer>;
}

type Sites = Arc<Mutex<HashMap<String, Vec<Arc<dyn Site>>>>>;

/// Hosts served by name on one loopback port the system picked.
pub struct Market {
    address: SocketAddr,
    sites: Sites,
    stop: Arc<AtomicBool>,
}

impl Default for Market {
    fn default() -> Self {
        Self::open()
    }
}

impl Market {
    pub fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let address = listener.local_addr().expect("a bound address");
        let sites = Sites::default();
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (sites, stop) = (Arc::clone(&sites), Arc::clone(&stop));
            thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let sites = Arc::clone(&sites);
                    thread::spawn(move || {
                        let _ = serve(stream, &sites);
                    });
                }
            });
        }
        Self {
            address,
            sites,
            stop,
        }
    }

    /// Serves `site` at `host`, beside what is served there: a vendor's
    /// server and its authorization server often share one.
    pub fn serve(&self, host: &str, site: Arc<dyn Site>) {
        lock(&self.sites)
            .entry(host.to_owned())
            .or_default()
            .push(site);
    }

    /// What a browser is answered at `url`, redirects not followed: the
    /// status and the `Location`.
    pub fn browse(&self, url: &str) -> (u16, Option<String>) {
        let rest = url.strip_prefix("https://").expect("an https URL");
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let mut stream = TcpStream::connect(self.address).expect("the market is open");
        write!(
            stream,
            "GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .expect("sent");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("answered");
        let head = answer.split("\r\n\r\n").next().unwrap_or_default();
        let status = head
            .split(' ')
            .nth(1)
            .and_then(|status| status.parse().ok());
        let location = head
            .lines()
            .find_map(|line| line.strip_prefix("Location: "))
            .map(str::to_owned);
        (status.expect("a status"), location)
    }

    /// Writes into `directory` the `curl` that reaches this market.
    pub fn curl(&self, directory: &Path) -> StandInCurl {
        let (path, args, environment) = (
            directory.join("curl"),
            directory.join("curl-args"),
            directory.join("curl-environment"),
        );
        let script = format!(
            "#!/bin/sh\n\
             printf '%s\\n' \"$@\" >> '{args}'\n\
             env >> '{environment}'\n\
             left=$#\n\
             while [ $left -gt 0 ]; do\n\
             \x20 arg=$1; shift; left=$((left - 1))\n\
             \x20 case \"$arg\" in\n\
             \x20   =https) arg='=http' ;;\n\
             \x20   https://*) arg=\"http://${{arg#https://}}\" ;;\n\
             \x20   http://*) echo 'not https' >&2; exit 1 ;;\n\
             \x20 esac\n\
             \x20 set -- \"$@\" \"$arg\"\n\
             done\n\
             exec '{curl}' \"$@\" --noproxy '*' --connect-to '::127.0.0.1:{port}'\n",
            args = args.display(),
            environment = environment.display(),
            curl = uze_platform::tools::system_program("curl").display(),
            port = self.address.port(),
        );
        crate::process::install_executable(&path, script.as_bytes());
        StandInCurl {
            path,
            args,
            environment,
        }
    }
}

impl Drop for Market {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
    }
}

/// The `curl` of [`Market::curl`]: a POSIX `sh` script, so a test that runs
/// it is a Unix one.
#[derive(Clone, Debug)]
pub struct StandInCurl {
    pub path: PathBuf,
    args: PathBuf,
    environment: PathBuf,
}

impl StandInCurl {
    /// Every argument of every run, one a line, as the product passed them.
    pub fn args(&self) -> String {
        std::fs::read_to_string(&self.args).unwrap_or_default()
    }

    /// The environment of every run.
    pub fn environment(&self) -> String {
        std::fs::read_to_string(&self.environment).unwrap_or_default()
    }
}

fn serve(stream: TcpStream, sites: &Sites) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let request = read_request(&mut reader)?;
    let host = request.header("Host").unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    let served = lock(sites).get(host).cloned().unwrap_or_default();
    let answer = served
        .iter()
        .find_map(|site| site.answer(&request))
        .unwrap_or_else(|| Answer::empty(404));
    send(stream, &answer)
}

fn send(mut stream: TcpStream, answer: &Answer) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {} Stand-in\r\n", answer.status)?;
    for (name, value) in &answer.headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    match &answer.body {
        Body::Whole(body) => {
            write!(
                stream,
                "Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )?;
            stream.write_all(body)?;
        }
        Body::Stream(body, ending) => {
            write!(
                stream,
                "Transfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
            )?;
            for piece in body.chunks(7) {
                write!(stream, "{:x}\r\n", piece.len())?;
                stream.write_all(piece)?;
                stream.write_all(b"\r\n")?;
                stream.flush()?;
            }
            match ending {
                Ending::Closes => stream.write_all(b"0\r\n\r\n")?,
                Ending::Breaks => {}
                // Until the client is the one to go.
                Ending::Holds => while stream.read(&mut [0; 64])? > 0 {},
            }
        }
    }
    stream.shutdown(Shutdown::Both)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A value nobody can guess, told from another kind's by its prefix.
fn minted(prefix: &str) -> String {
    let value = uze_platform::secret::token().expect("the system's generator");
    format!("{prefix}-{}", &value[..32])
}

#[cfg(test)]
mod tests;
