//! Nonblocking VTube Studio UDP transport. The caller controls lifetime and
//! ticks it once per shared project frame; this module never writes project data.
use crate::vtube_input::Endpoint;
use std::{io,net::{IpAddr,Ipv4Addr,SocketAddr,UdpSocket}};
pub struct VtubeUdp {socket:UdpSocket,target:SocketAddr,learned:Option<IpAddr>,broadcast:bool,next_hello:f64,last_time:f64,hello:Vec<u8>,warned:bool}
impl VtubeUdp {
 pub fn open(endpoint:&Endpoint)->Result<Self,String>{
    let socket=UdpSocket::bind((Ipv4Addr::UNSPECIFIED,endpoint.listen_port)).map_err(|e|format!("VTube Studio: порт {}: {e}",endpoint.listen_port))?;
    socket.set_nonblocking(true).map_err(|e|format!("VTube Studio: {e}"))?;
    socket.set_broadcast(true).map_err(|e|format!("VTube Studio: {e}"))?;
    let actual=socket.local_addr().map_err(|e|format!("VTube Studio: {e}"))?.port();
    let hello=format!("{{\"messageType\":\"iOSTrackingDataRequest\",\"time\":1,\"sentBy\":\"YappyTuberPlus\",\"ports\":[{actual}]}}").into_bytes();
    Ok(Self{socket,target:SocketAddr::new(endpoint.target,endpoint.port),learned:None,broadcast:endpoint.target==IpAddr::V4(Ipv4Addr::BROADCAST),next_hello:0.,last_time:0.,hello,warned:false})
 }
 /// Send periodic handshake and pass up to 64 packets to the caller. Malformed
 /// packets return false and cannot select a learned sender. No network wait.
 pub fn poll<F>(&mut self,now:f64,mut ingest:F)->Result<(),String> where F:FnMut(&[u8])->bool {
    if !now.is_finite()||now<self.last_time{return Err("VTube Studio: invalid transport clock".into());}self.last_time=now;
    if now>=self.next_hello {
        let target=self.learned.map(|ip|SocketAddr::new(ip,self.target.port())).unwrap_or(self.target);
        match self.socket.send_to(&self.hello,target){Ok(_)=>self.warned=false,Err(e)=>{if !self.warned{eprintln!("VTube Studio: не удалось отправить запрос: {e}");self.warned=true;}}}
        self.next_hello=now+0.2;
    }
    let mut packet=[0u8;65535];
    for _ in 0..64 {match self.socket.recv_from(&mut packet) {
        Ok((len,from))=>{
            if !self.broadcast && from.ip()!=self.target.ip(){continue;}
            if len>0 && ingest(&packet[..len]) && self.broadcast {self.learned=Some(from.ip());}
        }
        Err(e) if e.kind()==io::ErrorKind::WouldBlock=>break,
        Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
        Err(e)=>return Err(format!("VTube Studio: ошибка приёма: {e}")),
    }}Ok(())
 }
}
#[cfg(test)] mod tests {
 use super::*;
 use std::time::Duration;
 #[test] fn local_udp_hello_and_packet_without_real_tracker(){
    let server=UdpSocket::bind((Ipv4Addr::LOCALHOST,0)).unwrap();server.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let config=Endpoint{listen_port:0,target:IpAddr::V4(Ipv4Addr::LOCALHOST),port:server.local_addr().unwrap().port()};let mut transport=VtubeUdp::open(&config).unwrap();
    transport.poll(0.,|_|false).unwrap();let mut hello=[0u8;512];let (len,from)=server.recv_from(&mut hello).unwrap();let value:serde_json::Value=serde_json::from_slice(&hello[..len]).unwrap();assert_eq!(value["messageType"],"iOSTrackingDataRequest");assert_eq!(value["ports"][0],from.port());
    server.send_to(br#"{"Rotation":{"x":20}}"#,from).unwrap();let mut received=false;transport.poll(0.1,|bytes|{received=crate::vtube_input::parse_frame(bytes).is_ok();received}).unwrap();assert!(received);assert!(transport.poll(0.05,|_|true).is_err());
 }
}
