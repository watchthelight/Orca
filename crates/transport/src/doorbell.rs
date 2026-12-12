// <wtl> project: orca | file: crates/transport/src/doorbell.rs | author: watchthelight </wtl>
//! The doorbell: the endpoint a code stands for, on the host's side, and the ringing of it on
//! the guest's side.
//!
//! Exchange (docs/architecture/invitations.md, "Joining by code"): the guest opens one stream
//! and sends exactly 32 bytes, the code proof. If it is right the host answers with a ticket
//! that carries a one-time pass and finishes. If it is wrong, late or not 32 bytes, the host
//! closes with code 2 and counts a failure. It never says which of those it was.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use iroh::{Endpoint, endpoint::Connection};
use orca_protocol::{
    close,
    invite::{
        DOORBELL_PROOF_LEN, EXPORT_DOORBELL_PROOF, MAX_TICKET_BYTES, Ticket, code_proof,
        random_secret,
    },
};
use tokio::{sync::oneshot, time::timeout};

use crate::{FIRST_FRAME_TIMEOUT, invites::Attempt, listener::Shared, net};

/// What the listener keeps of a running doorbell.
pub(crate) struct Handle {
    pub(crate) id: u64,
    stop: Option<oneshot::Sender<()>>,
    pub(crate) key: [u8; 32],
    pub(crate) addrs: Vec<SocketAddr>,
}

impl Handle {
    pub(crate) const fn new(
        id: u64,
        stop: oneshot::Sender<()>,
        key: [u8; 32],
        addrs: Vec<SocketAddr>,
    ) -> Self {
        Self { id, stop: Some(stop), key, addrs }
    }

    /// Tells the doorbell to close its endpoint.
    pub(crate) fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Answers at the doorbell of code `id` until told to stop.
pub(crate) async fn run(
    shared: Arc<Shared>,
    bell: Endpoint,
    id: u64,
    code_key: [u8; 32],
    mut stop: oneshot::Receiver<()>,
) {
    loop {
        let incoming = tokio::select! {
            incoming = bell.accept() => incoming,
            _ = &mut stop => break,
        };
        let Some(incoming) = incoming else { break };
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            let _ = timeout(FIRST_FRAME_TIMEOUT, serve(&shared, id, &code_key, &conn)).await;
            // Whatever happened, a connection that is still open here did not earn an answer.
            conn.close(close::REFUSED.into(), b"");
        });
    }
    bell.close().await;
}

/// One ring. Returns when the answer was sent or the guest was turned away.
async fn serve(shared: &Shared, id: u64, code_key: &[u8; 32], conn: &Connection) {
    let Ok((mut send, mut recv)) = conn.accept_bi().await else { return };
    let Ok(exported) = net::exported(conn, EXPORT_DOORBELL_PROOF) else { return };
    // One byte more than a proof, so a longer message is told from a right one.
    let mut proof = [0u8; DOORBELL_PROOF_LEN + 1];
    let mut filled = 0;
    let finished = loop {
        match recv.read(&mut proof[filled..]).await {
            Ok(Some(n)) => {
                filled += n;
                if filled > DOORBELL_PROOF_LEN {
                    break false;
                }
            }
            Ok(None) => break true,
            Err(_) => return,
        }
    };
    let correct = finished && filled == DOORBELL_PROOF_LEN && {
        let expected = code_proof(code_key, &exported);
        let mut given = [0u8; DOORBELL_PROOF_LEN];
        given.copy_from_slice(&proof[..DOORBELL_PROOF_LEN]);
        expected == orca_protocol::Proof(given)
    };
    let Ok(pass) = random_secret() else { return };
    match shared.doorbell_attempt(id, correct, pass) {
        Attempt::Granted => {
            let Ok(ticket) = shared.ticket(pass) else { return };
            let Ok(bytes) = ticket.to_bytes() else { return };
            debug_assert!(bytes.len() <= MAX_TICKET_BYTES);
            if send.write_all(&bytes).await.is_ok() && send.finish().is_ok() {
                let _ = timeout(Duration::from_secs(2), send.stopped()).await;
            }
        }
        Attempt::Wrong | Attempt::Burned | Attempt::Stale => {}
    }
}

/// Reads a ticket the doorbell sent.
pub(crate) async fn read_ticket(conn: &Connection, code_key: &[u8; 32]) -> Result<Ticket, String> {
    let exported = net::exported(conn, EXPORT_DOORBELL_PROOF)?;
    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    let proof = code_proof(code_key, &exported);
    send.write_all(&proof.0).await.map_err(|e| e.to_string())?;
    send.finish().map_err(|e| e.to_string())?;
    let bytes = recv.read_to_end(MAX_TICKET_BYTES).await.map_err(|e| e.to_string())?;
    Ticket::from_bytes(&bytes).map_err(|e| e.to_string())
}
