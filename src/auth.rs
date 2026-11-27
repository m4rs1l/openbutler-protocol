//! Connection admission: the only frames an unauthenticated remote socket
//! may offer, and the exact wordings the host answers them with.
//!
//! Two credentials, two lifetimes. `login` bootstraps a device: the account
//! username and password travel once, and the host answers with a session
//! token. Every later connection on that device offers `auth` with that token.
//! The password therefore never becomes a per-connection credential, and the
//! token never has to be typed, copied, or stored by hand.
//!
//! `pair` is the legacy bootstrap (a one-time code minted on the host). It is
//! still classified here because the running host has not switched to accounts
//! yet; the slice that wires `login` also removes it, `PAIR_FAILED`, and the
//! pairing store. Both frames are classified during the transition, so a
//! half-migrated pair of binaries cannot misread each other.
//!
//! This module owns classification and wording only: verification, the account
//! and session stores, and the sign-in throttle live in the daemon, which
//! enforces the gate before dispatch sees anything.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::constants::{
    DAEMON_PROTOCOL_VERSION, MAX_DEVICE_LENGTH, MAX_PASSWORD_LENGTH, MAX_USERNAME_LENGTH,
};
use crate::envelope::js_length;

/// Refusal for a first frame that is neither `login` nor `auth`.
pub const REMOTE_FIRST_FRAME_REFUSED: &str = "This connection is remote and must authenticate first: send { version, id, action: \"login\", username, password } as the first frame.";
/// Answer when a session token is unknown, expired, or revoked; the
/// connection closes.
pub const SESSION_REFUSED: &str = "Sign-in needed: this device's session is unknown, expired, or revoked. Run openbutler connect again.";
/// Answer when the account username or password is wrong. It never says which
/// half was wrong, and an unknown username costs the same verification as a
/// known one, so the answer and its latency are both useless as an oracle.
pub const LOGIN_FAILED: &str = "Sign-in failed: that username or password is not right.";
/// Answer while the sign-in lock is armed. Fixed wording, no interpolated
/// number: the window is a constant the tests can pin byte for byte.
pub const LOGIN_THROTTLED: &str = "Too many sign-in attempts. Wait a minute and try again.";
/// Answer to `login` when the host has no account yet. The host binds no
/// remote listener in that state either, so this is a race-window answer, not
/// the normal path.
pub const NO_ACCOUNT: &str = "This host has no admin account yet. Create one on the host machine with: openbutler admin create";
/// Answer when the account already holds the maximum number of devices.
pub const TOO_MANY_DEVICES: &str = "This account already has 10 devices. Revoke one on the host with: openbutler device revoke <id>";

/// Legacy: answer when the pairing code is wrong, expired, or already
/// consumed. Removed with the `pair` frame.
pub const PAIR_FAILED: &str = "Pairing failed: that code is wrong, expired, or already used.";
/// Legacy: answer when the token path rejects a credential. Replaced by
/// [`SESSION_REFUSED`] when the host switches to accounts.
pub const AUTH_FAILED: &str = "Authentication failed: this host does not accept that token.";

/// What a remote socket's first frame turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirstFrame<'a> {
    /// A device signing in with the account credentials. `device` is not part
    /// of the verdict: it is a label, not a credential, and the host clamps it
    /// when it stores the session.
    Login {
        id: &'a str,
        username: &'a str,
        password: &'a str,
    },
    /// A device offering its session token.
    Auth { id: &'a str, token: &'a str },
    /// Legacy: a client offering the owner's one-time pairing code.
    Pair { id: &'a str, code: &'a str },
    /// Anything else: answered with [`REMOTE_FIRST_FRAME_REFUSED`] and closed.
    Refused { id: &'a str },
}

/// The success payload of an accepted `auth` frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthSuccess {
    /// Always `true`: a refusal is a failure envelope, never this shape.
    pub authenticated: bool,
}

/// The success payload of an accepted `login` frame: the device's session,
/// whose token exists in plaintext exactly once — here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginSuccess {
    /// The session id `device list` prints and `device revoke` takes.
    pub device_id: String,
    /// The session token this device presents on every later connection.
    pub token: String,
    /// When the session stops being accepted (ISO-8601, millisecond, `Z`).
    pub expires_at: String,
}

/// Legacy: the success payload of an accepted `pair` frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairSuccess {
    /// The freshly minted token, in plaintext for the only time.
    pub token: String,
}

/// Classifies a parsed first frame: `login`, `auth`, and the legacy `pair`
/// require the current protocol version, a non-empty string id, and a
/// credential of the documented shape. Everything else is refused with the id
/// the frame carried, when it carried a string one.
///
/// Shape rules are deliberate, not cosmetic: a username or password over its
/// cap is refused before any verification work starts, so an unauthenticated
/// peer cannot make the host hash a megabyte.
pub fn classify_first_frame(frame: &Value) -> FirstFrame<'_> {
    let record = frame.as_object();
    let id = record
        .and_then(|r| r.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("");
    // JavaScript's `!==` compares numbers by value, so `2.0` and `2` agree
    // here the same way they do on the wire's origin side.
    let well_formed = record.is_some_and(|r| {
        r.get("version").and_then(Value::as_f64) == Some(f64::from(DAEMON_PROTOCOL_VERSION))
            && !id.is_empty()
    });
    if well_formed {
        let action = record.and_then(|r| r.get("action")).and_then(Value::as_str);
        if action == Some("login")
            && let Some(username) = record
                .and_then(|r| r.get("username"))
                .and_then(Value::as_str)
            && let Some(password) = record
                .and_then(|r| r.get("password"))
                .and_then(Value::as_str)
            && (1..=MAX_USERNAME_LENGTH).contains(&js_length(username))
            && (1..=MAX_PASSWORD_LENGTH).contains(&js_length(password))
        {
            return FirstFrame::Login {
                id,
                username,
                password,
            };
        }
        if action == Some("auth")
            && let Some(token) = record.and_then(|r| r.get("token")).and_then(Value::as_str)
        {
            return FirstFrame::Auth { id, token };
        }
        if action == Some("pair")
            && let Some(code) = record.and_then(|r| r.get("code")).and_then(Value::as_str)
        {
            return FirstFrame::Pair { id, code };
        }
    }
    FirstFrame::Refused { id }
}

/// The device label a `login` frame carries, clamped to the documented range.
/// Absent or unusable labels become `"unknown"` rather than a refusal: the
/// label is for the owner's `device list`, never for authorization.
pub fn device_label(frame: &Value) -> String {
    frame
        .as_object()
        .and_then(|r| r.get("device"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|label| (1..=MAX_DEVICE_LENGTH).contains(&js_length(label)))
        .unwrap_or("unknown")
        .to_owned()
}
