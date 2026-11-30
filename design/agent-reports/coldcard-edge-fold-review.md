# coldcard-edge fold review (f5afc568..HEAD)
(a) I-1 fixed: 20 combos (mainnet/testnet/mixed xpub-tpub in internal key or leaf, --network default/mainnet/testnet/regtest/signet) all exit 1 when any key mismatches, exit 0 only when all match. Minors 1,2,3,5,7 fixed.
(b) Mutations: I-1 check off -> both new tests fail; extension() forced json -> unit test fails; case-sensitive suffix -> case test fails; warnings moved before write -> failed_write test fails. SURVIVOR: dropping the `!named` guard in output_name_warning is not caught.
(c) No regression found: extension() has no non-Edge callers beyond the signature change; 12 other emitters only gained `_inputs`; warnings still print once on success; stdout untouched.
Minor: tests/export_wallet_coldcard_edge.rs coldcard_edge_json_output_extension_warns, second case (40-char stem, --wallet-name, .json) only asserts absence of ".txt and .json"; it would still pass if the stem warning fired. Assert stderr lacks "first dot".
Critical/Important: none.
