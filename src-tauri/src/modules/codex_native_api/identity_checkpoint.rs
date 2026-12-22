//! Durable accepted history, independent of the bounded optional hot cache.
//! Wire items are content-addressed within a caller and compressed losslessly;
//! a response stores only an ordered manifest instead of duplicating its prefix.
use super::*;

pub(super) struct Metadata {
    pub thread: String,
    pub account: String,
    pub parameters: Option<String>,
}

pub(in crate::modules::codex_native_api::identity) struct Encoded {
    manifest: String,
    chunks: Vec<(String, Vec<u8>)>,
    parameters: Option<String>,
    hot: Option<String>,
    bytes: usize,
}

pub(super) fn initialize(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS native_rebuild_history_v1 (
           caller TEXT NOT NULL, response TEXT NOT NULL, thread TEXT NOT NULL,
           account TEXT NOT NULL, generation TEXT NOT NULL, manifest TEXT NOT NULL,
           parameters TEXT, created INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(caller,response));
         CREATE TABLE IF NOT EXISTS native_rebuild_items_v1 (
           caller TEXT NOT NULL, digest TEXT NOT NULL, body BLOB NOT NULL,
           PRIMARY KEY(caller,digest));",
    )?;
    super::super::maintenance::ensure_created_column(connection, "native_rebuild_history_v1")
}

/// Prefer an existing legacy/hot record, including its missing or invalid
/// parameter manifest. Archival fallback must not conceal inconsistent evidence.
pub(super) fn metadata(
    connection: &Connection,
    caller: &str,
    response: &str,
) -> Result<Option<Metadata>, ServiceError> {
    connection.query_row(
        "SELECT thread,account,parameters FROM (
           SELECT thread,account,parameters,0 AS priority FROM native_rebuild_checkpoints_v1 WHERE caller=?1 AND response=?2
           UNION ALL SELECT thread,account,parameters,1 AS priority FROM native_rebuild_history_v1 WHERE caller=?1 AND response=?2)
         ORDER BY priority LIMIT 1",
        params![caller,response],
        |row| Ok(Metadata { thread: row.get(0)?, account: row.get(1)?, parameters: row.get(2)? }),
    ).optional().map_err(storage)
}

pub(super) fn transcript(
    connection: &Connection,
    caller: &str,
    thread: Option<&str>,
    response: &str,
) -> Result<Option<Vec<Value>>, ServiceError> {
    let raw: Option<String> = connection.query_row(
        "SELECT transcript FROM native_rebuild_checkpoints_v1 WHERE caller=?1 AND response=?2 AND (?3 IS NULL OR thread=?3)",
        params![caller,response,thread], |row| row.get(0),
    ).optional().map_err(storage)?;
    if let Some(raw) = raw {
        return serde_json::from_str(&raw).map(Some).map_err(storage);
    }
    let raw: Option<String> = connection.query_row(
        "SELECT manifest FROM native_rebuild_history_v1 WHERE caller=?1 AND response=?2 AND (?3 IS NULL OR thread=?3)",
        params![caller,response,thread], |row| row.get(0),
    ).optional().map_err(storage)?;
    let Some(raw) = raw else {
        return Ok(None);
    };
    decode_manifest(connection, caller, &raw).map(Some)
}

pub fn decode_manifest(
    connection: &Connection,
    caller: &str,
    raw: &str,
) -> Result<Vec<Value>, ServiceError> {
    let manifest: Vec<String> = serde_json::from_str(&raw).map_err(storage)?;
    let mut result = Vec::with_capacity(manifest.len());
    let mut query = connection
        .prepare_cached("SELECT body FROM native_rebuild_items_v1 WHERE caller=?1 AND digest=?2")
        .map_err(storage)?;
    for digest in manifest {
        let compressed: Vec<u8> = query
            .query_row(params![caller, digest], |row| row.get(0))
            .map_err(storage)?;
        let bytes = zstd::stream::decode_all(compressed.as_slice()).map_err(storage)?;
        if format!("{:x}", Sha256::digest(&bytes)) != digest {
            return Err(storage("checkpoint item digest mismatch"));
        }
        result.push(serde_json::from_slice(&bytes).map_err(storage)?);
    }
    Ok(result)
}

// A partial turn is optional. Its manifest, parameters and *new* compressed
// chunks must fit together. Already durable, caller-scoped chunks are shared.
const MAX_PARTIAL_BYTES: usize = 32 * 1024 * 1024;

struct ItemDigest<'a> {
    hash: Sha256,
    total: &'a mut usize,
    hot: &'a mut Option<Vec<u8>>,
}

impl std::io::Write for ItemDigest<'_> {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        self.hash.update(chunk);
        *self.total = self.total.saturating_add(chunk.len());
        if *self.total > MAX_CHECKPOINT_BYTES {
            *self.hot = None;
        } else if let Some(hot) = self.hot {
            hot.extend_from_slice(chunk);
        }
        Ok(chunk.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

impl Encoded {
    /// Partial observations never enter the successful checkpoint tables or
    /// activate a generation. Share immutable chunks with completed history.
    pub fn publish_partial(
        &self,
        transaction: &Transaction<'_>,
        binding: &Binding,
        response: &str,
    ) -> Result<(), ServiceError> {
        if !self.partial_fits(MAX_PARTIAL_BYTES) {
            // Preserve the owner binding without evicting unrelated history.
            return Ok(());
        }
        let inserted = transaction.execute(
            "INSERT OR IGNORE INTO native_partial_history_v1(caller,response,thread,session,account,owner,manifest,parameters,bytes,created) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![binding.caller,response,binding.thread_id,binding.session_id,binding.account_id,binding.owner_id,self.manifest,self.parameters,self.bytes as i64,timestamp()],
        ).map_err(storage)?;
        if inserted == 0 { return Ok(()); }
        let mut insert = transaction.prepare_cached("INSERT OR IGNORE INTO native_rebuild_items_v1(caller,digest,body) VALUES(?1,?2,?3)").map_err(storage)?;
        for (digest, body) in &self.chunks {
            insert.execute(params![binding.caller,digest,body]).map_err(storage)?;
        }
        Ok(())
    }

    /// Serialization, hashing and compression happen before the identity write
    /// lock/transaction. Cancellation still gates publication of all these bytes.
    pub fn prepare(
        reader: &Connection,
        caller: &str,
        input: &[Value],
        output: &[Value],
        parameters: Option<&Value>,
    ) -> Result<Self, ServiceError> {
        Self::encode(reader, caller, input, output, parameters, true)
    }

    fn partial_fits(&self, limit: usize) -> bool {
        let size = self.manifest.len().saturating_add(self.parameters.as_ref().map_or(0, String::len));
        self.chunks.iter().fold(size, |total, (digest, body)| {
            total.saturating_add(digest.len()).saturating_add(body.len())
        }) <= limit
    }

    pub fn prepare_partial(
        reader: &Connection,
        caller: &str,
        input: &[Value],
        output: &[Value],
        parameters: Option<&Value>,
    ) -> Result<Self, ServiceError> {
        Self::encode(reader, caller, input, output, parameters, false)
    }

    fn encode(
        reader: &Connection,
        caller: &str,
        input: &[Value],
        output: &[Value],
        parameters: Option<&Value>,
        cache_hot: bool,
    ) -> Result<Self, ServiceError> {
        let mut manifest = Vec::new();
        let mut chunks = Vec::new();
        let mut unique = HashSet::new();
        let mut archived = reader
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM native_rebuild_items_v1 WHERE caller=?1 AND digest=?2)")
            .map_err(storage)?;
        let parameters = parameters
            .map(serde_json::to_string)
            .transpose()
            .map_err(storage)?;
        let mut bytes = 2usize.saturating_add(parameters.as_ref().map_or(0, String::len));
        let mut hot = (cache_hot && bytes <= MAX_CHECKPOINT_BYTES).then(|| vec![b'[']);
        for item in input
            .iter()
            .filter(|item| item["type"] != "compaction_trigger")
            .chain(output)
        {
            if !manifest.is_empty() {
                bytes = bytes.saturating_add(1);
                if let Some(hot) = &mut hot { hot.push(b','); }
            }
            // Stream into the digest. A large inline image never needs a
            // second full-size uncompressed buffer, even on a cache miss.
            let mut probe = ItemDigest { hash: Sha256::new(), total: &mut bytes, hot: &mut hot };
            serde_json::to_writer(&mut probe, item).map_err(storage)?;
            let digest = format!("{:x}", probe.hash.finalize());
            // Chunks are immutable and shared by completed and partial history.
            // Only compress bytes that are not already durable for this caller.
            if unique.insert(digest.clone())
                && !archived
                    .query_row(params![caller, digest], |row| row.get::<_, bool>(0))
                    .map_err(storage)?
            {
                let mut writer = zstd::stream::write::Encoder::new(Vec::new(), 1).map_err(storage)?;
                serde_json::to_writer(&mut writer, item).map_err(storage)?;
                chunks.push((digest.clone(), writer.finish().map_err(storage)?));
            }
            manifest.push(digest);
        }
        if let Some(hot) = &mut hot {
            hot.push(b']');
        }
        Ok(Self {
            manifest: serde_json::to_string(&manifest).map_err(storage)?,
            chunks,
            parameters,
            hot: hot.map(String::from_utf8).transpose().map_err(storage)?,
            bytes,
        })
    }

    pub fn publish(
        &self,
        transaction: &Transaction<'_>,
        binding: &Binding,
        generation: &Generation,
        thread: &str,
        response: &str,
    ) -> Result<(), ServiceError> {
        // The first committed response wins, just as with the original cache.
        // A pre-upgrade hot-only row is already that response's first record.
        // Do not create a competing archive from a duplicate completion, since
        // later cache eviction would silently replace its accepted transcript.
        if transaction
            .query_row(
                "SELECT 1 FROM native_rebuild_checkpoints_v1 WHERE caller=?1 AND response=?2",
                params![binding.caller, response],
                |_| Ok(()),
            )
            .optional()
            .map_err(storage)?
            .is_some()
        {
            return Ok(());
        }
        let created = timestamp();
        let inserted = transaction.execute(
            "INSERT OR IGNORE INTO native_rebuild_history_v1(caller,response,thread,account,generation,manifest,parameters,created) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![binding.caller,response,thread,binding.account_id,generation.id,self.manifest,self.parameters,created],
        ).map_err(storage)?;
        if inserted == 0 {
            return Ok(());
        }
        let mut insert = transaction.prepare_cached("INSERT OR IGNORE INTO native_rebuild_items_v1(caller,digest,body) VALUES(?1,?2,?3)").map_err(storage)?;
        for (digest, body) in &self.chunks {
            insert
                .execute(params![binding.caller, digest, body])
                .map_err(storage)?;
        }
        if let Some(raw) = &self.hot {
            transaction.execute("INSERT OR IGNORE INTO native_rebuild_checkpoints_v1(caller,response,thread,account,generation,transcript,bytes,created,parameters) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![binding.caller,response,thread,binding.account_id,generation.id,raw,self.bytes as i64,created,self.parameters]).map_err(storage)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn juling_partial_checkpoint_accounts_for_new_bytes_without_a_hot_copy() {
        let connection = Connection::open_in_memory().unwrap();
        super::super::initialize(&connection).unwrap();
        let body = serde_json::json!({"type":"message","content":"中文\n\"".repeat(513)});
        let args = serde_json::json!({"instructions": "保留字节"});
        let encoded = Encoded::prepare_partial(&connection, "client", std::slice::from_ref(&body), &[], Some(&args)).unwrap();
        assert!(encoded.hot.is_none());
        let (digest, chunk) = &encoded.chunks[0];
        let text = serde_json::to_vec(&body).unwrap();
        assert_eq!(zstd::decode_all(chunk.as_slice()).unwrap(), text);
        assert_eq!(encoded.bytes, text.len() + 2 + args.to_string().len());
        let exact = encoded.manifest.len() + args.to_string().len() + chunk.len() + digest.len();
        assert!(encoded.partial_fits(exact));
        assert!(!encoded.partial_fits(exact - 1));
        let complete = Encoded::prepare(&connection, "client", &[body.clone(), body.clone()], &[], Some(&args)).unwrap();
        assert_eq!(complete.hot.unwrap(), serde_json::json!([body, body]).to_string());
    }

    #[test]
    fn checkpoint_preparation_compresses_only_new_chunks_for_the_current_caller() {
        let connection = Connection::open_in_memory().unwrap();
        super::super::initialize(&connection).unwrap();
        let prefix = serde_json::json!({"type": "message", "content": "x".repeat(1024 * 1024)});
        let tail = serde_json::json!({"type": "message", "content": "next"});
        let first = Encoded::prepare(&connection, "first", std::slice::from_ref(&prefix), &[], None)
            .unwrap();
        let [(prefix_digest, prefix_body)] = first.chunks.as_slice() else {
            panic!("the first observation must contain one new chunk");
        };
        connection
            .execute(
                "INSERT INTO native_rebuild_items_v1(caller,digest,body) VALUES(?1,?2,?3)",
                params!["first", prefix_digest, prefix_body],
            )
            .unwrap();

        let input = [prefix.clone(), prefix];
        let encoded = Encoded::prepare(&connection, "first", &input, std::slice::from_ref(&tail), None)
            .unwrap();
        assert_eq!(encoded.chunks.len(), 1, "only the new tail needs compression");
        let (tail_digest, tail_body) = &encoded.chunks[0];
        connection
            .execute(
                "INSERT INTO native_rebuild_items_v1(caller,digest,body) VALUES(?1,?2,?3)",
                params!["first", tail_digest, tail_body],
            )
            .unwrap();
        let foreign = Encoded::prepare(&connection, "other", &input, std::slice::from_ref(&tail), None)
            .unwrap();
        assert_eq!(foreign.chunks.len(), 2);
        connection
            .execute(
                "INSERT INTO native_rebuild_history_v1(caller,response,thread,account,generation,manifest)
                 VALUES('first','response','thread','account','generation',?1)",
                params![encoded.manifest],
            )
            .unwrap();
        assert_eq!(
            transcript(&connection, "first", Some("thread"), "response")
                .unwrap()
                .unwrap(),
            [input[0].clone(), input[1].clone(), tail],
        );
        assert!(transcript(&connection, "other", Some("thread"), "response")
            .unwrap()
            .is_none());
    }
}
