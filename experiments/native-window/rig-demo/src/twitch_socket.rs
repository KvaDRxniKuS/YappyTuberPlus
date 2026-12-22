//! Experimental synchronous EventSub WebSocket transport for a background
//! worker. Not connected to playback. No token is sent over this socket.
//! Twitch's HTTPS subscription API associates subscriptions with the session.
#[cfg(windows)]
mod windows {
 use std::{io,net::{TcpStream,ToSocketAddrs},time::Duration};
 use tungstenite::{protocol::{Message,WebSocket,WebSocketConfig},stream::MaybeTlsStream,Error};
 const HOST:&str="eventsub.wss.twitch.tv";
 const INITIAL:&str="wss://eventsub.wss.twitch.tv/ws";
 const PREFIX:&str="wss://eventsub.wss.twitch.tv/ws?";
 const MAX:usize=1024*1024;

 // Reconnect URLs are opaque and may contain sensitive query parameters. Do
 // not log them; accept only the exact TLS host and path, no redirects/fragments.
 fn allowed_url(url:&str)->bool {
    url==INITIAL||url.strip_prefix(PREFIX).is_some_and(|q|!q.is_empty()&&q.len()<=4096&&q.bytes().all(|b|b.is_ascii_graphic()&&!matches!(b,b'#'|b'\\'|b'@')))
 }
 pub enum SocketEvent {Text(Vec<u8>),Idle,Control,Closed}
 pub struct EventSocket {socket:WebSocket<MaybeTlsStream<TcpStream>>}
 impl EventSocket {
  /// Resolve/connect/handshake synchronously; call only on a worker. DNS lookup
  /// itself is OS-controlled and is not guaranteed to respect the timeout.
  pub fn connect(reconnect:Option<&str>)->Result<Self,String>{
    let url=reconnect.unwrap_or(INITIAL);if !allowed_url(url){return Err("Twitch: недопустимый адрес EventSub".into());}
    let addresses=(HOST,443).to_socket_addrs().map_err(|_|"Twitch: не удалось найти EventSub")?;
    let mut stream=None;for addr in addresses.take(8){if let Ok(s)=TcpStream::connect_timeout(&addr,Duration::from_secs(5)){stream=Some(s);break;}}
    let stream=stream.ok_or("Twitch: не удалось подключиться к EventSub")?;
    stream.set_read_timeout(Some(Duration::from_secs(15))).map_err(|_|"Twitch: настройка сокета")?;
    stream.set_write_timeout(Some(Duration::from_secs(15))).map_err(|_|"Twitch: настройка сокета")?;
    let mut config=WebSocketConfig::default();config.max_message_size=Some(MAX);config.max_frame_size=Some(MAX);config.max_write_buffer_size=2*MAX;
    // tungstenite/rustls validates the peer certificate and exact hostname.
    // This low-level handshake does not follow HTTP redirects.
    let (mut socket,_)=tungstenite::client_tls_with_config(url,stream,Some(config),None).map_err(|_|"Twitch: ошибка защищённого WebSocket")?;
    let underlying=match socket.get_mut(){MaybeTlsStream::Rustls(s)=>&mut s.sock,_=>return Err("Twitch: незащищённый WebSocket отклонён".into())};
    underlying.set_read_timeout(Some(Duration::from_secs(2))).map_err(|_|"Twitch: настройка сокета")?;
    underlying.set_write_timeout(Some(Duration::from_secs(2))).map_err(|_|"Twitch: настройка сокета")?;
    Ok(Self{socket})
  }
  pub fn receive(&mut self)->Result<SocketEvent,String>{receive(&mut self.socket)}
 }
 fn receive<S:io::Read+io::Write>(socket:&mut WebSocket<S>)->Result<SocketEvent,String>{
    match socket.read(){
      Ok(Message::Text(s))=>Ok(SocketEvent::Text(s.into_bytes())),
      Ok(Message::Ping(_)|Message::Pong(_))=>Ok(SocketEvent::Control),
      Ok(Message::Close(_))|Err(Error::ConnectionClosed|Error::AlreadyClosed)=>Ok(SocketEvent::Closed),
      Ok(_)=>Err("Twitch: неподдерживаемое сообщение EventSub".into()),
      Err(Error::Io(e)) if matches!(e.kind(),io::ErrorKind::WouldBlock|io::ErrorKind::TimedOut)=>Ok(SocketEvent::Idle),
      Err(_)=>Err("Twitch: ошибка чтения EventSub".into()),
    }
 }
 #[cfg(test)] mod tests {
  use super::*;use std::net::TcpListener;
  #[test] fn limits_reconnect_host_without_exposing_query(){assert!(allowed_url(INITIAL));assert!(allowed_url("wss://eventsub.wss.twitch.tv/ws?session=abc%2Fdef"));for bad in ["ws://eventsub.wss.twitch.tv/ws", "wss://eventsub.wss.twitch.tv.evil/ws?x=1","wss://user@eventsub.wss.twitch.tv/ws?x=1","wss://eventsub.wss.twitch.tv/ws?x=1#fragment","wss://eventsub.wss.twitch.tv/ws?", "wss://eventsub.wss.twitch.tv/ws/other"]{assert!(!allowed_url(bad));}}
  #[test] fn receives_local_test_frames_and_rejects_binary(){let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();let server=std::thread::spawn(move||{let(stream,_)=listener.accept().unwrap();let mut s=tungstenite::accept(stream).unwrap();s.send(Message::Text("event".into())).unwrap();s.send(Message::Binary(vec![1,2])).unwrap();});let(mut client,_)=tungstenite::connect(format!("ws://{addr}/")).unwrap();match receive(&mut client).unwrap(){SocketEvent::Text(bytes)=>assert_eq!(bytes,b"event"),_=>panic!("missing text")};assert!(receive(&mut client).is_err());server.join().unwrap();}
 }
}
#[cfg(windows)] pub use windows::{EventSocket,SocketEvent};
