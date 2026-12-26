use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

const LOCALHOST: Ipv4Addr = Ipv4Addr::LOCALHOST;

enum Fault {
    Close,
    Reset,
    Silent,
    Reply(&'static [u8]),
}

async fn peer(fault: Fault) -> (TcpStream, u16, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind((LOCALHOST, 0)).await.expect("listen on loopback");
    let port = listener.local_addr().expect("local address").port();
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("accept on loopback");
        let mut bytes = [0; 1024];
        let count = socket.read(&mut bytes).await.expect("read request");
        assert_ne!(count, 0);
        match fault {
            Fault::Close => {
                socket.shutdown().await.expect("finish writing");
                tokio::io::copy(&mut socket, &mut tokio::io::sink()).await.expect("drain request");
            }
            Fault::Reset => SockRef::from(&socket).set_linger(Some(Duration::ZERO)).expect("reset on drop"),
            Fault::Silent => std::future::pending::<()>().await,
            Fault::Reply(reply) => {
                socket.write_all(reply).await.expect("send reply");
                socket.shutdown().await.expect("finish writing");
                tokio::io::copy(&mut socket, &mut tokio::io::sink()).await.expect("drain request");
            }
        }
    });
    let socket = dial(SocketAddr::new(LOCALHOST.into(), port), None).await.expect("dial loopback");
    (socket, port, task)
}

fn assert_failure<T>(result: Result<T, RouteFailure>, stage: Stage, port: u16, source: PortSource, error: &str) -> RouteFailure {
    let failure = result.err().expect("the peer stopped");
    assert_eq!((failure.stage, failure.port, failure.port_source), (stage, Some(port), source));
    assert!(failure.error.starts_with(error), "{failure}");
    failure
}

#[tokio::test]
async fn refused_tcp_identifies_which_port_was_dialed() {
    let listener = TcpListener::bind((LOCALHOST, 0)).await.expect("listen on loopback");
    let port = listener.local_addr().expect("local address").port();
    drop(listener);
    let start = Instant::now();
    let first = Step::at(Stage::FirstTcp, start, port, PortSource::LastGood);
    let result = dial_itself(LOCALHOST, port, None, first).await;
    let failure = assert_failure(result, Stage::FirstTcp, port, PortSource::LastGood, "ConnectionRefused");
    assert!(failure.error.contains("errno"));
    let second = Step::at(Stage::SecondTcp, start, port, PortSource::ListenerReply);
    let result = dial_listener(LOCALHOST, port, None, &second, start + TIME_TO_ENTER).await;
    assert_failure(result, Stage::SecondTcp, port, PortSource::ListenerReply, "ConnectionRefused");
}

#[tokio::test]
async fn pairing_close_reset_silence_and_bad_json_are_distinguished() {
    let record = RpPairingFile::generate("test record").to_bytes();
    for (fault, error) in [
        (Fault::Close, "UnexpectedEof"),
        (Fault::Reset, "ConnectionReset"),
        (Fault::Silent, "timeout"),
        (Fault::Reply(b"RPPairing\x00\x01!"), "invalid_json"),
    ] {
        let (socket, port, task) = peer(fault).await;
        let start = Instant::now();
        let step = Step::at(Stage::PairingCheck, start, port, PortSource::Bonjour);
        let budget = Duration::from_millis(100);
        let result = check_pairing(socket, &record, step, start + budget).await;
        let failure = assert_failure(result, Stage::PairingCheck, port, PortSource::Bonjour, error);
        if error == "timeout" {
            assert!(failure.ms >= budget.as_millis());
            task.abort();
        } else {
            task.await.expect("peer finished");
        }
    }
}

#[tokio::test]
async fn listener_bad_reply_stays_at_the_control_port() {
    let (socket, port, task) = peer(Fault::Reply(b"RPPairing\x00\x02{}")).await;
    let mut control = RemotePairingClient::new(RpPairingSocket::new(socket), NAME);
    let start = Instant::now();
    let step = Step::at(Stage::Listener, start, port, PortSource::Usual);
    let result = request_listener(&mut control, step, start + TIME_TO_ENTER).await;
    assert_failure(result, Stage::Listener, port, PortSource::Usual, "unexpected_reply");
    drop(control);
    task.await.expect("peer finished");
}

#[tokio::test]
async fn tls_uses_the_port_returned_by_the_listener() {
    let (socket, port, task) = peer(Fault::Reply(b"\x00\x03\x03\x00\x00")).await;
    let start = Instant::now();
    let step = Step::at(Stage::Tls, start, port, PortSource::ListenerReply);
    let result = secure(socket, &[0; 32], step, start + TIME_TO_ENTER).await;
    assert_failure(result, Stage::Tls, port, PortSource::ListenerReply, "idevice 16/0");
    task.await.expect("peer finished");
}

#[tokio::test]
async fn directory_close_uses_the_port_returned_by_the_tunnel() {
    let (socket, port, task) = peer(Fault::Close).await;
    let start = Instant::now();
    let step = Step::at(Stage::ServiceDirectory, start, port, PortSource::TunnelReply);
    let result = read_directory(std::future::ready(Ok(socket)), step, start + TIME_TO_ENTER).await;
    assert_failure(result, Stage::ServiceDirectory, port, PortSource::TunnelReply, "UnexpectedEof");
    task.await.expect("peer finished");
}
