# Open questions and documentation drift

Questions still open for the constellation, each checked against the default branches
when this file was last edited. They are handoffs, not requirements. Delete an item
when it is resolved; link the change that resolved it in the commit, not here.

| Item and owner | What is unresolved | Consequence |
| --- | --- | --- |
| `mk` and `md` compatibility: `mk`, `md` | The tools resolve independent `md-codec` revisions. Check each lockfile when updating a pin. | Run the same descriptor fixtures through both tools before updating the compatibility claim. |
| `me` consumer claim: `me`, Refugium | [`me`'s manifest](https://github.com/bg002h/mnemonic-engrave/tree/master/crates/me-cli) says a Refugium app links the `me` library, but the [wallet workspace](https://github.com/bg002h/refugium-wallet/tree/main) does not depend on it | Treat the dependency as intended, not real, until a consumer exists |
| Stale status prose: toolkit, GUI | `wc-codec`'s [crate docs](../../crates/wc-codec) say RAID and the toolkit adapter are absent; the [GUI README](https://github.com/bg002h/mnemonic-gui/blob/master/README.md) says it does not interpret CLI output | Correct each when next maintaining it. The code is authoritative |
