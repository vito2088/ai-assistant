//! One bridge per trusted document. Authorize the source before decoding any message.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

pub const VERSION: u8 = 1;
pub const MAX_BYTES: usize = 1024 * 1024;
const MAX_ID: u64 = (1 << 53) - 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    v: u8,
    session: String,
    id: u64,
    action: String,
    payload: Value,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    TooLarge,
    Malformed,
    WrongVersion,
    Stale,
    InvalidAction,
}

pub struct Bridge {
    session: String,
    last_id: u64,
    seq: u64,
}

/// Keeps the source session attached even when work completes after a reload.
#[derive(Debug)]
pub struct Request<T> {
    session: String,
    id: u64,
    pub action: T,
}

impl Bridge {
    pub fn new(session: String) -> Self {
        assert!(!session.is_empty());
        Self {
            session,
            last_id: 0,
            seq: 0,
        }
    }

    /// Decode in IPC arrival order. T is a per-page enum tagged with action and payload.
    pub fn receive<T: DeserializeOwned>(&mut self, body: &str) -> Result<Request<T>, Reject> {
        if body.len() > MAX_BYTES {
            return Err(Reject::TooLarge);
        }
        let msg: Envelope = serde_json::from_str(body).map_err(|_| Reject::Malformed)?;
        if msg.v != VERSION {
            return Err(Reject::WrongVersion);
        }
        if msg.session != self.session || msg.id <= self.last_id || msg.id > MAX_ID {
            return Err(Reject::Stale);
        }
        self.last_id = msg.id;
        let action = serde_json::from_value(json!({"action":msg.action,"payload":msg.payload}))
            .map_err(|_| Reject::InvalidAction)?;
        Ok(Request {
            session: msg.session,
            id: msg.id,
            action,
        })
    }

    pub fn event(&mut self, name: &str, payload: impl Serialize) -> serde_json::Result<String> {
        let payload = serde_json::to_value(payload)?;
        self.seq += 1;
        script(
            json!({"v":VERSION,"session":self.session,"event":name,"seq":self.seq,"payload":payload}),
        )
    }
}

impl<T> Request<T> {
    pub fn success(self, result: impl Serialize) -> serde_json::Result<String> {
        let result = serde_json::to_value(result)?;
        script(json!({"v":VERSION,"session":self.session,"id":self.id,"ok":true,"result":result}))
    }

    pub fn error(self, code: &str, public_message: &str) -> serde_json::Result<String> {
        script(
            json!({"v":VERSION,"session":self.session,"id":self.id,"ok":false,
            "error":{"code":code,"message":public_message}}),
        )
    }
}

// Pass data as a quoted JSON string, never as executable source or HTML.
fn script(message: Value) -> serde_json::Result<String> {
    let data = serde_json::to_string(&message)?;
    let literal = serde_json::to_string(&data)?;
    Ok(format!(
        "window.dispatchEvent(new CustomEvent('assistant:message',{{detail:{literal}}}));"
    ))
}
