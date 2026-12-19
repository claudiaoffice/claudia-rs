//! The windows' side of the program (D3080): each window's `WebSocket`, protocol 4's handshake and dispatch (Taiga
//! #1042), and the document host's words in protocol 4's (Taiga #1053).

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the window module calls it (Taiga #1042); until that is merged, only the tests do"
    )
)]
pub(crate) mod host_to_protocol;
