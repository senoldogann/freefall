//! The app on the phone rings here when its owner opens it, so that nobody has to keep a connection open all night to notice.
//! It is one packet through the private network, which knows who has sent it.

use std::net::{IpAddr, Ipv4Addr};

use tokio::net::UdpSocket;
use tracing::info;

use crate::remote;

/// The app knows this number, too.
const PORT: u16 = 47812;

/// Hears nothing if this Mac or the phone is not in a private network.
pub struct Bell(Option<(UdpSocket, Ipv4Addr)>);

impl Bell {
    /// What rang before this is not heard any more.
    pub async fn hang(phone: Option<Ipv4Addr>) -> Self {
        let Some(phone) = phone else { return Self(None) };
        let Some(own) = own_address(phone).await else { return Self(None) };
        Self(UdpSocket::bind((own, PORT)).await.inspect_err(|error| info!(%error, "nobody can ring here")).ok().map(|door| (door, phone)))
    }

    /// Returns when the phone rings. Whoever else sends something is not heard.
    pub async fn rings(&self) {
        let Some((door, phone)) = &self.0 else { return std::future::pending().await };
        loop {
            match door.recv_from(&mut [0; 16]).await {
                Ok((_, from)) if from.ip() == IpAddr::V4(*phone) => return,
                Ok(_) => {}
                // without a network there is nobody to hear
                Err(error) => {
                    info!(%error, "nobody can ring here any more");
                    return std::future::pending().await;
                }
            }
        }
    }
}

/// Where the phone finds this Mac in the private network, if both are in it.
pub async fn own_address(phone: Ipv4Addr) -> Option<Ipv4Addr> {
    match remote::own_address(phone).await {
        Some(IpAddr::V4(own)) if remote::is_private(own) => Some(own),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn only_the_phone_is_heard() {
        let hang = async |phone: [u8; 4]| Bell(Some((UdpSocket::bind("127.0.0.1:0").await.expect("bound"), phone.into())));
        let ring = async |bell: &Bell| {
            let there = bell.0.as_ref().and_then(|(door, _)| door.local_addr().ok()).expect("bound");
            UdpSocket::bind("127.0.0.1:0").await.expect("bound").send_to(b"ring", there).await.expect("sent");
        };
        let is_heard = async |bell: &Bell| tokio::time::timeout(Duration::from_millis(200), bell.rings()).await.is_ok();
        let (phone, other) = (hang([127, 0, 0, 1]).await, hang([100, 64, 0, 1]).await);
        ring(&phone).await;
        ring(&other).await;
        assert!(is_heard(&phone).await && !is_heard(&other).await);
        // one ring is heard once, and without a network nobody rings
        assert!(!is_heard(&phone).await && !is_heard(&Bell(None)).await);
    }
}
