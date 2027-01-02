//! The sign-ins to remote MCP servers (`extension-mcp-remote` D4, D5, D23,
//! D44): what UZE keeps so that a call carries the operator's credential.
//!
//! A sign-in belongs to one server of one plugin ([`Server`]) and is bound
//! to the URL it was made for. Its tokens go in the machine's secret store,
//! each split so the smallest store holds it; the rest (where it is from,
//! where it is renewed, when it ends) is a record beside them. Neither is
//! in `config.toml`, a receipt or anything a harness reads.
//!
//! No store writes the tokens and the record together, so a sign-in is
//! replaced by generation: the new tokens are written under the next one's
//! names, the record naming it last, and the old ones are deleted after. A
//! reader that saw the record change starts over, and never pairs the
//! tokens of two sign-ins.

use std::{path::Path, time::Duration};

use serde::{Deserialize, Serialize};
use uze_platform::secrets::{self, SecretKey};

use crate::{
    Result, UzeError,
    home::UzeHome,
    persistence::{FileLock, write_atomic_private},
    store::PackageId,
};

/// The longest token kept: past it no server would take the header.
pub const TOKEN_MAX: usize = 16 << 10;

/// The shortest bearer token taken. A shorter one is a word that stands in
/// ordinary text, where hiding it would eat the text and showing it would
/// give it away.
pub const TOKEN_MIN: usize = 16;

/// The most of a value one entry of a store holds. The Credential Manager
/// takes 2560 bytes and a line of `security -i` 4096; one size everywhere
/// means every machine keeps a token the way the tests do.
const PART: usize = 2048;

/// What the operating system's own store lists UZE's entries under.
const SERVICE: &str = "uze";

const LOCK_PATIENCE: Duration = Duration::from_secs(2);

/// How often a held lock is asked for again.
const RETRY: Duration = Duration::from_millis(20);

/// A token, or another value only its server and UZE may see.
#[derive(PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// A bearer token as a header carries one: RFC 9110's `token68`, which
    /// holds nothing that would end a line or a quoted value.
    pub fn bearer(value: &str) -> std::result::Result<Self, &'static str> {
        let body = value.trim_end_matches('=');
        let written = !body.is_empty()
            && body.bytes().all(|byte| {
                byte.is_ascii_alphanumeric()
                    || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'+' | b'/')
            });
        if !written {
            return Err("a token holds letters, digits and `-._~+/=` only");
        }
        match value.len() {
            ..TOKEN_MIN => Err("a token is at least 16 characters"),
            TOKEN_MIN..=TOKEN_MAX => Ok(Self(value.to_owned())),
            _ => Err("a token is at most 16 KiB"),
        }
    }

    /// A value an authorization server gave to be handed back to it: a
    /// refresh token or a client's secret, in RFC 6749's printable ASCII.
    pub fn opaque(value: &str) -> std::result::Result<Self, &'static str> {
        if value.is_empty() || value.len() > TOKEN_MAX {
            return Err("a value of up to 16 KiB");
        }
        if !value.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
            return Err("printable ASCII only");
        }
        Ok(Self(value.to_owned()))
    }

    /// The value itself, for the one request that carries it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

/// The server a sign-in is for: one plugin's, by the name its `mcp.json`
/// gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub plugin: PackageId,
    pub name: String,
}

impl Server {
    /// Its corner of the plugin's sign-ins. A digest, because the name is
    /// any text a JSON key holds and a directory's name is not.
    fn corner(&self) -> String {
        crate::digest::sha256(self.name.as_bytes())[..32].to_owned()
    }
}

/// Where an OAuth sign-in came from and how it goes on.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Authorization {
    pub issuer: String,
    /// The only places the refresh token is ever sent.
    pub token_endpoint: String,
    pub revocation_endpoint: Option<String>,
    pub client_id: String,
    /// Whether the plugin declared that client, rather than UZE registering
    /// it for this sign-in.
    pub client_declared: bool,
    pub scopes: Vec<String>,
    pub expires_at_unix: Option<u64>,
}

/// A sign-in as it is made, before it is kept.
#[derive(Debug)]
pub struct SignIn {
    /// The server's URL as its entry writes it.
    pub url: String,
    /// `None` for a token the operator pasted.
    pub authorization: Option<Authorization>,
    pub access: Secret,
    pub refresh: Option<Secret>,
    pub client_secret: Option<Secret>,
}

/// A sign-in as it is kept.
#[derive(Debug)]
pub struct Connection {
    pub standing: Standing,
    pub url: String,
    pub authorization: Option<Authorization>,
    pub access: Secret,
    pub refresh: Option<Secret>,
    pub client_secret: Option<Secret>,
}

impl Connection {
    /// Whether this sign-in was made for the server as its entry now reads:
    /// at `url`, with the client the entry declares, or with none when it
    /// declares none.
    pub fn is_for(&self, url: &str, declared_client: Option<&str>) -> bool {
        let client = match &self.authorization {
            Some(authorization) => {
                let declared = authorization
                    .client_declared
                    .then_some(authorization.client_id.as_str());
                declared == declared_client
            }
            None => true,
        };
        self.url == url && client
    }

    /// Every value that is to be hidden wherever it is echoed.
    pub fn secrets(&self) -> impl Iterator<Item = &Secret> {
        std::iter::once(&self.access)
            .chain(&self.refresh)
            .chain(&self.client_secret)
    }
}

/// Which sign-in is kept and whether it is usable, told without reading a
/// token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The sign-in the operator made; a renewal keeps it.
    pub sign_in: String,
    generation: u64,
    /// Whether the server refused it past renewing: only another sign-in
    /// makes it usable.
    pub refused: bool,
}

/// What a renewal brought.
#[derive(Debug)]
pub struct Renewed {
    pub access: Secret,
    /// `None` when the server kept the one it was sent.
    pub refresh: Option<Secret>,
    pub expires_at_unix: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize)]
struct ConnectionRecord {
    schema_version: u32,
    /// The server's name, which its directory says only as a digest.
    server: String,
    url: String,
    sign_in: String,
    generation: u64,
    refused: bool,
    authorization: Option<Authorization>,
    /// How many entries each value is split across; zero for none.
    parts: Parts,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
struct Parts {
    access: usize,
    refresh: usize,
    client_secret: usize,
}

/// A record: only the operator's sign-in says it.
impl uze_document::Shaped for ConnectionRecord {
    const SHAPE: u32 = uze_document::FIRST_SHAPE;
    const KIND: &'static str = "sign-in to an MCP server";
}

impl ConnectionRecord {
    fn standing(&self) -> Standing {
        Standing {
            sign_in: self.sign_in.clone(),
            generation: self.generation,
            refused: self.refused,
        }
    }
}

/// What an entry of the secret store holds.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Access,
    Refresh,
    Client,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Access, Self::Refresh, Self::Client];

    fn word(self) -> &'static str {
        match self {
            Self::Access => "access",
            Self::Refresh => "refresh",
            Self::Client => "client",
        }
    }
}

/// One server's corner of the secret store and of `state/`.
struct Corner<'a> {
    home: &'a UzeHome,
    plugin: &'a PackageId,
    name: String,
}

impl<'a> Corner<'a> {
    fn of(home: &'a UzeHome, server: &'a Server) -> Self {
        Self {
            home,
            plugin: &server.plugin,
            name: server.corner(),
        }
    }

    fn record_path(&self) -> std::path::PathBuf {
        self.home.connection_path(self.plugin, &self.name)
    }

    fn record(&self) -> Result<Option<ConnectionRecord>> {
        Ok(uze_document::read::<ConnectionRecord>(&self.record_path())?.record())
    }

    fn write(&self, record: &ConnectionRecord) -> Result<()> {
        write_atomic_private(
            &self.record_path(),
            &serde_json::to_vec_pretty(record).expect("a sign-in's record serializes"),
        )
    }

    fn lock(&self, patience: Duration) -> Result<FileLock> {
        FileLock::acquire(
            &self.home.connection_lock_path(self.plugin, &self.name),
            patience,
            RETRY,
        )
    }

    fn with_entry<T>(
        &self,
        generation: u64,
        kind: Kind,
        part: usize,
        then: impl FnOnce(&SecretKey<'_>) -> std::io::Result<T>,
    ) -> Result<T> {
        let entry = format!("{generation}-{}-{part}", kind.word());
        let file = self
            .home
            .connection_secret_path(self.plugin, &self.name, &entry);
        let account = format!("mcp/{}/{}/{entry}", self.plugin.as_str(), self.name);
        then(&SecretKey {
            service: SERVICE,
            account: &account,
            file: &file,
        })
        .map_err(|source| UzeError::Write { path: file, source })
    }

    /// Keeps `value` across as many entries as it takes, first to last, so
    /// what a killed process left has no gap to hide the rest behind.
    fn store(&self, generation: u64, kind: Kind, value: Option<&Secret>) -> Result<usize> {
        let Some(value) = value else { return Ok(0) };
        let parts = parts_of(value.expose());
        for (at, part) in parts.iter().enumerate() {
            self.with_entry(generation, kind, at, |key| secrets::store(key, part))?;
        }
        Ok(parts.len())
    }

    /// The value kept in `parts` entries, `None` when one is missing.
    fn read(&self, generation: u64, kind: Kind, parts: usize) -> Result<Option<Secret>> {
        let mut value = String::new();
        for part in 0..parts {
            match self.with_entry(generation, kind, part, secrets::read)? {
                Some(text) => value.push_str(&text),
                None => return Ok(None),
            }
        }
        Ok((!value.is_empty()).then_some(Secret(value)))
    }

    /// Deletes every entry of `generation`, however many a process that
    /// did not finish left, last to first so a second attempt finds them.
    fn clear(&self, generation: u64) -> Result<()> {
        for kind in Kind::ALL {
            let mut kept = 0;
            while self
                .with_entry(generation, kind, kept, secrets::read)?
                .is_some()
            {
                kept += 1;
            }
            for part in (0..kept).rev() {
                self.with_entry(generation, kind, part, secrets::delete)?;
            }
        }
        Ok(())
    }

    /// Every generation that can hold an entry beside `generation`: the one
    /// before, whose deletion a killed process never reached, and the one
    /// after, which it never named.
    fn clear_around(&self, generation: u64) -> Result<()> {
        self.clear(generation.saturating_sub(1))?;
        self.clear(generation + 1)
    }

    /// Writes a sign-in whole under the generation after `before`'s.
    fn replace(
        &self,
        before: Option<&ConnectionRecord>,
        mut next: ConnectionRecord,
        values: [Option<&Secret>; 3],
    ) -> Result<()> {
        let was = before.map_or(0, |record| record.generation);
        self.clear_around(was)?;
        next.generation = was + 1;
        let [access, refresh, client] = values;
        next.parts = Parts {
            access: self.store(next.generation, Kind::Access, access)?,
            refresh: self.store(next.generation, Kind::Refresh, refresh)?,
            client_secret: self.store(next.generation, Kind::Client, client)?,
        };
        self.write(&next)?;
        // The sign-in is made; entries a store would not let go of now are
        // found again by the next replacement or sign-out.
        let _ = self.clear(was);
        Ok(())
    }

    /// Deletes the sign-in: its tokens, then the record that says where
    /// they are, so a store that refuses leaves them findable.
    fn forget(&self) -> Result<()> {
        // One this build cannot read names no generation: the first is what
        // there is to try, and the sign-in goes all the same.
        let generation = self
            .record()
            .ok()
            .flatten()
            .map_or(0, |record| record.generation);
        self.clear(generation)?;
        self.clear_around(generation)?;
        remove_file(&self.record_path())
    }
}

/// `value` in stretches an entry holds. Every value kept is ASCII.
fn parts_of(value: &str) -> Vec<&str> {
    value
        .as_bytes()
        .chunks(PART)
        .map(|part| std::str::from_utf8(part).expect("a kept value is ASCII"))
        .collect()
}

fn remove_file(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(UzeError::Write {
            path: path.to_path_buf(),
            source,
        }),
        _ => Ok(()),
    }
}

/// Which sign-in to `server` is kept, `None` when there is none.
pub fn standing(home: &UzeHome, server: &Server) -> Result<Option<Standing>> {
    Ok(Corner::of(home, server)
        .record()?
        .map(|record| record.standing()))
}

/// The sign-in kept for `server`, its tokens read: `None` when there is
/// none, or when a token the record names is missing, which only another
/// sign-in mends.
pub fn read(home: &UzeHome, server: &Server) -> Result<Option<Connection>> {
    let corner = Corner::of(home, server);
    read_between(&corner, || {})
}

/// [`read`], with `between` run after the tokens are read and before the
/// record is read again.
fn read_between(corner: &Corner<'_>, mut between: impl FnMut()) -> Result<Option<Connection>> {
    let mut last = None;
    for _ in 0..2 {
        let Some(record) = corner.record()? else {
            return Ok(None);
        };
        let standing = record.standing();
        let read = |kind, parts| corner.read(standing.generation, kind, parts);
        let access = read(Kind::Access, record.parts.access)?;
        let refresh = read(Kind::Refresh, record.parts.refresh)?;
        let client_secret = read(Kind::Client, record.parts.client_secret)?;
        between();
        let after = corner.record()?.map(|record| record.standing());
        let whole = (record.parts.refresh == 0 || refresh.is_some())
            && (record.parts.client_secret == 0 || client_secret.is_some());
        last = match access {
            Some(access) if whole => Some(Connection {
                standing: standing.clone(),
                url: record.url,
                authorization: record.authorization,
                access,
                refresh,
                client_secret,
            }),
            _ => None,
        };
        if after.as_ref() == Some(&standing) {
            return Ok(last);
        }
        last = None;
    }
    Ok(last)
}

/// Keeps `sign_in` for `server`, in place of any it had.
pub fn keep(home: &UzeHome, server: &Server, sign_in: &SignIn) -> Result<()> {
    let corner = Corner::of(home, server);
    let _held = corner.lock(LOCK_PATIENCE)?;
    let before = match uze_document::read::<ConnectionRecord>(&corner.record_path()) {
        Ok(carried) => carried.record(),
        Err(reason) if uze_document::may_be_set_aside(&reason) => {
            uze_document::set_aside(
                &corner.record_path(),
                <ConnectionRecord as uze_document::Shaped>::KIND,
                &reason,
            )?;
            None
        }
        Err(reason) => return Err(reason.into()),
    };
    let record = ConnectionRecord {
        schema_version: <ConnectionRecord as uze_document::Shaped>::SHAPE,
        server: server.name.clone(),
        url: sign_in.url.clone(),
        sign_in: uze_platform::secret::token().map_err(|source| UzeError::Write {
            path: corner.record_path(),
            source,
        })?,
        generation: 0,
        refused: false,
        authorization: sign_in.authorization.clone(),
        parts: Parts::default(),
    };
    corner.replace(
        before.as_ref(),
        record,
        [
            Some(&sign_in.access),
            sign_in.refresh.as_ref(),
            sign_in.client_secret.as_ref(),
        ],
    )
}

/// Forgets the sign-in to `server`; none kept is not an error.
pub fn forget(home: &UzeHome, server: &Server) -> Result<()> {
    let corner = Corner::of(home, server);
    if !corner.record_path().exists() {
        return Ok(());
    }
    let _held = corner.lock(LOCK_PATIENCE)?;
    corner.forget()
}

/// Forgets every sign-in to a server of `plugin`, as it leaves the machine.
pub fn forget_plugin(home: &UzeHome, plugin: &PackageId) -> Result<()> {
    let dir = home.plugin_connections_dir(plugin);
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => return Err(UzeError::Read { path: dir, source }),
    };
    for entry in entries.flatten() {
        let corner = Corner {
            home,
            plugin,
            name: entry.file_name().to_string_lossy().into_owned(),
        };
        let _held = corner.lock(LOCK_PATIENCE)?;
        corner.forget()?;
    }
    std::fs::remove_dir_all(&dir).map_err(|source| UzeError::Write { path: dir, source })
}

/// Marks the sign-in `standing` says as refused by its server, unless it was
/// renewed or replaced since.
pub fn refuse(home: &UzeHome, server: &Server, standing: &Standing) -> Result<()> {
    let corner = Corner::of(home, server);
    let _held = corner.lock(LOCK_PATIENCE)?;
    match corner.record()? {
        Some(mut record) if record.standing() == *standing => {
            record.refused = true;
            corner.write(&record)
        }
        _ => Ok(()),
    }
}

/// The sign-in to one server, held so that nothing else renews, replaces or
/// forgets it: across every `uze` process of the machine.
pub struct HeldConnection<'a> {
    corner: Corner<'a>,
    _held: FileLock,
}

/// Holds `server`'s sign-in, waiting up to `patience` for whoever has it.
pub fn hold<'a>(
    home: &'a UzeHome,
    server: &'a Server,
    patience: Duration,
) -> Result<HeldConnection<'a>> {
    let corner = Corner::of(home, server);
    let held = corner.lock(patience)?;
    Ok(HeldConnection {
        corner,
        _held: held,
    })
}

impl HeldConnection<'_> {
    /// The sign-in as it is now, which may not be what it was before the
    /// wait.
    pub fn read(&self) -> Result<Option<Connection>> {
        read_between(&self.corner, || {})
    }

    /// Keeps what renewing `connection`, read from here, brought.
    pub fn renew(&self, connection: &Connection, renewed: &Renewed) -> Result<()> {
        let Some(before) = self.corner.record()? else {
            return Ok(());
        };
        let next = ConnectionRecord {
            schema_version: before.schema_version,
            server: before.server.clone(),
            url: before.url.clone(),
            sign_in: before.sign_in.clone(),
            generation: before.generation,
            refused: false,
            authorization: before
                .authorization
                .clone()
                .map(|authorization| Authorization {
                    expires_at_unix: renewed.expires_at_unix,
                    ..authorization
                }),
            parts: Parts::default(),
        };
        self.corner.replace(
            Some(&before),
            next,
            [
                Some(&renewed.access),
                renewed.refresh.as_ref().or(connection.refresh.as_ref()),
                connection.client_secret.as_ref(),
            ],
        )
    }

    /// Ends the sign-in: the authorization server will not renew it.
    pub fn end(&self) -> Result<()> {
        self.corner.forget()
    }
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<ConnectionRecord>(file!())
}

#[cfg(test)]
mod tests;
