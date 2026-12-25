//! The ports people come in by, with room for many to come at the same instant.

use std::{io, net::SocketAddr};

use tokio::net::{TcpListener, TcpSocket};

/// Connections that may wait to be let in. With the usual 128, some of many pages that come back
/// at once, as after the server starts again, are not heard and try again a whole second later.
const WAITING: u32 = 1024;

pub(crate) fn listen(address: SocketAddr) -> io::Result<TcpListener> {
    let socket = if address.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    // So that a server started again does not wait for the port. Windows needs nothing for that,
    // and there the same would let another program take it.
    #[cfg(unix)]
    socket.set_reuseaddr(true)?;
    socket.bind(address)?;
    socket.listen(WAITING)
}
