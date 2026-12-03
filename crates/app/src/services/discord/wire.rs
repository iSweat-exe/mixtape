//! Protocole IPC de Discord : trames (opcode, taille, JSON), poignée de main,
//! commande `SET_ACTIVITY`. Générique sur le flux, pour être testé sans Discord.

use std::fmt;
use std::io::{self, Read, Write};

use serde_json::{Value, json};

use super::activity::Activity;

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;
/// Une trame de Discord est petite : au-delà, le flux est corrompu.
const MAX_FRAME: usize = 64 * 1024;

#[derive(Debug)]
pub enum Error {
    /// Flux coupé ou illisible : la connexion est à refaire.
    Io(io::Error),
    /// Discord a fermé la connexion (identifiant d'application refusé, par exemple).
    Closed(String),
    /// Discord a refusé cette commande ; la connexion reste bonne.
    Refused(String),
}

impl fmt::Display for Error {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Closed(m) => write!(f, "connexion fermée par Discord : {m}"),
            Self::Refused(m) => write!(f, "commande refusée par Discord : {m}"),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

fn write_frame(
    stream: &mut impl Write,
    op: u32,
    payload: &Value,
) -> io::Result<()> {
    let body = serde_json::to_vec(payload).map_err(io::Error::other)?;
    let len = u32::try_from(body.len()).map_err(io::Error::other)?;
    // Un seul `write` : la trame part d'un bloc.
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&body);
    stream.write_all(&frame)?;
    stream.flush()
}

fn read_frame(stream: &mut impl Read) -> io::Result<(u32, Value)> {
    let mut head = [0u8; 8];
    stream.read_exact(&mut head)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "trame Discord trop grande"));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    // Un corps qui n'est pas du JSON n'est pas fatal : on le traite comme vide.
    Ok((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

/// Message d'erreur d'une trame de Discord (`data.message`).
fn message_of(value: &Value) -> String {
    value["data"]["message"]
        .as_str()
        .or_else(|| value["message"].as_str())
        .unwrap_or("sans détail")
        .to_owned()
}

#[derive(Debug)]
pub struct Client<S> {
    stream: S,
    pid: u32,
    nonce: u64,
}

impl<S: Read + Write> Client<S> {
    /// Poignée de main : Discord répond `READY` s'il connaît l'application.
    pub fn handshake(
        mut stream: S,
        application_id: &str,
    ) -> Result<Self, Error> {
        write_frame(&mut stream, OP_HANDSHAKE, &json!({ "v": 1, "client_id": application_id }))?;
        let mut client = Self { stream, pid: std::process::id(), nonce: 0 };
        client.await_reply(|v| v["evt"] == "READY")?;
        Ok(client)
    }

    /// Affiche l'activité, ou l'efface avec `None`.
    pub fn set_activity(
        &mut self,
        activity: Option<&Activity>,
    ) -> Result<(), Error> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        let command = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": self.pid,
                "activity": activity.map_or(Value::Null, Activity::to_json),
            },
            "nonce": nonce,
        });
        write_frame(&mut self.stream, OP_FRAME, &command)?;
        self.await_reply(|v| v["nonce"] == nonce.as_str())
    }

    /// Lit jusqu'à la réponse attendue. Répond aux `PING`, signale `CLOSE`
    /// et une erreur de Discord.
    fn await_reply(
        &mut self,
        is_reply: impl Fn(&Value) -> bool,
    ) -> Result<(), Error> {
        loop {
            let (op, value) = read_frame(&mut self.stream)?;
            match op {
                OP_PING => write_frame(&mut self.stream, OP_PONG, &value)?,
                OP_CLOSE => return Err(Error::Closed(message_of(&value))),
                OP_FRAME if value["evt"] == "ERROR" => {
                    return Err(Error::Refused(message_of(&value)));
                }
                OP_FRAME if is_reply(&value) => return Ok(()),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// Flux simulé : ce que Discord enverra, et ce que l'application a écrit.
    #[derive(Debug, Default)]
    struct Fake {
        incoming: VecDeque<u8>,
        written: Vec<u8>,
    }

    impl Fake {
        fn reply(
            mut self,
            op: u32,
            payload: &Value,
        ) -> Self {
            let mut frame = Vec::new();
            write_frame(&mut frame, op, payload).unwrap();
            self.incoming.extend(frame);
            self
        }

        fn frames(&self) -> Vec<(u32, Value)> {
            let mut cursor = io::Cursor::new(self.written.clone());
            let mut out = Vec::new();
            while let Ok(frame) = read_frame(&mut cursor) {
                out.push(frame);
            }
            out
        }
    }

    impl Read for Fake {
        fn read(
            &mut self,
            buf: &mut [u8],
        ) -> io::Result<usize> {
            self.incoming.read(buf)
        }
    }

    impl Write for Fake {
        fn write(
            &mut self,
            buf: &[u8],
        ) -> io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn ready() -> Value {
        json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} })
    }

    fn activity() -> Activity {
        Activity {
            details: "Septembre".into(),
            state: None,
            large_image: None,
            large_text: None,
            small_image: None,
            small_text: None,
            paused: false,
            timeline: None,
            button: None,
        }
    }

    #[test]
    fn frame_layout_is_opcode_length_json() {
        let mut out = Vec::new();
        write_frame(&mut out, 1, &json!({ "a": 1 })).unwrap();
        assert_eq!(&out[..4], &1u32.to_le_bytes());
        assert_eq!(&out[4..8], &7u32.to_le_bytes());
        assert_eq!(&out[8..], br#"{"a":1}"#);
        let (op, v) = read_frame(&mut io::Cursor::new(out)).unwrap();
        assert_eq!((op, v["a"].as_i64()), (1, Some(1)));
    }

    #[test]
    fn oversized_frames_are_rejected() {
        let mut head = Vec::new();
        head.extend_from_slice(&1u32.to_le_bytes());
        head.extend_from_slice(&u32::MAX.to_le_bytes());
        let err = read_frame(&mut io::Cursor::new(head)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn handshake_sends_client_id_and_waits_for_ready() {
        let fake = Fake::default().reply(OP_FRAME, &ready());
        let client = Client::handshake(fake, "123456789012345678").unwrap();
        let frames = client.stream.frames();
        assert_eq!(frames[0].0, OP_HANDSHAKE);
        assert_eq!(frames[0].1["v"], 1);
        assert_eq!(frames[0].1["client_id"], "123456789012345678");
    }

    #[test]
    fn handshake_reports_a_refused_application() {
        let close = json!({ "code": 4000, "message": "Invalid Client ID" });
        let fake = Fake::default().reply(OP_CLOSE, &close);
        match Client::handshake(fake, "1") {
            Err(Error::Closed(m)) => assert_eq!(m, "Invalid Client ID"),
            other => panic!("attendu Closed, obtenu {other:?}"),
        }
    }

    #[test]
    fn set_activity_matches_the_nonce_and_answers_pings() {
        let reply = json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": "1", "data": {} });
        let fake = Fake::default()
            .reply(OP_FRAME, &ready())
            .reply(OP_PING, &json!({ "n": 7 }))
            .reply(OP_FRAME, &json!({ "evt": null, "nonce": "other" }))
            .reply(OP_FRAME, &reply);
        let mut client = Client::handshake(fake, "1").unwrap();
        client.set_activity(Some(&activity())).unwrap();
        let frames = client.stream.frames();
        let command = &frames[1].1;
        assert_eq!(command["cmd"], "SET_ACTIVITY");
        assert_eq!(command["nonce"], "1");
        assert_eq!(command["args"]["activity"]["details"], "Septembre");
        assert_eq!(command["args"]["pid"], std::process::id());
        assert_eq!((frames[2].0, frames[2].1["n"].as_i64()), (OP_PONG, Some(7)));
    }

    #[test]
    fn clearing_sends_a_null_activity() {
        let reply = json!({ "evt": null, "nonce": "1" });
        let fake = Fake::default().reply(OP_FRAME, &ready()).reply(OP_FRAME, &reply);
        let mut client = Client::handshake(fake, "1").unwrap();
        client.set_activity(None).unwrap();
        assert!(client.stream.frames()[1].1["args"]["activity"].is_null());
    }

    #[test]
    fn discord_errors_do_not_break_the_connection() {
        let error = json!({ "evt": "ERROR", "nonce": "1", "data": { "message": "bad" } });
        let fake = Fake::default().reply(OP_FRAME, &ready()).reply(OP_FRAME, &error);
        let mut client = Client::handshake(fake, "1").unwrap();
        match client.set_activity(Some(&activity())) {
            Err(Error::Refused(m)) => assert_eq!(m, "bad"),
            other => panic!("attendu Refused, obtenu {other:?}"),
        }
    }

    #[test]
    fn a_cut_stream_is_an_io_error() {
        let fake = Fake::default().reply(OP_FRAME, &ready());
        let mut client = Client::handshake(fake, "1").unwrap();
        assert!(matches!(client.set_activity(None), Err(Error::Io(_))));
    }
}
