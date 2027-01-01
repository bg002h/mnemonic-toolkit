# Flag index {#flag-index}

Alphabetical cross-reference for every schema-enumerated flag
across the seven CLIs, grouped by subcommand. Source of truth is
`mnemonic-gui/src/schema/{mnemonic,md,ms,mk,mr,mt,me}.rs`. The leading
`--` is omitted in the link text. Click through for the full
syntax and refusal table at the matching per-flag section.

## `mnemonic` tab

10 subcommands. The per-subcommand chapters are at
[§42](#mnemonic-bundle) through [§4b](#mnemonic-slip39-combine).

### `mnemonic bundle` {#flag-index-mnemonic-bundle}

[`--account`](#mnemonic-bundle-account) ·
[`--descriptor`](#mnemonic-bundle-descriptor) ·
[`--descriptor-file`](#mnemonic-bundle-descriptor-file) ·
[`--json`](#mnemonic-bundle-json) ·
[`--language`](#mnemonic-bundle-language) ·
[`--multisig-path-family`](#mnemonic-bundle-multisig-path-family) ·
[`--network`](#mnemonic-bundle-network) ·
[`--no-engraving-card`](#mnemonic-bundle-no-engraving-card) ·
[`--passphrase`](#mnemonic-bundle-passphrase) ·
[`--passphrase-stdin`](#mnemonic-bundle-passphrase-stdin) ·
[`--passphrase-exact`](#mnemonic-bundle-passphrase-exact) ·
[`--privacy-preserving`](#mnemonic-bundle-privacy-preserving) ·
[`--self-check`](#mnemonic-bundle-self-check) ·
[`--slot`](#mnemonic-bundle-slot) ·
[`--scheme`](#mnemonic-bundle-scheme) ·
[`--threshold`](#mnemonic-bundle-threshold) ·
[`--untied`](#mnemonic-bundle-untied) ·
[`--path-exact`](#mnemonic-bundle-path-exact)

### `mnemonic verify-bundle` {#flag-index-mnemonic-verify-bundle}

[`--account`](#mnemonic-verify-bundle-account) ·
[`--allow-search-time`](#mnemonic-verify-bundle-allow-search-time) ·
[`--bundle-json`](#mnemonic-verify-bundle-bundle-json) ·
[`--descriptor`](#mnemonic-verify-bundle-descriptor) ·
[`--descriptor-file`](#mnemonic-verify-bundle-descriptor-file) ·
[`--json`](#mnemonic-verify-bundle-json) ·
[`--language`](#mnemonic-verify-bundle-language) ·
[`--md1`](#mnemonic-verify-bundle-md1) ·
[`--mk1`](#mnemonic-verify-bundle-mk1) ·
[`--ms1`](#mnemonic-verify-bundle-ms1) ·
[`--multisig-path-family`](#mnemonic-verify-bundle-multisig-path-family) ·
[`--network`](#mnemonic-verify-bundle-network) ·
[`--passphrase`](#mnemonic-verify-bundle-passphrase) ·
[`--passphrase-stdin`](#mnemonic-verify-bundle-passphrase-stdin) ·
[`--privacy-preserving`](#mnemonic-verify-bundle-privacy-preserving) ·
[`--slot`](#mnemonic-verify-bundle-slot) ·
[`--scheme`](#mnemonic-verify-bundle-scheme) ·
[`--threshold`](#mnemonic-verify-bundle-threshold)

### `mnemonic convert` {#flag-index-mnemonic-convert}

[`--account`](#mnemonic-convert-account) ·
[`--bip38-passphrase`](#mnemonic-convert-bip38-passphrase) ·
[`--bip38-passphrase-stdin`](#mnemonic-convert-bip38-passphrase-stdin) ·
[`--electrum-language`](#mnemonic-convert-electrum-language) ·
[`--electrum-version`](#mnemonic-convert-electrum-version) ·
[`--fingerprint`](#mnemonic-convert-fingerprint) ·
[`--from`](#mnemonic-convert-from) ·
[`--json`](#mnemonic-convert-json) ·
[`--language`](#mnemonic-convert-language) ·
[`--network`](#mnemonic-convert-network) ·
[`--passphrase`](#mnemonic-convert-passphrase) ·
[`--passphrase-stdin`](#mnemonic-convert-passphrase-stdin) ·
[`--passphrase-exact`](#mnemonic-convert-passphrase-exact) ·
[`--path`](#mnemonic-convert-path) ·
[`--path-exact`](#mnemonic-convert-path-exact) ·
[`--script-type`](#mnemonic-convert-script-type) ·
[`--scheme`](#mnemonic-convert-scheme) ·
[`--to`](#mnemonic-convert-to) ·
[`--xpub-prefix`](#mnemonic-convert-xpub-prefix)

### `mnemonic export-wallet` {#flag-index-mnemonic-export-wallet}

[`--account`](#mnemonic-export-wallet-account) ·
[`--bitcoin-core-version`](#mnemonic-export-wallet-bitcoin-core-version) ·
[`--descriptor`](#mnemonic-export-wallet-descriptor) ·
[`--format`](#mnemonic-export-wallet-format) ·
[`--multisig-path-family`](#mnemonic-export-wallet-multisig-path-family) ·
[`--network`](#mnemonic-export-wallet-network) ·
[`--out`](#mnemonic-export-wallet-out) ·
[`--path-exact`](#mnemonic-export-wallet-path-exact) ·
[`--range`](#mnemonic-export-wallet-range) ·
[`--slot`](#mnemonic-export-wallet-slot) ·
[`--taproot-internal-key`](#mnemonic-export-wallet-taproot-internal-key) ·
[`--scheme`](#mnemonic-export-wallet-scheme) ·
[`--threshold`](#mnemonic-export-wallet-threshold) ·
[`--timestamp`](#mnemonic-export-wallet-timestamp) ·
[`--wallet-name`](#mnemonic-export-wallet-wallet-name)

### `mnemonic derive-child` {#flag-index-mnemonic-derive-child}

[`--application`](#mnemonic-derive-child-application) ·
[`--dice-sides`](#mnemonic-derive-child-dice-sides) ·
[`--from`](#mnemonic-derive-child-from) ·
[`--index`](#mnemonic-derive-child-index) ·
[`--language`](#mnemonic-derive-child-language) ·
[`--length`](#mnemonic-derive-child-length) ·
[`--network`](#mnemonic-derive-child-network) ·
[`--passphrase`](#mnemonic-derive-child-passphrase) ·
[`--passphrase-stdin`](#mnemonic-derive-child-passphrase-stdin) ·
[`--passphrase-exact`](#mnemonic-derive-child-passphrase-exact)

### `mnemonic final-word` {#flag-index-mnemonic-final-word}

[`--from`](#mnemonic-final-word-from) ·
[`--json-out`](#mnemonic-final-word-json-out) ·
[`--language`](#mnemonic-final-word-language)

### `mnemonic seed-xor-split` {#flag-index-mnemonic-seed-xor-split}

[`--deterministic-from-master`](#mnemonic-seed-xor-split-deterministic-from-master) ·
[`--from`](#mnemonic-seed-xor-split-from) ·
[`--json-out`](#mnemonic-seed-xor-split-json-out) ·
[`--language`](#mnemonic-seed-xor-split-language) ·
[`--shares`](#mnemonic-seed-xor-split-shares)

### `mnemonic seed-xor-combine` {#flag-index-mnemonic-seed-xor-combine}

[`--json-out`](#mnemonic-seed-xor-combine-json-out) ·
[`--language`](#mnemonic-seed-xor-combine-language) ·
[`--share`](#mnemonic-seed-xor-combine-share) ·
[`--shares`](#mnemonic-seed-xor-combine-shares)

### `mnemonic slip39-split` {#flag-index-mnemonic-slip39-split}

[`--from`](#mnemonic-slip39-split-from) ·
[`--group`](#mnemonic-slip39-split-group) ·
[`--group-threshold`](#mnemonic-slip39-split-group-threshold) ·
[`--iteration-exponent`](#mnemonic-slip39-split-iteration-exponent) ·
[`--json-out`](#mnemonic-slip39-split-json-out) ·
[`--language`](#mnemonic-slip39-split-language) ·
[`--passphrase`](#mnemonic-slip39-split-passphrase) ·
[`--passphrase-stdin`](#mnemonic-slip39-split-passphrase-stdin) ·
[`--passphrase-exact`](#mnemonic-slip39-split-passphrase-exact)

### `mnemonic slip39-combine` {#flag-index-mnemonic-slip39-combine}

[`--json-out`](#mnemonic-slip39-combine-json-out) ·
[`--language`](#mnemonic-slip39-combine-language) ·
[`--passphrase`](#mnemonic-slip39-combine-passphrase) ·
[`--passphrase-stdin`](#mnemonic-slip39-combine-passphrase-stdin) ·
[`--share`](#mnemonic-slip39-combine-share) ·
[`--to`](#mnemonic-slip39-combine-to)

## `md` tab

12 subcommands. The per-subcommand chapters are at
[§52](#md-inspect) through [§59](#md-address), and
[`md compose`](#md-compose) through [`md decompose`](#md-decompose).

### `md inspect` {#flag-index-md-inspect}

[`--json`](#md-inspect-json)

### `md encode` {#flag-index-md-encode}

[`--context`](#md-encode-context) ·
[`--fingerprint`](#md-encode-fingerprint) ·
[`--force-chunked`](#md-encode-force-chunked) ·
[`--from-policy`](#md-encode-from-policy) ·
[`--json`](#md-encode-json) ·
[`--key`](#md-encode-key) ·
[`--network`](#md-encode-network) ·
[`--path`](#md-encode-path) ·
[`--policy-id-fingerprint`](#md-encode-policy-id-fingerprint) ·
[`--unspendable-key`](#md-encode-unspendable-key)

### `md decode` {#flag-index-md-decode}

[`--json`](#md-decode-json)

### `md verify` {#flag-index-md-verify}

[`--fingerprint`](#md-verify-fingerprint) ·
[`--key`](#md-verify-key) ·
[`--network`](#md-verify-network) ·
[`--template`](#md-verify-template)

### `md bytecode` {#flag-index-md-bytecode}

[`--json`](#md-bytecode-json)

### `md vectors` {#flag-index-md-vectors}

[`--out`](#md-vectors-out)

### `md compile` {#flag-index-md-compile}

[`--context`](#md-compile-context) ·
[`--json`](#md-compile-json) ·
[`--unspendable-key`](#md-compile-unspendable-key)

### `md address` {#flag-index-md-address}

[`--accept-tie-mismatch`](#md-address-accept-tie-mismatch) ·
[`--chain`](#md-address-chain) ·
[`--change`](#md-address-change) ·
[`--count`](#md-address-count) ·
[`--fingerprint`](#md-address-fingerprint) ·
[`--index`](#md-address-index) ·
[`--json`](#md-address-json) ·
[`--key`](#md-address-key) ·
[`--network`](#md-address-network) ·
[`--template`](#md-address-template)

### `md compose` {#flag-index-md-compose}

[`--experimental`](#md-compose-experimental) ·
[`--json`](#md-compose-json) ·
[`--md-only`](#md-compose-md-only) ·
[`--scheme`](#md-compose-scheme) ·
[`--spend-path`](#md-compose-spend-path) ·
[`--unspendable`](#md-compose-unspendable) ·
[`--wrapper`](#md-compose-wrapper)

### `md shape-key` {#flag-index-md-shape-key}

[`--descriptor`](#md-shape-key-descriptor)

### `md descriptor` {#flag-index-md-descriptor}

[`--accept-tie-mismatch`](#md-descriptor-accept-tie-mismatch) ·
[`--chain`](#md-descriptor-chain) ·
[`--change`](#md-descriptor-change) ·
[`--emit`](#md-descriptor-emit) ·
[`--experimental`](#md-descriptor-experimental) ·
[`--fingerprint`](#md-descriptor-fingerprint) ·
[`--from-mk1`](#md-descriptor-from-mk1) ·
[`--from-mk1-file`](#md-descriptor-from-mk1-file) ·
[`--group-size`](#md-descriptor-group-size) ·
[`--json`](#md-descriptor-json) ·
[`--key`](#md-descriptor-key) ·
[`--network`](#md-descriptor-network) ·
[`--out`](#md-descriptor-out) ·
[`--path`](#md-descriptor-path) ·
[`--seat`](#md-descriptor-seat) ·
[`--separator`](#md-descriptor-separator) ·
[`--template`](#md-descriptor-template) ·
[`--verify-against`](#md-descriptor-verify-against)

### `md decompose` {#flag-index-md-decompose}

[`--emit`](#md-decompose-emit) ·
[`--in`](#md-decompose-in) ·
[`--network`](#md-decompose-network)

## `ms` tab

6 subcommands. The per-subcommand chapters are at
[§62](#ms-inspect) through [§66](#ms-vectors), and
[`ms hashlock`](#ms-hashlock).

### `ms inspect` {#flag-index-ms-inspect}

[`--json`](#ms-inspect-json)

### `ms encode` {#flag-index-ms-encode}

[`--hex`](#ms-encode-hex) ·
[`--json`](#ms-encode-json) ·
[`--language`](#ms-encode-language) ·
[`--no-engraving-card`](#ms-encode-no-engraving-card) ·
[`--phrase`](#ms-encode-phrase)

### `ms decode` {#flag-index-ms-decode}

[`--json`](#ms-decode-json) ·
[`--language`](#ms-decode-language) ·
[`--out`](#ms-decode-out)

### `ms verify` {#flag-index-ms-verify}

[`--json`](#ms-verify-json) ·
[`--language`](#ms-verify-language) ·
[`--phrase`](#ms-verify-phrase)

### `ms vectors` {#flag-index-ms-vectors}

[`--pretty`](#ms-vectors-pretty)

### `ms hashlock` {#flag-index-ms-hashlock}

[`--emit-record`](#ms-hashlock-emit-record) ·
[`--group-size`](#ms-hashlock-group-size) ·
[`--hashlock-phrase`](#ms-hashlock-hashlock-phrase) ·
[`--hashlock-phrase-stdin`](#ms-hashlock-hashlock-phrase-stdin) ·
[`--hex`](#ms-hashlock-hex) ·
[`--in`](#ms-hashlock-in) ·
[`--json`](#ms-hashlock-json) ·
[`--kind`](#ms-hashlock-kind) ·
[`--method`](#ms-hashlock-method) ·
[`--no-engraving-card`](#ms-hashlock-no-engraving-card) ·
[`--out`](#ms-hashlock-out) ·
[`--phrase-looks-like-digest-ok`](#ms-hashlock-phrase-looks-like-digest-ok) ·
[`--random`](#ms-hashlock-random) ·
[`--random-phrase`](#ms-hashlock-random-phrase) ·
[`--replace`](#ms-hashlock-replace) ·
[`--separator`](#ms-hashlock-separator)

## `mk` tab

5 subcommands. The per-subcommand chapters are at
[§72](#mk-inspect) through [§76](#mk-vectors).

### `mk inspect` {#flag-index-mk-inspect}

[`--json`](#mk-inspect-json)

### `mk encode` {#flag-index-mk-encode}

[`--from-md1`](#mk-encode-from-md1) ·
[`--from-md1-set`](#mk-encode-from-md1-set) ·
[`--json`](#mk-encode-json) ·
[`--origin-fingerprint`](#mk-encode-origin-fingerprint) ·
[`--origin-path`](#mk-encode-origin-path) ·
[`--path-exact`](#mk-encode-path-exact) ·
[`--privacy-preserving`](#mk-encode-privacy-preserving) ·
[`--short-path`](#mk-encode-short-path) ·
[`--tie`](#mk-encode-tie) ·
[`--untied`](#mk-encode-untied) ·
[`--xpub`](#mk-encode-xpub)

### `mk decode` {#flag-index-mk-decode}

[`--json`](#mk-decode-json)

### `mk verify` {#flag-index-mk-verify}

[`--from-md1`](#mk-verify-from-md1) ·
[`--from-md1-set`](#mk-verify-from-md1-set) ·
[`--json`](#mk-verify-json) ·
[`--origin-fingerprint`](#mk-verify-origin-fingerprint) ·
[`--origin-path`](#mk-verify-origin-path) ·
[`--tie`](#mk-verify-tie) ·
[`--untied`](#mk-verify-untied) ·
[`--xpub`](#mk-verify-xpub)

### `mk vectors` {#flag-index-mk-vectors}

[`--out`](#mk-vectors-out) ·
[`--pretty`](#mk-vectors-pretty)

## `mr` tab

10 subcommands. The per-subcommand chapters are in the `mr` chapter (the first is [`mr decode`](#mr-decode), the last [`mr repair`](#mr-repair)).

### `mr decode` {#flag-index-mr-decode}

[`--card`](#mr-decode-card) ·
[`--network`](#mr-decode-network)

### `mr units` {#flag-index-mr-units}

[`--network`](#mr-units-network) ·
[`--scheme`](#mr-units-scheme) ·
[`--shape`](#mr-units-shape)

### `mr current` {#flag-index-mr-current}

[`--accept-tip`](#mr-current-accept-tip) ·
[`--beyond-horizon`](#mr-current-beyond-horizon) ·
[`--card`](#mr-current-card) ·
[`--height`](#mr-current-height) ·
[`--lead`](#mr-current-lead) ·
[`--min-lead`](#mr-current-min-lead) ·
[`--network`](#mr-current-network) ·
[`--shape`](#mr-current-shape) ·
[`--slot`](#mr-current-slot) ·
[`--time`](#mr-current-time)

### `mr procedure` {#flag-index-mr-procedure}

[`--network`](#mr-procedure-network)

### `mr verify` {#flag-index-mr-verify}

[`--accept-seed-language`](#mr-verify-accept-seed-language) ·
[`--against`](#mr-verify-against) ·
[`--card`](#mr-verify-card) ·
[`--digest`](#mr-verify-digest) ·
[`--keys`](#mr-verify-keys) ·
[`--keys-file`](#mr-verify-keys-file) ·
[`--network`](#mr-verify-network) ·
[`--passphrase-file`](#mr-verify-passphrase-file) ·
[`--seat-check`](#mr-verify-seat-check) ·
[`--seat-lines`](#mr-verify-seat-lines) ·
[`--seed-language`](#mr-verify-seed-language) ·
[`--seeds-file`](#mr-verify-seeds-file) ·
[`--set-id`](#mr-verify-set-id)

### `mr member` {#flag-index-mr-member}

[`--accept-clamped`](#mr-member-accept-clamped) ·
[`--accept-deadline`](#mr-member-accept-deadline) ·
[`--accept-seed-language`](#mr-member-accept-seed-language) ·
[`--accept-tie-mismatch`](#mr-member-accept-tie-mismatch) ·
[`--accept-tip`](#mr-member-accept-tip) ·
[`--accept-unconfirmed-seeds`](#mr-member-accept-unconfirmed-seeds) ·
[`--as`](#mr-member-as) ·
[`--beyond-horizon`](#mr-member-beyond-horizon) ·
[`--card`](#mr-member-card) ·
[`--next`](#mr-member-next) ·
[`--compromised`](#mr-member-compromised) ·
[`--epoch`](#mr-member-epoch) ·
[`--for-spend`](#mr-member-for-spend) ·
[`--height`](#mr-member-height) ·
[`--keys`](#mr-member-keys) ·
[`--keys-file`](#mr-member-keys-file) ·
[`--kits-updated`](#mr-member-kits-updated) ·
[`--lockup-no-window`](#mr-member-lockup-no-window) ·
[`--lockup-slot`](#mr-member-lockup-slot) ·
[`--min-deposit`](#mr-member-min-deposit) ·
[`--min-lead`](#mr-member-min-lead) ·
[`--network`](#mr-member-network) ·
[`--open-slot`](#mr-member-open-slot) ·
[`--passphrase-file`](#mr-member-passphrase-file) ·
[`--reorder-slot`](#mr-member-reorder-slot) ·
[`--seat-check`](#mr-member-seat-check) ·
[`--seed-language`](#mr-member-seed-language) ·
[`--seeds-file`](#mr-member-seeds-file) ·
[`--shape`](#mr-member-shape) ·
[`--slot`](#mr-member-slot) ·
[`--time`](#mr-member-time)

### `mr address` {#flag-index-mr-address}

[`--accept-clamped`](#mr-address-accept-clamped) ·
[`--accept-deadline`](#mr-address-accept-deadline) ·
[`--accept-seed-language`](#mr-address-accept-seed-language) ·
[`--accept-tie-mismatch`](#mr-address-accept-tie-mismatch) ·
[`--accept-tip`](#mr-address-accept-tip) ·
[`--accept-unconfirmed-seeds`](#mr-address-accept-unconfirmed-seeds) ·
[`--beyond-horizon`](#mr-address-beyond-horizon) ·
[`--card`](#mr-address-card) ·
[`--change`](#mr-address-change) ·
[`--compromised`](#mr-address-compromised) ·
[`--epoch`](#mr-address-epoch) ·
[`--height`](#mr-address-height) ·
[`--index`](#mr-address-index) ·
[`--keys`](#mr-address-keys) ·
[`--keys-file`](#mr-address-keys-file) ·
[`--kits-updated`](#mr-address-kits-updated) ·
[`--lockup-no-window`](#mr-address-lockup-no-window) ·
[`--lockup-slot`](#mr-address-lockup-slot) ·
[`--min-deposit`](#mr-address-min-deposit) ·
[`--min-lead`](#mr-address-min-lead) ·
[`--network`](#mr-address-network) ·
[`--open-slot`](#mr-address-open-slot) ·
[`--passphrase-file`](#mr-address-passphrase-file) ·
[`--reorder-slot`](#mr-address-reorder-slot) ·
[`--seat-check`](#mr-address-seat-check) ·
[`--seed-language`](#mr-address-seed-language) ·
[`--seeds-file`](#mr-address-seeds-file) ·
[`--shape`](#mr-address-shape) ·
[`--slot`](#mr-address-slot) ·
[`--time`](#mr-address-time)

### `mr export` {#flag-index-mr-export}

[`--accept-seed-language`](#mr-export-accept-seed-language) ·
[`--accept-unconfirmed-seeds`](#mr-export-accept-unconfirmed-seeds) ·
[`--card`](#mr-export-card) ·
[`--child`](#mr-export-child) ·
[`--epochs`](#mr-export-epochs) ·
[`--exhaustive`](#mr-export-exhaustive) ·
[`--height`](#mr-export-height) ·
[`--heir-file`](#mr-export-heir-file) ·
[`--history`](#mr-export-history) ·
[`--horizon`](#mr-export-horizon) ·
[`--keys`](#mr-export-keys) ·
[`--keys-file`](#mr-export-keys-file) ·
[`--network`](#mr-export-network) ·
[`--next`](#mr-export-next) ·
[`--no-child-discovery`](#mr-export-no-child-discovery) ·
[`--passphrase-file`](#mr-export-passphrase-file) ·
[`--seat-check`](#mr-export-seat-check) ·
[`--seed-language`](#mr-export-seed-language) ·
[`--seeds-file`](#mr-export-seeds-file) ·
[`--time`](#mr-export-time) ·
[`--try-seatings`](#mr-export-try-seatings)

### `mr lost-or-stolen` {#flag-index-mr-lost-or-stolen}

[`--card`](#mr-lost-or-stolen-card) ·
[`--destroyed`](#mr-lost-or-stolen-destroyed) ·
[`--grown`](#mr-lost-or-stolen-grown) ·
[`--height`](#mr-lost-or-stolen-height) ·
[`--held`](#mr-lost-or-stolen-held) ·
[`--network`](#mr-lost-or-stolen-network) ·
[`--root-letters`](#mr-lost-or-stolen-root-letters) ·
[`--sibling`](#mr-lost-or-stolen-sibling) ·
[`--time`](#mr-lost-or-stolen-time)

### `mr repair` {#flag-index-mr-repair}

[`--network`](#mr-repair-network)

## `mt` tab

4 subcommands. The per-subcommand chapters are in the `mt` chapter (the first is [`mt encode`](#mt-encode), the last [`mt inspect`](#mt-inspect)).

### `mt encode` {#flag-index-mt-encode}

[`--allow-argv-secret`](#mt-encode-allow-argv-secret) ·
[`--allow-world-readable`](#mt-encode-allow-world-readable) ·
[`--bitcoin-cli`](#mt-encode-bitcoin-cli) ·
[`--elide-prefix`](#mt-encode-elide-prefix) ·
[`--from`](#mt-encode-from) ·
[`--group-size`](#mt-encode-group-size) ·
[`--in`](#mt-encode-in) ·
[`--input-value`](#mt-encode-input-value) ·
[`--offline`](#mt-encode-offline) ·
[`--out`](#mt-encode-out) ·
[`--parent`](#mt-encode-parent) ·
[`--qr`](#mt-encode-qr) ·
[`--quiet`](#mt-encode-quiet) ·
[`--separator`](#mt-encode-separator) ·
[`--to`](#mt-encode-to) ·
[`--to-label`](#mt-encode-to-label)

### `mt decode` {#flag-index-mt-decode}

[`--allow-argv-secret`](#mt-decode-allow-argv-secret) ·
[`--bitcoin-cli`](#mt-decode-bitcoin-cli) ·
[`--in`](#mt-decode-in) ·
[`--json`](#mt-decode-json) ·
[`--offline`](#mt-decode-offline) ·
[`--quiet`](#mt-decode-quiet)

### `mt verify` {#flag-index-mt-verify}

[`--allow-argv-secret`](#mt-verify-allow-argv-secret) ·
[`--bitcoin-cli`](#mt-verify-bitcoin-cli) ·
[`--in`](#mt-verify-in) ·
[`--offline`](#mt-verify-offline) ·
[`--transaction`](#mt-verify-transaction)

### `mt inspect` {#flag-index-mt-inspect}

[`--allow-argv-secret`](#mt-inspect-allow-argv-secret) ·
[`--bitcoin-cli`](#mt-inspect-bitcoin-cli) ·
[`--in`](#mt-inspect-in) ·
[`--json`](#mt-inspect-json) ·
[`--offline`](#mt-inspect-offline)

## `me` tab

6 subcommands. The per-subcommand chapters are in the `me` chapter (the first is [`me ndef`](#me-ndef), the last [`me sysw-wipe`](#me-sysw-wipe)).

### `me ndef` {#flag-index-me-ndef}

[`--allow-world-readable`](#me-ndef-allow-world-readable) ·
[`--base64`](#me-ndef-base64) ·
[`--echo`](#me-ndef-echo) ·
[`--hex`](#me-ndef-hex) ·
[`--in`](#me-ndef-in) ·
[`--out`](#me-ndef-out) ·
[`--stdout`](#me-ndef-stdout)

### `me bundle` {#flag-index-me-bundle}

[`--in`](#me-bundle-in) ·
[`--manifest`](#me-bundle-manifest) ·
[`--png`](#me-bundle-png) ·
[`--preview`](#me-bundle-preview)

### `me seal` {#flag-index-me-seal}

[`--allow-argv-secret`](#me-seal-allow-argv-secret) ·
[`--in`](#me-seal-in) ·
[`--iterations`](#me-seal-iterations) ·
[`--out`](#me-seal-out) ·
[`--plaintext`](#me-seal-plaintext) ·
[`--seal-secret`](#me-seal-seal-secret)

### `me sysw-pack` {#flag-index-me-sysw-pack}

[`--allow-argv-secret`](#me-sysw-pack-allow-argv-secret) ·
[`--allow-weak`](#me-sysw-pack-allow-weak) ·
[`--allow-world-readable`](#me-sysw-pack-allow-world-readable) ·
[`--as`](#me-sysw-pack-as) ·
[`--expect`](#me-sysw-pack-expect) ·
[`--in`](#me-sysw-pack-in) ·
[`--iterations`](#me-sysw-pack-iterations) ·
[`--no-now`](#me-sysw-pack-no-now) ·
[`--no-passphrase`](#me-sysw-pack-no-passphrase) ·
[`--now`](#me-sysw-pack-now) ·
[`--out`](#me-sysw-pack-out) ·
[`--pack-preimage`](#me-sysw-pack-pack-preimage) ·
[`--parent`](#me-sysw-pack-parent) ·
[`--passphrase-words`](#me-sysw-pack-passphrase-words) ·
[`--passphrase-exact`](#me-sysw-pack-passphrase-exact) ·
[`--phrase-looks-like-digest-ok`](#me-sysw-pack-phrase-looks-like-digest-ok) ·
[`--region`](#me-sysw-pack-region)

### `me sysw-show` {#flag-index-me-sysw-show}

[`--path-stdin`](#me-sysw-show-path-stdin)

### `me sysw-wipe` {#flag-index-me-sysw-wipe}

[`--fill`](#me-sysw-wipe-fill) ·
[`--out`](#me-sysw-wipe-out)
