# Files that other programs publish

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Backward compatibility and availability are not guaranteed.

Copied byte for byte from the other program's own repository, so that a row
cannot pass on a shape that only this toolkit writes. They hold public keys
only.

| folder / file | from | revision |
|---|---|---|
| `jade/multisig_file_*.dat`, `jade/multisig_bad_file_sorted.dat` | Blockstream/Jade, `test_data/` (MIT) | c8d4602f |
| `coldcard/export-*-myself.txt`, `coldcard/desc-p2wsh-myself.txt` | Coldcard/firmware, `testing/data/multisig/` | 8ba875bd |
| `coldcard/el-*-myself.json` | Coldcard/firmware, `testing/data/multisig/` | 8ba875bd |
| `coldcard/coldcard-export.json` | Coldcard/firmware, `testing/data/` | 8ba875bd |
| `coldcard/electrum-single.json` | Coldcard/firmware, `docs/sample-electrum-wallets/` | 8ba875bd |
| `electrum/client_*` | spesmilo/electrum, `tests/test_storage_upgrade/` (MIT) | 397b390d |
| `sparrow/bsms-multisig-1.bsms`, `sparrow/bsms-multisig-5.bsms` | sparrowwallet/sparrow, `src/test/resources/com/sparrowwallet/sparrow/io/bsms/` (Apache-2.0) | 26c6e192 |
| `sparrow/sparrow-single-wallet.json` | sparrowwallet/sparrow, the encrypted test file `sparrow-single-wallet` of the same folder, opened by Sparrow 2.5.7's own classes and written out as JSON | 26c6e192 |

Three files are not published but were written by the other program itself:
`sparrow/multi-wallet.json` by the released Sparrow 2.5.7, from public keys,
`sparrow/multi-wallet-output-descriptor.txt` by its Output Descriptor export of
that wallet, and
`bitcoin-core/encrypted-after-creation.json` by Bitcoin Core 31.1 on regtest
(`createwallet`, `encryptwallet`, `listdescriptors`).
