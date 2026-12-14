use crate::{models::totp::Totp, Error, Result};

impl Totp {
    /// Whether TOTP information is empty
    pub fn is_empty(&self) -> bool {
        matches!(self, Totp::Disabled)
    }

    /// Whether TOTP is disabled
    pub fn is_disabled(&self) -> bool {
        !matches!(self, Totp::Enabled { .. })
    }

    // Generate a TOTP code from secret
    pub fn generate_code(&self) -> Result<String> {
        let seconds: u64 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.generate_code_at(seconds)
    }

    /// Check a code, allowing one 30 s step either side for clock drift
    /// (RFC 6238 section 5.2 recommends at most one step of tolerance).
    pub fn verify_code(&self, code: &str) -> Result<bool> {
        let now: u64 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let step = totp_lite::DEFAULT_STEP;
        for seconds in [now.saturating_sub(step), now, now + step] {
            if self.generate_code_at(seconds)? == code.trim() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // Generate a TOTP code for a given unix time
    fn generate_code_at(&self, seconds: u64) -> Result<String> {
        if let Totp::Enabled { secret } | Totp::Pending { secret } = &self {
            Ok(totp_lite::totp_custom::<totp_lite::Sha1>(
                totp_lite::DEFAULT_STEP,
                6,
                &base32::decode(base32::Alphabet::RFC4648 { padding: false }, secret)
                    .expect("valid base32 secret"),
                seconds,
            ))
        } else {
            Err(Error::OperationFailed)
        }
    }
}
