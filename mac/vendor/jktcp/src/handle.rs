//! Thread-safe handle over a background-task [`crate::adapter::Adapter`].
//!
//! [`AdapterHandle`] spawns the adapter's I/O loop onto whatever async
//! executor is current (tokio on native, `wasm_bindgen_futures::spawn_local`
//! on `wasm32-unknown-unknown`) and communicates with it through tokio
//! `mpsc` channels. The resulting [`StreamHandle`] is `Send + Sync + 'static`,
//! enabling use cases that [`crate::stream::AdapterStream`] cannot support:
//!
//! - **Multiple concurrent connections** on the same adapter.
//! - Passing a stream to a `spawn` call or storing it in an `Arc<Mutex<…>>`.
//! - Storing the stream in a struct without a lifetime parameter.
//! - FFI or any context that requires `'static` bounds.
//!
//! The trade-off versus [`crate::stream::AdapterStream`] is a small channel
//! round-trip on every write, and the adapter runs in a dedicated background
//! task rather than being driven directly by the caller.
//!
//! # Background task
//!
//! [`AdapterHandle::new`] immediately spawns a task. The spawned task runs a
//! `select!` loop that races three branches:
//!
//! 1. **Incoming messages**: connect/send/pcap/close requests from callers.
//! 2. **Incoming packets**: reads the next frame from the transport and updates
//!    connection state.
//! 3. **1 ms tick**: calls `write_buffer_flush`, which drains pending writes and
//!    checks for retransmission timeouts.
//!
//! The task exits when the last [`AdapterHandle`] is dropped or when
//! [`AdapterHandle::close`] is called.

use std::sync::{Arc, OnceLock};
use std::{collections::HashMap, net::IpAddr, sync::Mutex, task::Poll};

#[cfg(feature = "pcap")]
use std::path::PathBuf;

use futures::{StreamExt, stream::FuturesUnordered};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{mpsc, oneshot},
};
use tracing::trace;

use crate::adapter::{ConnectionStatus, UdpDatagram};
use crate::time::timeout;

/// Tells whoever called `connect` the host port and where its data will arrive.
type Connecting = oneshot::Sender<
    Result<
        (
            u16,
            mpsc::UnboundedReceiver<Result<Vec<u8>, std::io::Error>>,
        ),
        std::io::Error,
    >,
>;

enum HandleMessage {
    /// Returns the host port
    ConnectToPort {
        target: u16,
        res: Connecting,
    },
    Close {
        host_port: u16,
    },
    Send {
        host_port: u16,
        data: Vec<u8>,
        res: oneshot::Sender<Result<(), std::io::Error>>,
    },
    BindUdp {
        port: u16,
        res: oneshot::Sender<(u16, mpsc::UnboundedReceiver<UdpDatagram>)>,
    },
    UnbindUdp {
        port: u16,
    },
    SendUdp {
        source_port: u16,
        destination_port: u16,
        data: Vec<u8>,
        res: oneshot::Sender<Result<(), std::io::Error>>,
    },
    #[cfg(feature = "pcap")]
    Pcap {
        path: PathBuf,
        res: oneshot::Sender<Result<(), std::io::Error>>,
    },
    Die,
}

/// Hands over the connections that are open now, and forgets those that failed or that nobody waits for any more. A port
/// that keeps silent must not hold up anybody else.
async fn settle(
    adapter: &mut crate::adapter::Adapter,
    connecting: &mut HashMap<u16, Connecting>,
    handles: &mut HashMap<u16, mpsc::UnboundedSender<Result<Vec<u8>, std::io::Error>>>,
) {
    let settled: Vec<(u16, Result<ConnectionStatus, std::io::Error>)> = connecting
        .iter()
        .map(|(&hp, res)| (hp, res.is_closed(), adapter.get_status(hp)))
        .filter(|(_, is_given_up, status)| {
            *is_given_up || !matches!(status, Ok(ConnectionStatus::WaitingForSyn))
        })
        .map(|(hp, _, status)| (hp, status))
        .collect();
    for (hp, status) in settled {
        let Some(res) = connecting.remove(&hp) else {
            continue;
        };
        match status {
            Ok(ConnectionStatus::Connected) => {
                let (ptx, prx) = mpsc::unbounded_channel();
                if res.send(Ok((hp, prx))).is_ok() {
                    handles.insert(hp, ptx);
                } else {
                    let _ = adapter.close(hp).await;
                }
            }
            Ok(ConnectionStatus::Error(kind)) => {
                adapter.abandon(hp);
                let _ = res.send(Err(std::io::Error::new(kind, "failed to connect")));
            }
            Ok(ConnectionStatus::WaitingForSyn) => adapter.abandon(hp),
            Err(e) => {
                let _ = res.send(Err(e));
            }
        }
    }
}

/// Push newly received bytes to each connection's channel, and close the ones
/// that died, passing any error other than a clean EOF on to the reader.
async fn deliver(
    adapter: &mut crate::adapter::Adapter,
    handles: &mut HashMap<u16, mpsc::UnboundedSender<Result<Vec<u8>, std::io::Error>>>,
) {
    let mut dead = Vec::new();
    for (&hp, tx) in handles.iter() {
        match adapter.uncache_all(hp) {
            Ok(buf) if !buf.is_empty() => {
                if tx.send(Ok(buf)).is_err() {
                    dead.push(hp);
                }
            }
            Err(e) => {
                let _ = tx.send(Err(e));
                dead.push(hp);
            }
            _ => {}
        }
    }
    for hp in dead {
        handles.remove(&hp);
        let _ = adapter.close(hp).await;
    }

    let mut to_close = Vec::new();
    for (&hp, tx) in handles.iter() {
        if let Ok(ConnectionStatus::Error(kind)) = adapter.get_status(hp) {
            if kind != std::io::ErrorKind::UnexpectedEof {
                let _ = tx.send(Err(std::io::Error::from(kind)));
            }
            to_close.push(hp);
        }
    }
    for hp in to_close {
        handles.remove(&hp);
        // Best-effort close. For RST this just tidies state on our side
        let _ = adapter.close(hp).await;
    }
}

/// A cloneable, thread-safe handle to a background [`crate::adapter::Adapter`] task.
///
/// Constructed via [`crate::adapter::Adapter::to_async_handle`]. Cheap to clone.
/// Each clone shares the same channel sender to the background task.
///
/// Drop all clones (or call [`AdapterHandle::close`]) to shut down the background task.
#[derive(Debug, Clone)]
pub struct AdapterHandle {
    sender: mpsc::UnboundedSender<HandleMessage>,
    host_ip: IpAddr,
    peer_ip: IpAddr,
    /// Why the tunnel ended.
    end: Arc<OnceLock<String>>,
}

impl AdapterHandle {
    pub fn new(mut adapter: crate::adapter::Adapter) -> Self {
        let host_ip = adapter.host_ip();
        let peer_ip = adapter.peer_ip();
        let (tx, mut rx) = mpsc::unbounded_channel::<HandleMessage>();
        let end = Arc::new(OnceLock::new());
        let why = Arc::clone(&end);
        crate::spawn(async move {
            let mut handles: HashMap<u16, mpsc::UnboundedSender<Result<Vec<u8>, std::io::Error>>> =
                HashMap::new();
            let mut connecting: HashMap<u16, Connecting> = HashMap::new();
            let mut udp_handles: HashMap<u16, mpsc::UnboundedSender<UdpDatagram>> = HashMap::new();

            loop {
                let has_pending_work = adapter.has_pending_work();

                tokio::select! {
                    // check for messages for us
                    msg = rx.recv() => {
                        match msg {
                            Some(m) => match m {
                                HandleMessage::ConnectToPort { target, res } => {
                                    match adapter.begin_connect(target).await {
                                        Ok(hp) => {
                                            connecting.insert(hp, res);
                                        }
                                        Err(e) => {
                                            res.send(Err(e)).ok();
                                        }
                                    }
                                }
                                HandleMessage::Close { host_port } => {
                                    handles.remove(&host_port);
                                    adapter.close(host_port).await.ok();
                                }
                                HandleMessage::Send {
                                    host_port,
                                    data,
                                    res,
                                } => {
                                    if let Err(e) = adapter.queue_send(&data, host_port) {
                                        res.send(Err(e)).ok();
                                    } else {
                                        let response = adapter.write_buffer_flush().await;
                                        res.send(response).ok();
                                    }
                                }
                                HandleMessage::BindUdp { port, res } => {
                                    let bound = adapter.bind_udp(port);
                                    let (utx, urx) = mpsc::unbounded_channel();
                                    udp_handles.insert(bound, utx);
                                    res.send((bound, urx)).ok();
                                }
                                HandleMessage::UnbindUdp { port } => {
                                    udp_handles.remove(&port);
                                    adapter.unbind_udp(port);
                                }
                                HandleMessage::SendUdp {
                                    source_port,
                                    destination_port,
                                    data,
                                    res,
                                } => {
                                    let r = adapter
                                        .send_udp(source_port, destination_port, &data)
                                        .await;
                                    res.send(r).ok();
                                }
                                #[cfg(feature = "pcap")]
                                HandleMessage::Pcap {
                                    path,
                                    res
                                } => {
                                    res.send(adapter.pcap(path).await).ok();
                                },
                                HandleMessage::Die => {
                                    let _ = why.set("closed by us".to_owned());
                                    break;
                                }
                            },
                            None => {
                                let _ = why.set("nobody holds it".to_owned());
                                break;
                            },
                        }
                    }

                    r = adapter.process_tcp_packet() => {
                        if let Err(e) = r {
                            let _ = why.set(format!("{:?}, code {:?}: {e}", e.kind(), e.raw_os_error()));
                            // propagate error to all streams; close them
                            for (hp, tx) in handles.drain() {
                                let _ = tx.send(Err(e.kind().into())); // or clone/convert
                                let _ = adapter.close(hp).await;
                            }
                            break;
                        }

                        // An ACK in that packet may have cleared `unacked` for some
                        // connection; flush now instead of waiting up to 1ms for the tick.
                        let _ = adapter.write_buffer_flush().await;
                    }

                    _ = crate::time::sleep(std::time::Duration::from_millis(250)), if has_pending_work => {
                        let _ = adapter.write_buffer_flush().await;
                    }
                }

                settle(&mut adapter, &mut connecting, &mut handles).await;
                deliver(&mut adapter, &mut handles).await;
                // In every turn: what took a datagram in may have been cancelled before its end, and nothing wakes the next turn.
                if !udp_handles.is_empty() {
                    for dg in adapter.udp_drain() {
                        if let Some(tx) = udp_handles.get(&dg.destination_port) {
                            let _ = tx.send(dg);
                        }
                    }
                }
            }
        });

        Self {
            sender: tx,
            host_ip,
            peer_ip,
            end,
        }
    }

    /// Whether the tunnel has ended, so that nothing can be reached through it any more.
    pub fn is_closed(&self) -> bool {
        self.sender.is_closed()
    }

    /// Returns when the tunnel has ended, and why.
    pub async fn closed(&self) -> String {
        self.sender.closed().await;
        self.end.get().cloned().unwrap_or_else(|| "its task ended".to_owned())
    }

    /// The local (host) IP of the tunnel — use this as the RTP `receiverIP`.
    pub fn host_ip(&self) -> IpAddr {
        self.host_ip
    }

    /// The remote (device) IP of the tunnel.
    pub fn peer_ip(&self) -> IpAddr {
        self.peer_ip
    }

    /// Bind a local UDP port for connectionless send/receive. Pass 0 to let
    /// the stack choose a free port (returned in [`UdpSocketHandle::local_port`]).
    pub async fn bind_udp(&self, port: u16) -> Result<UdpSocketHandle, std::io::Error> {
        let (res_tx, res_rx) = oneshot::channel();
        if self
            .sender
            .send(HandleMessage::BindUdp { port, res: res_tx })
            .is_err()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NetworkUnreachable,
                "adapter closed",
            ));
        }
        match res_rx.await {
            Ok((local_port, recv_channel)) => Ok(UdpSocketHandle {
                local_port,
                recv_channel: tokio::sync::Mutex::new(recv_channel),
                send_channel: self.sender.clone(),
            }),
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "adapter closed",
            )),
        }
    }

    pub async fn connect(&mut self, port: u16) -> Result<StreamHandle, std::io::Error> {
        let (res_tx, res_rx) = oneshot::channel();
        if self
            .sender
            .send(HandleMessage::ConnectToPort {
                target: port,
                res: res_tx,
            })
            .is_err()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NetworkUnreachable,
                "adapter closed",
            ));
        }

        match timeout(std::time::Duration::from_secs(8), res_rx).await {
            Ok(Ok(r)) => {
                let (host_port, recv_channel) = r?;
                Ok(StreamHandle {
                    host_port,
                    recv_channel: Mutex::new(recv_channel),
                    send_channel: self.sender.clone(),
                    read_buffer: Vec::new(),
                    pending_writes: FuturesUnordered::new(),
                })
            }
            Ok(Err(_)) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "adapter closed",
            )),
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "channel recv timeout",
            )),
        }
    }

    #[cfg(feature = "pcap")]
    pub async fn pcap(&mut self, path: impl Into<PathBuf>) -> Result<(), std::io::Error> {
        let (res_tx, res_rx) = oneshot::channel();
        let path: PathBuf = path.into();

        if self
            .sender
            .send(HandleMessage::Pcap { path, res: res_tx })
            .is_err()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NetworkUnreachable,
                "adapter closed",
            ));
        }

        match res_rx.await {
            Ok(r) => r,
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "adapter closed",
            )),
        }
    }

    pub async fn close(&mut self) -> Result<(), std::io::Error> {
        if self.sender.send(HandleMessage::Die).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NetworkUnreachable,
                "adapter closed",
            ));
        }
        Ok(())
    }
}

/// A `Send + Sync + 'static` stream produced by [`AdapterHandle::connect`].
///
/// Implements [`tokio::io::AsyncRead`] and [`tokio::io::AsyncWrite`], so it can
/// be used anywhere a Tokio I/O stream is expected.
///
/// Dropping this handle automatically sends a `Close` message to the background
/// task, which sends a TCP FIN and cleans up connection state.
#[derive(Debug)]
pub struct StreamHandle {
    host_port: u16,
    // Mutex only exists to satisfy the `Sync` bound on `ReadWrite`; this is the
    // sole owner of the receiver, so it should never actually contend.
    recv_channel: Mutex<mpsc::UnboundedReceiver<Result<Vec<u8>, std::io::Error>>>,
    send_channel: mpsc::UnboundedSender<HandleMessage>,

    read_buffer: Vec<u8>,
    pending_writes: FuturesUnordered<oneshot::Receiver<Result<(), std::io::Error>>>,
}

impl StreamHandle {
    pub fn close(&mut self) {
        let _ = self.send_channel.send(HandleMessage::Close {
            host_port: self.host_port,
        });
    }
}

impl AsyncRead for StreamHandle {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        // 1) Serve from cache first.
        if !self.read_buffer.is_empty() {
            let n = buf.remaining().min(self.read_buffer.len());
            buf.put_slice(&self.read_buffer[..n]);
            self.read_buffer.drain(..n); // fewer allocs than to_vec + reassign
            return Poll::Ready(Ok(()));
        }

        // 2) Poll the channel directly; this registers the waker on Empty.
        let mut lock = self
            .recv_channel
            .lock()
            .expect("somehow the mutex was poisoned");
        // this should always return, since we're the only owner of the mutex. The mutex is only
        // used to satisfy the `Send` bounds of ReadWrite.
        let mut extend_slice = Vec::new();
        let res = match lock.poll_recv(cx) {
            Poll::Pending => Poll::Pending,

            // Disconnected/ended: map to BrokenPipe
            Poll::Ready(None) => Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "channel closed",
            ))),

            // Got a chunk: copy what fits; cache the tail.
            Poll::Ready(Some(res)) => match res {
                Ok(data) => {
                    let n = buf.remaining().min(data.len());
                    buf.put_slice(&data[..n]);
                    if n < data.len() {
                        extend_slice = data[n..].to_vec();
                    }
                    Poll::Ready(Ok(()))
                }
                Err(e) => Poll::Ready(Err(e)),
            },
        };
        std::mem::drop(lock);
        self.read_buffer.extend(extend_slice);
        res
    }
}

impl AsyncWrite for StreamHandle {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<Result<usize, std::io::Error>> {
        trace!("poll psh {}", buf.len());
        let (tx, rx) = oneshot::channel();
        self.send_channel
            .send(HandleMessage::Send {
                host_port: self.host_port,
                data: buf.to_vec(),
                res: tx,
            })
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "channel closed"))?;
        self.pending_writes.push(rx);
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Result<(), std::io::Error>> {
        while let Poll::Ready(maybe) = self.pending_writes.poll_next_unpin(cx) {
            match maybe {
                Some(Ok(Ok(()))) => {}
                Some(Ok(Err(e))) => return Poll::Ready(Err(e)),
                Some(Err(_canceled)) => {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::BrokenPipe,
                        "channel closed",
                    )));
                }
                None => break, // nothing pending
            }
        }
        if self.pending_writes.is_empty() {
            Poll::Ready(Ok(()))
        } else {
            Poll::Pending
        }
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), std::io::Error>> {
        // Just a drop will close the channel, which will trigger a close
        std::task::Poll::Ready(Ok(()))
    }
}

impl Drop for StreamHandle {
    fn drop(&mut self) {
        let _ = self.send_channel.send(HandleMessage::Close {
            host_port: self.host_port,
        });
    }
}

/// A bound UDP port on the userspace stack. Connectionless: [`recv`] yields
/// whole datagrams and [`send_to`] sends to a peer port. Dropping it unbinds
/// the port.
#[derive(Debug)]
pub struct UdpSocketHandle {
    local_port: u16,
    // Mutex only to satisfy `Sync`; this is the sole owner of the receiver.
    recv_channel: tokio::sync::Mutex<mpsc::UnboundedReceiver<UdpDatagram>>,
    send_channel: mpsc::UnboundedSender<HandleMessage>,
}

impl UdpSocketHandle {
    /// The local port datagrams are received on (and the source port of sends).
    pub fn local_port(&self) -> u16 {
        self.local_port
    }

    /// Await the next inbound datagram. Returns `BrokenPipe` if the stack closed.
    pub async fn recv(&self) -> Result<UdpDatagram, std::io::Error> {
        let mut lock = self.recv_channel.lock().await;
        match lock.recv().await {
            Some(dg) => Ok(dg),
            None => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "adapter closed",
            )),
        }
    }

    /// Send a datagram from `local_port` to the peer's `destination_port`.
    pub async fn send_to(
        &self,
        destination_port: u16,
        data: Vec<u8>,
    ) -> Result<(), std::io::Error> {
        let (res_tx, res_rx) = oneshot::channel();
        self.send_channel
            .send(HandleMessage::SendUdp {
                source_port: self.local_port,
                destination_port,
                data,
                res: res_tx,
            })
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "adapter closed"))?;
        match res_rx.await {
            Ok(r) => r,
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "adapter closed",
            )),
        }
    }
}

impl Drop for UdpSocketHandle {
    fn drop(&mut self) {
        let _ = self.send_channel.send(HandleMessage::UnbindUdp {
            port: self.local_port,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::Adapter;
    use crate::packets::{IpParseError, Ipv6Packet, ProtocolNumber, TcpFlags, TcpPacket};
    use std::net::Ipv6Addr;
    use std::pin::Pin;
    use std::sync::{Arc, atomic::{AtomicU32, Ordering}};
    use std::task::Context;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, ReadBuf};
    use tokio::time::Instant;

    const HOST: Ipv6Addr = Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 1);
    const PEER: Ipv6Addr = Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 2);
    const ECHO: u16 = 80;
    const SILENT: u16 = 81;
    const CLOSED: u16 = 82;
    /// Answers the third SYN.
    const SLOW: u16 = 83;

    /// A peer that echoes on some ports. Returns how many SYNs the silent port got, too.
    fn peer() -> (AdapterHandle, Arc<AtomicU32>) {
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        let silent = answer(theirs);
        (Adapter::new(Box::new(ours), HOST.into(), PEER.into()).to_async_handle(), silent)
    }

    fn answer(mut theirs: DuplexStream) -> Arc<AtomicU32> {
        let silent = Arc::new(AtomicU32::new(0));
        let count = silent.clone();
        tokio::spawn(async move {
            let (mut buf, mut slow) = (Vec::new(), 0);
            loop {
                while let IpParseError::Ok { packet, bytes_consumed } = Ipv6Packet::parse(&buf, &None) {
                    buf.drain(..bytes_consumed);
                    let tcp = TcpPacket::parse(&packet.payload).expect("tcp");
                    let (port, end) = (tcp.destination_port, tcp.sequence_number.wrapping_add(tcp.payload.len() as u32));
                    let ack = || TcpFlags { ack: true, ..Default::default() };
                    let (seq, end, flags) = match (port, tcp.flags.syn) {
                        (SILENT, true) => {
                            count.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        (CLOSED, true) => (0, end.wrapping_add(1), TcpFlags { rst: true, ..ack() }),
                        (SLOW, true) if slow < 2 => {
                            slow += 1;
                            continue;
                        }
                        (_, true) => (5000, end.wrapping_add(1), TcpFlags { syn: true, ..ack() }),
                        (_, false) if tcp.payload.is_empty() => continue,
                        (_, false) => (tcp.acknowledgment_number, end, TcpFlags { psh: true, ..ack() }),
                    };
                    let answer = TcpPacket::create(PEER.into(), HOST.into(), port, tcp.source_port, seq, end, flags, 60000, &[], &tcp.payload);
                    let answer = Ipv6Packet::create(PEER, HOST, ProtocolNumber::Tcp, 64, &answer);
                    if theirs.write_all(&answer).await.is_err() {
                        return;
                    }
                }
                if theirs.read_buf(&mut buf).await.unwrap_or(0) == 0 {
                    return;
                }
            }
        });
        silent
    }

    /// A line that loses packets on the way to the peer, and counts how often somebody looks whether anything came.
    #[derive(Debug)]
    struct Line {
        end: DuplexStream,
        is_lost: fn(u32) -> bool,
        sent: u32,
        looks: Arc<AtomicU32>,
    }

    impl AsyncRead for Line {
        fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
            self.looks.fetch_add(1, Ordering::Relaxed);
            Pin::new(&mut self.end).poll_read(cx, buf)
        }
    }

    impl AsyncWrite for Line {
        /// Every write is one whole packet, because this line is never full.
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, packet: &[u8]) -> Poll<std::io::Result<usize>> {
            self.sent += 1;
            if (self.is_lost)(self.sent) {
                return Poll::Ready(Ok(packet.len()));
            }
            Pin::new(&mut self.end).poll_write(cx, packet)
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Pin::new(&mut self.end).poll_flush(cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Pin::new(&mut self.end).poll_shutdown(cx)
        }
    }

    fn over_line(is_lost: fn(u32) -> bool) -> (Adapter, Arc<AtomicU32>) {
        let (end, theirs) = tokio::io::duplex(1 << 20);
        answer(theirs);
        let looks = Arc::new(AtomicU32::new(0));
        let line = Line { end, is_lost, sent: 0, looks: looks.clone() };
        (Adapter::new(Box::new(line), HOST.into(), PEER.into()), looks)
    }

    async fn echo(stream: &mut StreamHandle) {
        stream.write_all(b"hello").await.expect("written");
        let mut answer = [0; 5];
        stream.read_exact(&mut answer).await.expect("an answer");
        assert_eq!(&answer, b"hello");
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_port_holds_up_nobody_else() {
        let (mut handle, _) = peer();
        let mut open = handle.connect(ECHO).await.expect("open");
        let mut other = handle.clone();
        let dial = tokio::spawn(async move { other.connect(SILENT).await.map(drop).map_err(|e| e.kind()) });
        tokio::time::sleep(Duration::from_millis(20)).await;
        let start = Instant::now();
        echo(&mut open).await;
        echo(&mut handle.connect(ECHO).await.expect("a second one")).await;
        assert!(start.elapsed() < Duration::from_millis(50), "{:?}", start.elapsed());
        assert_eq!(dial.await.expect("no panic"), Err(std::io::ErrorKind::TimedOut));
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_dials_on_for_a_caller_that_gave_up() {
        let (mut handle, silent) = peer();
        assert!(timeout(Duration::from_millis(500), handle.connect(SILENT)).await.is_err());
        tokio::time::sleep(Duration::from_millis(300)).await;
        let dialled = silent.load(Ordering::Relaxed);
        tokio::time::sleep(Duration::from_secs(20)).await;
        assert_eq!(silent.load(Ordering::Relaxed), dialled);
        echo(&mut handle.connect(ECHO).await.expect("open")).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_port_refuses_at_once_and_a_lost_syn_is_repeated() {
        let (mut handle, _) = peer();
        let start = Instant::now();
        assert_eq!(handle.connect(CLOSED).await.map(drop).map_err(|e| e.kind()), Err(std::io::ErrorKind::ConnectionReset));
        assert!(start.elapsed() < Duration::from_millis(50));
        echo(&mut handle.connect(SLOW).await.expect("the third try")).await;
        assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    }

    /// Whenever a timer of the tunnel ends, it looks at the line again.
    #[tokio::test(start_paused = true)]
    async fn an_idle_tunnel_sets_no_timer() {
        let (adapter, looks) = over_line(|_| false);
        let mut handle = adapter.to_async_handle();
        let mut stream = handle.connect(ECHO).await.expect("open");
        echo(&mut stream).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let before = looks.load(Ordering::Relaxed);
        tokio::time::sleep(Duration::from_secs(3600)).await;
        assert_eq!(looks.load(Ordering::Relaxed), before);
        echo(&mut stream).await;
    }

    /// Once it has given up nothing is under way any more, and it must not wait for a timer that is not set.
    #[tokio::test(start_paused = true)]
    async fn an_adapter_alone_gives_up_on_a_silent_port() {
        let (mut adapter, _) = over_line(|_| true);
        let dial = crate::stream::AdapterStream::connect(&mut adapter, ECHO);
        let end = timeout(Duration::from_secs(12), dial).await.expect("an end");
        assert_eq!(end.map(drop).map_err(|e| e.kind()), Err(std::io::ErrorKind::TimedOut));
    }

    /// An adapter without a task of its own has only the timer that an idle tunnel does without, so it is tried, too.
    #[tokio::test(start_paused = true)]
    async fn what_is_lost_is_repeated() {
        let losses: [fn(u32) -> bool; 5] = [|n| n <= 2, |n| n == 3, |n| n % 2 == 0, |n| n % 3 == 0, |n| n % 7 == 0];
        for (which, is_lost) in losses.into_iter().enumerate() {
            let (mut adapter, _) = over_line(is_lost);
            let alone = async {
                for _ in 0..20 {
                    let mut stream = crate::stream::AdapterStream::connect(&mut adapter, ECHO).await.expect("open");
                    stream.psh(b"hello").await.expect("written");
                    assert_eq!(stream.recv().await.expect("an answer"), b"hello");
                }
            };
            timeout(Duration::from_secs(30), alone).await.unwrap_or_else(|_| panic!("loss {which}, alone"));

            let mut handle = over_line(is_lost).0.to_async_handle();
            let shared = async {
                for _ in 0..20 {
                    let mut stream = handle.connect(ECHO).await.expect("open");
                    echo(&mut stream).await;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    echo(&mut stream).await;
                }
            };
            timeout(Duration::from_secs(90), shared).await.unwrap_or_else(|_| panic!("loss {which}, with a task"));
        }
    }

    /// The line is full when a datagram and something to acknowledge come together, and then somebody asks for something else.
    #[tokio::test(start_paused = true)]
    async fn a_datagram_does_not_wait_for_the_next_packet() {
        let (ours, mut theirs) = tokio::io::duplex(128);
        let mut handle = Adapter::new(Box::new(ours), HOST.into(), PEER.into()).to_async_handle();
        let (socket, other) = (handle.bind_udp(7000).await.expect("bound"), handle.bind_udp(7001).await.expect("bound"));
        let say = |to: u16, seq: u32, ack: u32, flags: TcpFlags, data: &[u8]| {
            let tcp = TcpPacket::create(PEER.into(), HOST.into(), ECHO, to, seq, ack, flags, 60000, &[], data);
            Ipv6Packet::create(PEER, HOST, ProtocolNumber::Tcp, 64, &tcp)
        };
        let mut buf = [0; 128];
        let (stream, syn) = tokio::join!(handle.connect(ECHO), async {
            let n = theirs.read(&mut buf).await.expect("a SYN");
            let syn = TcpPacket::parse(&buf[40..n]).expect("tcp");
            let flags = TcpFlags { syn: true, ack: true, ..Default::default() };
            theirs.write_all(&say(syn.source_port, 5000, syn.sequence_number.wrapping_add(1), flags, &[])).await.expect("sent");
            theirs.read_exact(&mut buf[..60]).await.expect("an ACK");
            syn
        });
        let _stream = stream.expect("open");

        socket.send_to(9, vec![0; 72]).await.expect("8 bytes are left on the line");
        let flags = TcpFlags { psh: true, ack: true, ..Default::default() };
        let mut both = say(syn.source_port, 5001, syn.sequence_number.wrapping_add(1), flags, b"x");
        let datagram = crate::packets::UdpPacket::create(PEER.into(), HOST.into(), 9, 7000, b"hi");
        both.extend(Ipv6Packet::create(PEER, HOST, ProtocolNumber::Udp, 64, &datagram));
        theirs.write_all(&both).await.expect("sent");
        tokio::time::sleep(Duration::from_millis(10)).await;
        drop(other);
        tokio::time::sleep(Duration::from_millis(10)).await;
        theirs.read_exact(&mut [0; 120 + 60]).await.expect("the line is free again");

        let got = timeout(Duration::from_secs(5), socket.recv()).await.expect("no other packet has to come first");
        assert_eq!(got.expect("a datagram").data, b"hi");
    }
}
