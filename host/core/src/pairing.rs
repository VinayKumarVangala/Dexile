//! State of the pairing screen. The connection task drives the exchange.

use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use crate::{
    crypto::{self, RandomError},
    protocol::ErrorCode,
};

pub const LIFETIME: Duration = Duration::from_secs(120);
const MAX_FAILURES: u8 = 5;

struct Token {
    value: [u8; 32],
    expires: Instant,
}

struct Attempt {
    device_name: String,
    code: Option<String>,
    decision: Option<oneshot::Sender<bool>>,
}

struct Window {
    token: Token,
    failures: u8,
    attempt: Option<Attempt>,
}

#[derive(Default)]
pub struct Pairing(Option<Window>);

impl Pairing {
    pub fn open(&mut self) -> Result<(), RandomError> {
        self.0 = Some(Window {
            token: new_token()?,
            failures: 0,
            attempt: None,
        });
        Ok(())
    }

    /// Closes the screen. A waiting attempt is refused.
    pub fn close(&mut self) {
        self.0 = None;
    }

    /// The current token and its remaining life, replacing it if it expired.
    pub fn current_token(&mut self) -> Result<Option<([u8; 32], Duration)>, RandomError> {
        let Some(window) = &mut self.0 else {
            return Ok(None);
        };
        let now = Instant::now();
        if window.token.expires <= now && window.attempt.is_none() {
            window.token = new_token()?;
        }
        let left = window.token.expires.saturating_duration_since(now);
        Ok(Some((window.token.value, left)))
    }

    /// The name and code of the phone that is waiting for approval.
    pub fn waiting(&self) -> Option<(String, Option<String>)> {
        let attempt = self.0.as_ref()?.attempt.as_ref()?;
        attempt.decision.as_ref()?;
        Some((attempt.device_name.clone(), attempt.code.clone()))
    }

    pub fn begin(&mut self, device_name: &str) -> Result<(), ErrorCode> {
        let window = self.0.as_mut().ok_or(ErrorCode::PairingNotActive)?;
        if window.attempt.is_some() {
            return Err(ErrorCode::PairingBusy);
        }
        window.attempt = Some(Attempt {
            device_name: device_name.to_owned(),
            code: None,
            decision: None,
        });
        Ok(())
    }

    /// Takes the token so that it works only once.
    pub fn take_token(&mut self) -> Result<[u8; 32], ErrorCode> {
        let window = self.0.as_mut().ok_or(ErrorCode::PairingNotActive)?;
        if window.token.expires <= Instant::now() {
            return Err(ErrorCode::PairingExpired);
        }
        let value = window.token.value;
        window.token = new_token().map_err(|_| ErrorCode::InternalError)?;
        Ok(value)
    }

    /// Shows the approval prompt and returns the user's coming decision.
    pub fn ask(&mut self, code: Option<String>) -> Result<oneshot::Receiver<bool>, ErrorCode> {
        let attempt = self
            .0
            .as_mut()
            .and_then(|window| window.attempt.as_mut())
            .ok_or(ErrorCode::PairingNotActive)?;
        let (sender, receiver) = oneshot::channel();
        attempt.code = code;
        attempt.decision = Some(sender);
        Ok(receiver)
    }

    pub fn decide(&mut self, approved: bool) {
        let attempt = self.0.as_mut().and_then(|window| window.attempt.as_mut());
        if let Some(sender) = attempt.and_then(|attempt| attempt.decision.take()) {
            // The phone may have left already, which needs no action.
            let _ = sender.send(approved);
        }
    }

    pub fn finish(&mut self, succeeded: bool) {
        let Some(window) = &mut self.0 else { return };
        window.attempt = None;
        window.failures += u8::from(!succeeded);
        if succeeded || window.failures >= MAX_FAILURES {
            self.0 = None;
        }
    }

    pub fn is_open(&self) -> bool {
        self.0.is_some()
    }
}

fn new_token() -> Result<Token, RandomError> {
    Ok(Token {
        value: crypto::random()?,
        expires: Instant::now() + LIFETIME,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_works_once() {
        let mut pairing = Pairing::default();
        assert_eq!(pairing.take_token(), Err(ErrorCode::PairingNotActive));
        pairing.open().unwrap();
        let shown = pairing.current_token().unwrap().unwrap().0;
        assert_eq!(pairing.take_token(), Ok(shown));
        assert_ne!(pairing.take_token(), Ok(shown));
    }

    #[test]
    fn expired_token_is_refused_and_replaced() {
        let mut pairing = Pairing::default();
        pairing.open().unwrap();
        let old = pairing.current_token().unwrap().unwrap().0;
        pairing.0.as_mut().unwrap().token.expires = Instant::now();
        assert_eq!(pairing.take_token(), Err(ErrorCode::PairingExpired));
        assert_ne!(pairing.current_token().unwrap().unwrap().0, old);
    }

    #[test]
    fn one_attempt_at_a_time_and_five_failures() {
        let mut pairing = Pairing::default();
        pairing.open().unwrap();
        for _ in 0..5 {
            pairing.begin("phone").unwrap();
            assert_eq!(pairing.begin("other"), Err(ErrorCode::PairingBusy));
            pairing.finish(false);
        }
        assert_eq!(pairing.begin("phone"), Err(ErrorCode::PairingNotActive));
    }
}
