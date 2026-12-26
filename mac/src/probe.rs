//! The Mac's side of the trial app (`ios/Probe`), which finds out whether the phone lets itself in and keeps the way open outside. It hands
//! over the record the phone knows this Mac by, only to an app that proves the shared key, and prints what the trial came to.

use std::net::IpAddr;

use base64::Engine as _;
use tokio::net::TcpListener;
use tracing::info;

use crate::bell::Place;
use crate::companion::{Companion, FromApp, ToApp};
use crate::store::{self, StoreError};
use crate::way::Anywhere;

/// Next to the one the app calls at (`crate::bell`), because the service goes on meanwhile.
const PORT: u16 = 47813;

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("this Mac has not been introduced to the phone, or is not in its private network")]
    NotIntroduced,
    #[error("nobody can call here: {0}")]
    Door(#[from] std::io::Error),
}

pub async fn wait_for_trial(udid: &str) -> Result<(), ProbeError> {
    let Anywhere { address, record } = store::anywhere(udid)?.ok_or(ProbeError::NotIntroduced)?;
    let key = store::shared_key()?;
    let place = Place::towards(address).await.ok_or(ProbeError::NotIntroduced)?;
    let door = TcpListener::bind((place.own, PORT)).await?;
    println!("the trial app may call");
    loop {
        let (line, from) = door.accept().await?;
        if from.ip() != IpAddr::V4(place.phone) {
            continue;
        }
        let mut app = match Companion::answer(line, &key).await {
            Ok(app) => app,
            Err(missing) => {
                info!(?missing, "whoever called has nothing to say");
                continue;
            }
        };
        println!("the trial app is on the line");
        if !app.has_introduction() {
            app.send(ToApp::Introduction { record: base64::engine::general_purpose::STANDARD.encode(&record) });
        }
        while let Some(message) = app.incoming.recv().await {
            if let FromApp::Note { text } = message {
                println!("{text}");
            }
        }
        println!("the trial app hung up");
    }
}
