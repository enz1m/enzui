//! Wire types, length-prefixed JSON framing, and HMAC proofs shared by the
//! `enzui-center` daemon and app connectors. The connector owns transport and
//! peer credential checks.

#![cfg_attr(docsrs, feature(doc_cfg))]
pub mod framing;
pub mod mac;
pub mod proof;
pub mod protocol;
