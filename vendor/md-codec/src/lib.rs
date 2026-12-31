//! # `md-codec`
//!
//! Reference implementation of the **Mnemonic Descriptor (MD)** format —
//! an engravable backup format for [BIP 388 wallet policies][bip388].
//!
//! [bip388]: https://github.com/bitcoin/bips/blob/master/bip-0388.mediawiki
//!
//! Wire format, version 1: bit-aligned payload, sparse per-`@N` TLV
//! overrides, 7-bit single-payload header (5-bit version, chunk flag 0,
//! `divergent_paths` flag), 6-bit bytecode tag space, symbol-aligned codex32
//! wrapping with HRP `"md"`. The bit after the version tells a chunk from a
//! single card. See `design/VERSIONS.md` for the version rule.
//!
//! The decoder reads version 1 and refuses every other version and every
//! field it does not know.
//!
//! For **new wallet backups** enable `derive` and use
//! `md_codec::authoring::{pack_account_key, encode_md1_string, split}`.
//! The low-level writers ([`encode_payload`], [`encode_md1_string`],
//! [`split`]) apply wire admission and the miniscript type check. Without
//! `derive` that check cannot run, so no writer makes a new card. The
//! `*_unadmitted` writers re-emit a card that already exists, unchecked.

#[cfg(feature = "derive")]
pub mod authoring;
pub mod bch;
pub mod bch_decode;

pub mod bitstream;
pub mod canonical_origin;
pub mod canonicalize;
pub mod chunk;
pub mod codex32;
pub mod compose;
pub mod coordinator;
pub mod decode;
pub mod derive;
#[cfg(feature = "derive")]
pub mod descriptor_route;
pub mod encode;
pub mod error;
pub mod header;
pub mod identity;
pub mod nums;
pub mod origin_path;
pub mod phrase;
pub mod policy_shape;
// The `@N`-template renderer is pure AST string-walking (no miniscript/derive
// dependency); it sources the NUMS H-point from the ungated `nums` module, so
// it is unconditional — available with or without the `derive` feature.
pub mod render;
pub mod same_key;
pub mod skeleton;
pub mod tag;
pub mod test_vectors;
#[cfg(feature = "derive")]
pub mod tie;
pub mod tlv;
#[cfg(feature = "derive")]
pub mod to_miniscript;
pub mod tree;
pub mod use_site_path;
pub mod validate;
pub mod varint;

pub use canonicalize::canonicalize_placeholder_indices;
pub use chunk::{
    ChunkHeader, CorrectionDetail, correct_chunks, decode_with_correction, derive_chunk_set_id,
    reassemble, reassemble_with_opts, split, split_unadmitted,
};
pub use decode::{
    DecodeOpts, decode_md1_string, decode_md1_string_with_opts, decode_payload,
    decode_payload_with_opts,
};
pub use encode::{Descriptor, encode_md1_string, encode_payload, encode_payload_unadmitted};
pub use error::Error;
pub use header::Header;
pub use identity::{
    Md1EncodingId, WalletDescriptorTemplateId, WalletPolicyId, compute_md1_encoding_id,
    compute_wallet_descriptor_template_id, compute_wallet_policy_id, validate_presence_byte,
};
pub use origin_path::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
pub use phrase::Phrase;
pub use render::{RenderError, descriptor_to_template};
pub use tag::Tag;
#[cfg(feature = "derive")]
pub use tie::compute_wallet_tie;
pub use tlv::{AccountKey, TlvSection};
#[cfg(feature = "derive")]
pub use to_miniscript::{
    has_hardened_use_site, to_miniscript_descriptor, to_miniscript_descriptor_multipath,
    to_miniscript_descriptor_multipath_with_network, to_miniscript_descriptor_with_network,
};

#[cfg(any(test, doctest))]
mod readme_doctests;
