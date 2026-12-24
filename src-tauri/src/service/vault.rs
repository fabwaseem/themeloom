// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Secrets live in the system's own store and nowhere else: Credential Manager on Windows,
//! the Keychain on macOS, and the Secret Service (GNOME Keyring, KWallet) on Linux.
use crate::error::{AppError, Kind, Result};
use keyring::{Entry, Error};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use zeroize::Zeroizing;

/// Windows Credential Manager sometimes answers "not found" for an entry that exists while other
/// calls are running, in this app or another. So calls take turns, and a miss is checked again.
static TURN: Mutex<()> = Mutex::new(());
fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}
#[cfg(windows)]
const STORE: &str = "Windows Credential Manager";
#[cfg(windows)]
const HELP: &str = "Unlock Windows or check that your account can save credentials, then try again.";
#[cfg(target_os = "macos")]
const STORE: &str = "The macOS Keychain";
#[cfg(target_os = "macos")]
const HELP: &str = "Unlock your keychain, allow Themeloom to use it, then try again.";
#[cfg(not(any(windows, target_os = "macos")))]
const STORE: &str = "Your system's keyring";
#[cfg(not(any(windows, target_os = "macos")))]
const HELP: &str = "Unlock or install a keyring such as GNOME Keyring or KWallet, then try again.";

const CHECKS: [u64; 4] = [0, 10, 30, 60];

pub struct Vault {
    service: String,
}

pub type Secret = Zeroizing<String>;

fn failed(e: Error) -> AppError {
    AppError::new(
        Kind::Vault,
        format!("{STORE} could not be used."),
    )
    .hint(HELP)
    .detail(e)
}

impl Vault {
    pub fn new(service: &str) -> Self {
        Self {
            service: service.to_string(),
        }
    }
    fn entry(&self, name: &str) -> Result<Entry> {
        Entry::new(&self.service, name).map_err(failed)
    }
    pub fn get(&self, name: &str) -> Result<Option<Secret>> {
        let _turn = turn();
        self.read(name)
    }
    fn read(&self, name: &str) -> Result<Option<Secret>> {
        for pause in CHECKS {
            std::thread::sleep(Duration::from_millis(pause));
            match self.entry(name)?.get_password() {
                Ok(p) => return Ok(Some(Zeroizing::new(p))),
                Err(Error::NoEntry) => {}
                Err(e) => return Err(failed(e)),
            }
        }
        Ok(None)
    }
    /// An empty secret removes the entry.
    pub fn set(&self, name: &str, secret: &str) -> Result<()> {
        if secret.is_empty() {
            return self.remove(name);
        }
        let _turn = turn();
        self.entry(name)?.set_password(secret).map_err(failed)?;
        // Say so now, not at the next request, if the store did not keep it.
        if self.read(name)?.is_none_or(|s| s.as_str() != secret) {
            return Err(
                AppError::new(Kind::Vault, "The key was not kept.")
                    .hint("Save the key again."),
            );
        }
        Ok(())
    }
    pub fn remove(&self, name: &str) -> Result<()> {
        let _turn = turn();
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(failed(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_secret_can_be_read_back_under_load() {
        // Build machines without a desktop session have no store to test.
        if !cfg!(windows) && Vault::new("Themeloom (tests)").set("probe", "x").is_err() {
            return;
        }
        let threads: Vec<_> = (0..8)
            .map(|t| {
                std::thread::spawn(move || {
                    let v = Vault::new("Themeloom (tests)");
                    let mut lost = 0;
                    for i in 0..20 {
                        let name = format!("load-{t}-{i}");
                        v.set(&name, "s3cret").unwrap();
                        let got = v.get(&name).unwrap();
                        lost += usize::from(got.as_ref().map(|s| s.as_str()) != Some("s3cret"));
                        v.remove(&name).unwrap();
                    }
                    lost
                })
            })
            .collect();
        let lost: usize = threads.into_iter().map(|t| t.join().unwrap()).sum();
        assert_eq!(lost, 0, "{lost} secrets were lost");
    }
}
