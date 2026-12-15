//! # `md-codec`
//!
//! Reference implementation of the **Mnemonic Descriptor (MD)** format —
//! an engravable backup format for [BIP 388 wallet policies][bip388].
//!
//! [bip388]: https://github.com/bitcoin/bips/blob/master/bip-0388.mediawiki
//!
//! v0.30 wire format: bit-aligned payload, sparse per-`@N` TLV overrides,
//! 5-bit single-payload header (4-bit version + `divergent_paths` flag),
//! 6-bit bytecode tag space, decoder auto-dispatch between single and chunked
//! payloads via the first 5-bit symbol's bit 0, symbol-aligned codex32
//! wrapping with HRP `"md"`. See `design/SPEC_v0_30_wire_format.md` for the
//! normative spec.
//!
//! The decoder accepts wire versions 4 and 8. The encoder emits version 4,
//! except for a `tr()` whose internal key is Liana's unspendable key
//! ([`tree::InternalKey::LianaUnspendable`]), which needs version 8's extra
//! kind bit in the `tr()` body (see [`encode::Descriptor::wire_version`]).
//!
//! For **new wallet backups** enable `derive` and use
//! `md_codec::authoring::{pack_account_key, encode_md1_string, split}`.
//! The original low-level writers apply wire admission only and remain
//! available without miniscript for compatibility with existing callers.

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
pub mod skeleton;
pub mod tag;
pub mod test_vectors;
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
pub use tlv::TlvSection;
#[cfg(feature = "derive")]
pub use to_miniscript::{
    has_hardened_use_site, to_miniscript_descriptor, to_miniscript_descriptor_multipath,
    to_miniscript_descriptor_multipath_with_network, to_miniscript_descriptor_with_network,
};

#[cfg(any(test, doctest))]
mod readme_doctests;
