# `mr-sitting` (mr-sitting) reference

<!-- cspell:ignore handback BOOTSEL picotool qpzry tvdw khce tmpfs ramfs -->

The offline program of a Refugium sitting: `sit` makes or reads an approval's seeds and makes and checks their backups, `verify` checks one plate against the hand-back, and `root` and `child` do the jobs of `mr root` and `mr child`, `practice` runs a practice sitting on signet from a built-in case, and `glossary` says what each term the sitting uses means. `kit-seed` makes a second seed plate of one person's seed for a kit, checks it, and writes a public check file. `kit-view` shows the paper backup of a saved public kit or kit payload plan on screen. Three more commands write the SeedHammer from a computer in BOOTSEL: `kit-write` and `kit-wipe` for a saved kit payload plan, and `erase-sealed` for the sealed payload of a sitting. `sit` runs only an approval that Refugium Wallet wrote: it makes or reads the seeds, finalizes the wallet, makes every backup on paper or on steel and reads each one back, and delivers its result only when every backup is checked. Steel copies are made in a `Steel plates` step that writes a sealed payload of the sitting's seeds to the SeedHammer with `picotool`, reads each steel plate back, and erases the payload. Linux only.

---

## `mr-sitting sit`

### Synopsis

```sh
mr-sitting sit --plan <I1> --hand-back <I2> [--closing-in <I8>] [--closing-out <I9>]
```

### Flags

| Flag | Purpose |
|---|---|
| `--plan <PLAN>` | The approval file Refugium Wallet (mr-gui) wrote |
| `--hand-back <HAND_BACK>` | The hand-back to write, at delivery; it must not exist (RF-M12) |
| `--closing-in <CLOSING_IN>` | The transfer destination of the closing check input; needs `--closing-out`. Optional for every plan: without it, `refugium-closing-in-<plan-id>.txt` in the hand-back's folder |
| `--passphrase-exact` | Take every passphrase of this sitting exactly as typed, a space or tab at its start or end included (without this, such a passphrase is asked for again) |
| `--closing-out <CLOSING_OUT>` | The transfer destination of the closing check result; needs `--closing-in`. Optional for every plan: without it, `refugium-closing-out-<plan-id>.txt` in the hand-back's folder |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12), or stops with ST-HARD-09 when the input is not a terminal |
| `-h, --help` | Print help |

### What it asks

`sit` takes an approval written by Refugium Wallet (`refugium-approval-<id>.json`) and nothing else. Before anything (before the full-screen view, any network question or any secret) it refuses a plan file that is not an approval (RF-M1), an approval of another format (RF-M2) and an approval whose plan has a `record-seed` block (RF-M3), all exit 8. It also keeps the refusals "The authorization does not match its approved filename. Copy the original file with its complete name.", "Incompatible offline finalizer.", the terminal refusal and the lock refusal. When the `--hand-back` path already exists it refuses with RF-M12, before the power-loss marker and before any prompt.

`--plan -` or `--closing-in -` is refused before the plan is read, exit 64, because the questions read stdin too: "mr-sitting: `--plan` and `sit`'s questions both read stdin, and stdin can be read once. Give `--plan` a file in place of `-`." (with `--closing-in` in both places for that flag).

At every prompt of this section that lists typed answers or Enter, the input is trimmed and read in any case; input that is none of the listed answers repeats the same prompt, with no other effect, unless the entry says otherwise. An option an entry says is not offered counts as not listed. The end of input at a prompt ends the sitting as in the stop texts (SI-STOP-A, SI-STOP-B, SI-STOP-C; exit 2).

After the lock is taken, `sit` reads the power-loss marker of this approval. Each run appends its own `started` line to the marker; lines are never removed. The screen is chosen from the lines after the marker's last `started` line: neither `delivering` nor `delivered`: SI-0a; `delivering` and no `delivered`: SI-0b; `delivered`: SI-0c. `<n>` counts the runs in the marker, the last one's number. When an earlier run in the marker has `delivered` and the last run has not, SI-0a and SI-0b end with the line below (the keep line). When an earlier run has `delivering` without `delivered`, they add "Sitting \<k\> of this approval may have finished: look for its result first, and destroy nothing of it until you know.", one sentence for each such run. The keep line:

> Sitting \<k\> of this approval on this computer delivered: keep its plates and paper. This notice is only about the later sitting \<n\>.

On the approval route `sit` first tries the approval, before the marker gets its line and before the first question: it makes the wallet with seeds made up for the test, by the same finalizer, and checks the answer. Nothing of it is written or kept. When that fails, no seed has been made; `sit` prints one of these three texts and exits 8:

> mr-sitting: this approval cannot be made into a wallet, so the sitting does not start. No seed was made and nothing was written. mr-sitting first tries the approval with seeds made up for the test, and mr-finalize-sitting refused:
>
> \<its reason\>
>
> Change the wallet in Refugium Wallet, approve it again, and run mr-sitting sit with the new approval.

(the last line begins "An option with -- that this text names cannot be given here." when the reason names one)

> mr-sitting: this mr-sitting and the mr-finalize-sitting beside it do not fit together, so the sitting does not start. No seed was made and nothing was written. \<why\> mr-finalize-sitting comes with Refugium Wallet: install the releases of the two that are made for each other, then run this command again. If they are already, report this.
>
> mr-sitting: the approval could not be tried, so the sitting does not start. No seed was made and nothing was written. \<why\> Close other programs, check that mr-finalize-sitting stands beside mr-sitting, and run this command again.

The last one is for a finalizer that gave no answer, and says nothing of the wallet. Ctrl-C while the approval is tried stops the sitting (SI-STOP-A).

**SI-0a:** (title "Earlier sitting not finished")

> An earlier sitting of this approval did not finish (sitting \<n\> of this approval on this computer). Its wallet is never used. Destroy every plate and paper of the seeds made in it, if any were made. A plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. If a SeedHammer was connected, run mr-sitting erase-sealed before it leaves your custody. This sitting makes new seeds. Press Enter to go on.

**SI-0b:** (title "Earlier sitting may have delivered"; `stop` exits 130)

> An earlier sitting of this approval reached delivery (sitting \<n\> of this approval on this computer). Keep every plate and paper made in it. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file, do not run this sitting again; take that result to Refugium Wallet. Only if neither exists, destroy that sitting's plates and paper of the seeds made in it, destroy that sitting's recovery sheet if one was made and delete every photo of it, and press Enter to make new seeds; otherwise type stop:

**SI-0c:** (title "Already delivered"; `again` (any case, trimmed) goes on, Enter exits 130, anything else repeats the question)

> This approval was already delivered (sitting \<n\> of this approval on this computer). Running it again makes a new wallet with new seeds; Refugium Wallet keeps the first one it took. Type again to go on, or press Enter to stop:

The Start screen keeps its banner and its list "plan \<id\> on \<network\>: this sitting makes or reads, in this order:". On signet, testnet or regtest only, the line SI-SKIP follows it: `skip` sets the skip, Enter does not, anything else repeats the line. On `main` there is no such line and no skip.

**SI-SKIP:** (test networks only)

> This is a \<network\> test sitting. You may skip making and checking backups: this wallet then has no checked backup, and Refugium Wallet marks every seat "skipped (test network)". Type skip to skip them, or press Enter to make and check every backup.

The review of the approved wallet opens with "Who can spend this wallet, and when:" and one line for each way to spend, in SI-8's words, then: "If that is not what you want, type stop at the end of this review: no seed has been made yet. Then change the wallet in Refugium Wallet and approve it again." (not in a practice; the owner-and-heir route shows the ways on its own review screen). The policy's text and the public kit assignments follow. A character in them that cannot be seen is written as its number, `\u{202e}`. Then one more line is shown, unless the skip was taken:

**SI-2:** (`stop` exits 130 with RF-M9, before any seed has been made)

> Each kit above gets its seed backups, its Refugium card and its key plates (mk1), made and checked in this sitting, on paper or steel. Have enough blank paper or steel plates for all of them before you go on. If you do not, type stop now: no seed has been made yet.

After the approval's hash:

> Do not let this computer sleep or hibernate until the sitting has ended: hibernation writes its memory, with the seeds in it, to the disk.

The review ends with this question, after the one about the block height and date where the wallet has an absolute lock (the owner-and-heir route has its own review screen):

> Read above who can spend this wallet (PgUp if it is not on this screen). Type stop to end the sitting here, or press Enter to go on.

**ST-UI-01:**

> press Enter to go on

**ST-NET-02 and ST-NET-03:**

> this computer has a network (\<names\>): making mainnet keys here is refused. To go on anyway, type this sentence:
>
> I understand creating private key material on a networked computer is unwise and has an unnecessarily high probability of causing loss of funds

**ST-NET-04:**

> type the sentence above exactly to go on, or anything else to stop:

**ST-NET-05:**

> are you sure? The better way: run mr-sitting on the mr-sitting-stick, or on an offline computer with its network hardware removed. Type yes to go on here anyway, or anything else to stop:

**ST-HARD-05:** (test networks only; when mr-sitting's memory, or its 1 MiB reserve, could not be locked in RAM, `--best-effort-memory` is absent and the input is a terminal; before any secret is read and before the full-screen view opens. `continue` goes on best-effort; `quit` prints ST-HARD-09 and exits 130; the end of input prints ST-HARD-09 and exits 2. On `main`, ST-HARD-12 asks in its place)

> mr-sitting could not lock its memory in RAM (\<os error\>): this computer can write the seeds in mr-sitting's memory to its disk (swap). Type continue to go on best-effort anyway, or quit to stop (for real funds, stop and run mr-sitting from the mr-sitting-stick on an offline computer):

**ST-HARD-12:** (mainnet only, and only when a memory protection could not be applied; after ST-HARD-01, before any secret is read and before the network test; when the memory lock failed, its phrase also lets mr-sitting go on best-effort, and input that is not a terminal stops at ST-HARD-09 first unless --best-effort-memory is given)

> this is a mainnet sitting and this computer could not apply all the memory protections warned of above, so a seed typed here may reach its disk or another program. For real funds, use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: "ACCEPT MEMORY RISK". Anything else stops before any secret is read:

**ST-HARD-13:** (mainnet only, once, before the first secret read after the memory valve has unlocked mr-sitting's memory; the valve unlocks only in best-effort mode)

> this is a mainnet sitting and this computer can no longer keep mr-sitting's memory locked in RAM (warned of above), so the seeds in it may now reach its disk (swap). For real funds, stop and use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: "ACCEPT MEMORY RISK". Anything else stops the sitting here:

For both, the phrase `ACCEPT MEMORY RISK` is matched as ST-NET-03's sentence is: case and runs of spaces are ignored. Any other answer is a refusal. A test network is never asked. After a refusal of ST-HARD-12, `sit` prints ST-HARD-14 (see the end of this page) and exits 130; the end of input there ends it as at any prompt (exit 2, or 128+N after a signal). After a refusal of ST-HARD-13 `sit` stops as it does at `quit` (ST-END-03, or ST-END-04 once the hand-back is written) and exits 130. `verify`, `root` and `child` ask both too (below); after a refusal of ST-HARD-13, `root` and `child` print ST-HARD-15 (see the end of this page) and exit 130, or 2 at the end of input.

**ST-BR-01:**

> type this seed's 12 or 24 words, or its ms1 string, on one line or several, then an empty line:

A brought seed may also be given as its CompactSeedQR: a scanner in hex mode sends its 32 or 64 hex digits; in the full-screen view, type `raw12` or `raw24`, then scan in binary mode.

Set the scanner to append CR LF after the data. That ending is needed to
distinguish a seed whose last byte is itself a line ending from a scan
that lost a byte. If asked, scan again. Compare the resulting words with
the original backup before using a brought seed.

**ST-BR-08:**

> this seed has 12 words. only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead Was word 1 of this seed random? (y/n)

**ST-M-01:**

> how are this seed's random bits drawn? 1 dice, hand-checkable (selected): more rolls, and each word can be checked by hand from its rolls; 2 dice, hashed: fewer rolls, mixed by SHA-256, so no word can be checked by hand; 3 coin flips; 4 Entropia pills. Press Enter for 1, or type 2, 3 or 4:

**ST-D-18:** (before each prompt for a root's, a seed's or the plates password's draws, and in `mr-sitting root`; the
full-screen dice screen shows "Make new rolls: never use rolls you used before, for any seed." in its place)

> use new rolls, flips or pills for every root, seed and password: never any that you used before

**ST-D-19:** (the draws typed repeat 30 rolls, 64 flips or 8 pills in a row, or all of a shorter draw, that this sitting
already used for another root, another seed or the plates password; the prompt comes again)

> \<n\> of these \<flips, rolls or pills\> in a row were already used for \<root n, seed L or the plates password\>: whoever finds one of the two could work out the other. Make new \<flips, rolls or pills\>

**ST-D-20:** (not in a practice: the draws typed are ones that a practice fills in; the prompt comes again)

> these are draws that a practice fills in: they are published, so anyone can make what is made from them. Make new draws, for this sitting only

**ST-D-01:** (line mode adds " Then an empty line:")

> dice, hand-checkable: roll one die at a time and type each roll (1 to 6) as it lands, until it says stop. 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; \<N\> bits are needed, about \<142 or 151\> rolls. A die that favours a number passes that bias straight into the bits.

**ST-D-09:**

> dice, hashed: type your dice rolls (1 to 6; at least 98, 99 recommended), on as many lines as you like, then an empty line to end:

**ST-D-11:**

> coin flips: type your 252 coin flips (H or T), on as many lines as you like, then an empty line to end:

**ST-D-13a:**

> Entropia pills: first, 7 coin flips (H or T), then an empty line:

**ST-D-13b:**

> then the 22 words that landed face up, one draw at a time, on as many lines as you like, then an empty line:

**ST-D-13c:**

> last, 3 coin flips (H or T), then an empty line:

A passphrase of a seed, wherever this section asks for one, has 1 to 100 printable ASCII characters (letters, digits, punctuation and spaces), or is empty where the question allows none. No flag lifts this limit. A seed that already has a passphrase outside it cannot be used in a sitting.

**ST-PP-01:**

> passphrase. Only \<person\> types it; \<person\> will need it to sign and to check this seed's plate. Empty means none. It is not shown:

**ST-PP-02:**

> passphrase. Only \<person\> types it: exactly the passphrase this seed already uses, or nothing if it has none. A new passphrase here makes another wallet, not this seed's. It is not shown:

**ST-PP-03:**

> the same passphrase again:

**ST-PP-10:** (without `--passphrase-exact`: an answer to a seed's
passphrase question that begins or ends with a space, a tab or a
byte-order mark is not used; the line is shown and the question is asked
again)

> the passphrase begins or ends with spaces, tabs or a byte-order mark, so it was not used. If they are only a slip, type it again without them. If they are part of the passphrase, this sitting cannot take it: stop the sitting (Ctrl-C) and run the same command again with --passphrase-exact added after `mr-sitting sit`. Stopping loses the rolls and wipes the seeds made so far. The flag takes every passphrase in the new sitting exactly as typed.

In practice the line ends after "was not used." with "For practice, choose a
passphrase without them."

**ST-PP-11:** (a passphrase outside the limit; the question is asked again)

> the passphrase \<is longer than 100 characters, or holds a character at place n that is not printable ASCII\>, so it was not used. Type a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. A seed that already has another passphrase cannot be used in this sitting.

An answer made of nothing else reads "the passphrase held only spaces,
tabs or a byte-order mark, so it was not used.", and in place of "If they
are only a slip, type it again without them." it reads "Type your
passphrase here, or press Enter alone for none." (where none is allowed)
or "Type your passphrase here." (where it is not). `mr-sitting root`, and
`child` without `--check`, refuse such a passphrase instead; `child --check`,
`verify`, `kit-seed` and `restore-sheet` remove those characters, with a
note.

#### Full-screen input at every prompt

In the full-screen terminal, an answer whose bytes are not UTF-8 text is never turned into a replacement character (a passphrase would derive another wallet): the answer is refused, the line is cleared and the question is asked again, with this line shown (secmn pp-s1-1):

> this answer holds a character that is not UTF-8 text (set the terminal to UTF-8): type it again

**ST-HOT-09:**

> has seed \<L\> made a phone wallet for another card before? (y/n) n: this card records, as \<person\>'s word, that it never has; y: no phone wallet in this sitting

**ST-HOT-06:**

> type \<person\>'s phone wallet seed: the 12 or 24 words of a BIP-85 child of seed \<L\> (index 0 to 15), on one line or several, then an empty line; an empty line alone makes no phone wallet. The card records it with no passphrase of its own:

**ST-HOT-02:**

> \<the error's text\> Try \<12 or 24\> words? (y/n)

**SI-FP:** (a brought seed, after its passphrase is confirmed and before its keys are made; `<fp>` is the 8 lowercase hex digits of the master fingerprint; `y` goes on, and `n` asks the seed's words again, then its passphrase)

> Seed \<L\> with the passphrase just typed has fingerprint \<fp\>. If \<person\>'s existing wallet or signer shows a fingerprint for this seed and passphrase, it must be this one. Is this the right seed? (y = yes, n = type the seed and its passphrase again)

**SI-5:** (heading "Finalize the approved wallet"; the finalizer runs first, on the hand-back bytes in memory, then the hand-back is written once to the local workspace (`handback.txt`); nothing is written at the `--hand-back` path until SI-9; the screen shows the heading, one of the two texts, then "Press Enter to check the wallet."; a failure prints "Wallet finalization stopped. \<e\>", the text below on what to do next (not in a practice) and SI-STOP-A, or SI-STOP-B when a wallet had been finalized before (exit 2))

> Wallet \<digest\> is finalized. It is delivered only after every backup is checked.
>
> Wallet \<digest\> is finalized. It is delivered after the wallet check (backups skipped: test network).

The second text is the one shown with the skip.

After "Wallet finalization stopped. \<e\>":

> If the reason above names a file or a disk, mend that and run a new sitting of this approval. If a new sitting stops here again for another reason, the approval cannot be made into a wallet: change the wallet in Refugium Wallet, approve it again, and use the new approval.

**ST-BK-08:** (from here on, when you go back in the full-screen view and give another answer; the only cost under "take the new answer for \<row\>, in place of the one kept from before? That costs:")

> - the wallet of this sitting is already made from the answer kept, and it cannot be changed. y ends this sitting: its wallet is not delivered, and every plate and paper of the seeds made in it must be destroyed. n keeps the answer and the wallet

`y` ends the sitting with SI-STOP-B, exit 130. Going back only to look costs nothing.

**SI-6:** (heading "Check the finalized wallet"; no input)

> Wallet check passed: the seeds made and typed in tonight rebuild this wallet. Next, every backup is made and read back against them.
>
> Wallet check passed on tonight's seeds. No backup is made: this test wallet cannot be recovered.

The second text is the one shown with the skip. If the check fails, the screen shows "Offline wallet verification failed. No verified kits are available." and then:

> Nothing is delivered from this sitting. Stop it, and run the sitting again from the same approval.

The sitting then ends with SI-STOP-B after Enter, exit 2.

With the skip taken, no backup is made: SI-WORDS runs instead of SI-7. Otherwise SI-7 makes and checks every backup of the finalized inventory, in this order.

**SI-7a:** (heading "Make and check every backup"; `<n>` is the number of items of the finalized inventory)

> This wallet needs \<n\> backups, listed by kit. Make each one now, on paper or steel, and read it back here. Refugium Wallet receives the wallet only when every backup has been read back; only a printed public item's read-back can be skipped. A photo can be an extra copy, never the only one.

The clause "; only a printed public item's read-back can be skipped" is said only when the approval's `receipt_states` names "printed-not-read-back"; with an approval that does not, the sentence ends "read back." and no read-back can be skipped.

Then one line per item, in inventory order:

> \<kit title\> · \<item label\>

SI-7b asks two optional questions once, before the forms; both end "(y/n, Enter = n)", and anything else repeats the question.

**SI-7b, per root:** (only when the wallet has a root; `y` adds the item "Root \<n\> label plate" to the creator's kit)

> Make root \<n\>'s label plate? It is public, but it tells a finder that root \<n\>'s plate is a seed-set root, and anyone holding both that plate and the label can test a guessed passphrase offline and learn whether the root has one. Without it, the root plate does not say what it is. (y/n, Enter = n)

**SI-7b, md1:** (`y` adds the item to the creator's kit)

> Also make the (0, 0) md1 card? It is public and optional, and describes only part of the first refuge; every kit's Refugium card (mr1) already restores the whole wallet. (y/n, Enter = n)

**SI-7c, secret item:** (one question for each seed, root and phone wallet item, in list order; `<i>` counts the secret items and `<n>` is their number)

> Backup \<i\> of \<n\>: \<item label\>, for \<kit title\>. Paper or steel? Press Enter for paper, or type steel or both:

**SI-7c, public items:** (one question for every public item (Refugium cards, key plates and the SI-7b items); `<m>` is the number of public items)

> The public cards and key plates (\<m\> items, every kit): Paper or steel? Press Enter for paper, or type steel or both:

Anything else repeats the question as "Press Enter for paper, or type steel or both." Before the batch question, one line is shown for each extra mk1 plate (kit "Extra plates"), where `<L>` is the seed the kit rule names; SI-7d's show of that item and SI-7e's repeat the line:

> Extra key plate \<item label\>: store it with seed \<L\>'s plate, never with its own seed's.

In the full-screen view, with the RAM-only folder, paper (or both) is followed by:

> Print the public cards and key plates now, each kit on its own page(s) with each item's QR code? Type print to print them, or press Enter to write them by hand:

Enter writes them by hand; anything else repeats the question. After print, the screen "Print the public backups" reads:

> Open \<path\> in a local offline viewer and print every page: each kit starts on a new page. Close the viewer and press Enter to remove the RAM copy.

and after Enter removes the RAM copy:

> The printed pages are the paper copies of the public items. Each item is read back from its page in list order: scan its QR code or type its string.

SI-7d makes the paper copies one at a time, in list order. A secret item shows its words and ms1 string (ST-PL-01, below) and, after Enter, reads the backup back at once: the read-back question, the scan-or-type prompt (ST-PL-03; in the full-screen view the seed form, "Use \<title\>. Scan its ms1 or CompactSeedQR if present (hex scanner, or type raw12/raw24 for binary). Or type its <12 or 24> words from the paper or steel, not from memory.") and the passphrase typed again (ST-PL-15, ST-PL-16). A public item is shown and then read back by scan or by typing its strings; a label plate is read back the same way, its strings compared exactly. When a secret item matches, one line says which of its forms was read: "This read its \<n\> words. Its ms1 string on the same paper, if you wrote it too, was not read: if it ever fails, use the words.", "This read its ms1 string. Its \<n\> words on the same paper, if you wrote them too, were not read: if they ever fail, use the ms1 string." or "This read a CompactSeedQR. The \<n\> words and the ms1 string on the same paper were not read: if they ever fail, use the code."

A printed item reads:

> backup "\<label\>" for \<kit\> is on the printed page for \<kit\>: \<value\>. Press Enter if it is on that page, or type hand to write it by hand instead:

An item of the kit "Extra plates" reads instead:

> backup "\<label\>" is on its own printed page (Extra key plate): \<value\>. Store that page with seed \<L\>'s plate, never with its own seed's. Press Enter if it is on that page, or type hand to write it by hand instead:

then the first-try read-back prompt:

> scan the QR code of "\<label\>" on its printed page, or type its strings, then press Enter; or type skip to leave it unchecked:

Type skip at that prompt to leave the item unchecked; the end screen names it. The skip is offered only when the approval was made by a Refugium Wallet that takes a skipped item; with an older one every printed prompt is the one without skip. Import such a result in that Refugium Wallet or a newer one: an older one refuses it. A mismatch offers a, e or q as for any public item on paper, and skip is then no longer offered; hand or e shows the hand texts.

After skip: "\<label\> is not checked: its printed page was not read back".

After a mismatch the prompt ends "then press Enter:" (no skip).

If the page cannot be written, "Printing unavailable" names why; after Enter every public item is written by hand.

The results are "SEED MATCHED", "SEED DID NOT MATCH", "KEY DID NOT MATCH" and "COULD NOT READ SEED". The verb in the read-back question and in the Differs texts follows the medium: "written" and "write it again" for paper, "engraved" and "engrave it again" for steel.

**SI-7d, read-back question:** (\<label\> is the item's label)

> is \<label\> written correctly? y = yes, check it now; n = no, show it again

SI-7e makes the steel copies after all paper copies: the `Plates password` and `Steel plates` screens (see The steel plates step below), the plates of each payload read back in list order once they are cut. In the full-screen view the cutting instructions stay on the screen until you press Enter ("Wait here until every plate listed above is cut; mr-sitting then asks for each one.").

A seed's steel plate holds its ms1 string and no words, so the read-back of steel takes the ms1 string alone, typed or scanned. Words are refused ("those are words: the steel plate holds the ms1 string, not the words; type the ms1 string"), and so is anything else that does not begin with ms1 ("the steel plate's string begins with ms1, and this does not"). A string that begins with ms1 and does not read gets "the ms1 string does not read as a 12- or 24-word seed: a character is mistyped or mis-cut, or this is no plate of this sitting" (a string of an ms1 version this release does not read keeps its own text). mr-sitting cannot tell a string typed from the steel from one typed or scanned from paper: read the plate itself.

**SI-7e, read-back of a seed's steel plate:**

> check \<label\>: type it from the steel itself, not from your paper copy or from memory: its ms1 string (spaces and capitals do not matter), then an empty line. The steel holds no words. \<next\>

In the full-screen view the seed form is titled "Check seed \<L\> from its steel plate" (a root: "Check root \<n\> from its steel plate"; the phone wallet: "Check the phone wallet seed"), its field is "The steel plate's ms1 string", and it says:

> Use \<title\>. Type its ms1 string from the steel itself, not from your paper copy or memory, or scan its QR code if it has one. Spaces and capitals do not matter. The steel holds no words: type none here.

A valid ms1 string of another seed:

> this is not the seed of \<label\>: the ms1 string read is a whole, valid seed, but another one. So the plate you typed is a good backup of another seed, not a mis-cut plate: keep it. Find \<label\>, the plate cut in this sitting, and type that one

Public cards on steel go payload by payload: each payload is written without a "Write this payload now? (y/n)" question and cut, and its items are read back like a public paper item before the next payload is written. An item in no payload is then made on paper. The read-back prompt of a public item on steel names its kit, because kits hold the same Refugium card: "type or scan the strings of "\<label\>" from this copy (engraved, for \<kit\>), then press Enter:". The question that clears the SeedHammer comes last, when every public plate is checked:

> Overwrite the kit region and check its readback now? (y/n)

**SI-7f:** (a seed grown from a root the creator holds, with its own passphrase; it has no item of its own, and the question comes right after its root plate's read-back; the answer is hidden and compared, and a mismatch says "the passphrase differs: type it again")

> Seed \<L\> grows from root \<n\> and has its own passphrase. Type seed \<L\>'s passphrase again:

**SI-MM:** (a read-back mismatch, on every network; the answers are `a`, `e`, `f` and `q`; `e` shows the item again (on a seed's steel plate it has the plate cut again, below); `<other form>` is "steel" for a paper copy and "paper" for a steel copy)

> type it again (a), make it again (e), make it on \<other form\> instead (f), or stop the sitting (q)?

`f` on a paper copy of a secret item moves that copy to the steel batch, made and read back in SI-7e with the other steel copies, and the paper list goes on with the next item; with form both, `f` is not offered on the paper copy. `f` on a steel copy makes it on paper at once, with SI-7d's read-back. For the paper copy of a public item (its form is the batch's) and for the paper copy of a secret item whose form is both, `f` is not offered and the menu is:

> type it again (a), make it again (e), or stop the sitting (q)?

**SI-MM, e on a seed's steel plate:** (no words are shown)

> cut \<label\> again: on the SeedHammer open Sealed Payload again, type the plates password, skip to this plate and cut it on a new plate. The plate cut for it before in this sitting still holds the seed: once the new plate is checked, destroy that one (grind or cut through every character), and no plate of another seed or another sitting. Press Enter here once the new plate is cut.

After Enter the plate is read back again. When it matches:

> Keep the plate you just typed: \<label\> is checked. Now destroy every other steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting.

When a seed's steel plate matches and `e` was not used, the line is:

> If more than one steel plate was cut for \<label\> in this sitting, keep the one you just typed and destroy the others (grind or cut through every character). Destroy no plate of another seed or another sitting.

**SI-MM, f on a seed's steel plate:** (after its paper copy is checked)

> \<label\> has no steel copy. Now destroy every steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting.

**SI-MM, e on a public steel copy:** (Enter reads the plate back again; `write` writes the payload to the SeedHammer again)

> engrave backup "\<label\>" for \<kit\> again: \<value\>. Payload \<x\> of \<y\> should still be on the SeedHammer: compare digest \<digest\>, choose this card, cut it again, press Back on the SeedHammer, then press Enter here. If the payload is not there, connect the SeedHammer in BOOTSEL, then type write to write it again:

After `write`:

> Payload \<x\> of \<y\> is on the SeedHammer again. Compare this digest on the engraver before cutting: \<digest\>. Cut this card again, press Back on the SeedHammer, then press Enter here.

If that write fails, the menu comes back after:

> The SeedHammer write or its readback failed. Check the connection and BOOTSEL mode.

The SeedHammer cuts all the parts of a card again. If the card has other parts on steel, the item's read-back is followed by this line, and those parts are read back again:

> This card was cut again: read back its other parts from the new plate too. Do not keep the plate it replaces.

`f` on a public steel copy makes the item on paper. With form both, its checked paper copy is enough:

> "\<label\>" already has its checked paper copy: it gets no steel copy

**SI-MM, q:** (`stop` ends the sitting with SI-STOP-B, exit 130; Enter goes back)

> Stop the sitting? Nothing from it is delivered, and no seed made here is ever used. Type stop to stop, or press Enter to go back:

**SI-SF:** (a failed SeedHammer write or readback of a seed plate or of a public payload; `a` tries again, and `f` makes the items of that payload on paper)

> The SeedHammer write or its readback failed: \<items\> are not made. Type a to try again, or f to make them on paper instead:

**SI-BAG:** (a sealed heir kit, after its last item is read back; only `sealed` goes on, and the receipt records it as the holder's word)

> Put \<kit title\>'s Refugium card and key plates (mk1) in the tamper-evident bag and seal it. Keep \<heir\>'s seed backups outside the bag, each in its own sealed envelope. Type sealed when the bag is sealed:

**SI-PHOTO:** (the creator's sheet, after every item is read back; `sheet` makes it, Enter does not)

> Every backup has been read back. Also make the recovery sheet, one printed page with every seed of this sitting? It is an extra copy only, never a backup by itself: anyone who has it can spend from every refuge, whatever the number of keys a path needs, and can spend as the heirs too. The photo taken to check it is a copy of every seed on it: delete that photo after the check from the phone or camera that took it, from that phone's recently deleted album and cloud photo backup, from the drive and from any computer that copied it. Type sheet to make it, or press Enter for no:

If the holder skipped the read-back of a printed public item (D28), the first sentence reads "Every backup has been read back, except the printed public items whose read-back you skipped." and the withheld-sheet text of ST-HARD-18 ends "Every backup is already read back, except the printed public items whose read-back you skipped."

`sheet` runs the screens "Private recovery sheet" and the creator read-back. The viewer line reads:

> Open \<path\> in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file. After printing, run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists.

The read-back reads a photo of the printed page. The kept sheet is a printed page only; the photo is only the read-back's input and is deleted after. "Printing unavailable" ends the sheet with no sheet made. If its read-back fails:

> The sheet did not read back. Type a to try again, or drop to keep no sheet (delete it as above):

Without --best-effort-memory, if the photo check would need more memory than mr-sitting can keep locked (a default memory lock limit of 8 MiB), the sheet is not offered; the screen reads:

> The recovery sheet is not offered on this computer: checking it needs more memory than mr-sitting can keep locked in RAM (\<os error\>). Every backup is already read back.

After a D28 skip that sentence is "Every backup is already read back, except the printed public items whose read-back you skipped."

**SI-WORDS:** (the skip taken only; one screen for each seed letter (a seed grown from a root shows its own words, never the root's; roots get no screen), titled "Seed \<L\> (\<person\>), not backed up", and one for the phone wallet, titled "Phone wallet (\<person\>), not backed up"; the words follow)

> These are seed \<L\>'s words, shown once. To load a test signer later, write them down now; nothing checks them. Press Enter to go on.

**ST-PL-03:** (the scan-or-type prompt of the read-back; a steel plate of the `Steel plates` step has SI-7e's prompt above instead)

> check \<PLATE\>: type it from the steel or the paper, not from memory: either its \<24 or 12\> words or its ms1 string (one of the two, not both), then an empty line. \<next\>

**ST-PL-15:**

> \<ST-NAME\>: its passphrase, as \<person\> types it to sign (empty for none; not shown):

**ST-PL-16:**

> \<ST-NAME-04\>: its own passphrase, if it was given one (empty for none; not shown):

On the owner-and-heir route a check asks a passphrase only for a seed whose passphrase switch is on; root 1 has none.

**ST-HB-W2:**

> the hand-back could not be written to \<path\> (\<os error\>): fix the drive and press Enter to try again

**SI-8:** (heading "Who can recover what")

> Each line is one way to spend, and the kits that restore it if this computer is gone.

Then one line per spending path, refuge by refuge in shape order and each refuge's paths in mr-codec order:

> \<refuge\>: \<who can spend, when\>. Restored from: \<kit\>\[ and \<kit\> together\]\[, or \<kit\> and \<kit\> together\].\[ This is one choice of several: other keys of this path open it too.\]

`<refuge>` is the refuge's name, or "Refuge \<k\>" (its shape number) when it has no name or its name holds a control character or a character that cannot be seen. `<who can spend, when>` is "\<who\>, \<when\>": `<who>` names each seat as "seed \<L\> (\<person\>)", the phone wallet's seat as "the phone wallet (\<person\>)" and a seat the plan does not name as "@\<i\>", in mr-codec's quorum text (for example "2 of seed A (Ann), seed B (Ben), seed C (Cy)"); when every key of the path signs it is "\<seat\> alone" for one seat, "\<seat\>, \<seat\> and \<seat\> together" for more, or "no key needed" for a path with no key. `<when>` is "any time" with no part, else each part joined by ", and ". Each `<kit>` is "\<kit title\>'s kit", in inventory kit order. Kits needed at once are joined by "and" with "together"; sets that stand in for one another are joined by ", or", three at most, then "or others of these kits". The last sentence stands on a path that more keys open than the line names; where the keys are too many to list it reads "Fewer of them may be enough." For an Executor-mode heir the entry is:

> Restored from: \<heir\>'s kit and \<executor\>'s kit together.

With the skip, every line ends:

> Restored from: not checked (backups skipped on a test network).

**SI-PASS, seed:** (for each seed with a passphrase)

> Seed \<L\> has a passphrase. No backup holds it: \<person\> keeps it apart from the kit. Without it, seed \<L\>'s backups restore nothing.

**SI-PASS, root:** (for each root with a passphrase)

> Root \<n\> has a passphrase. No backup holds it: \<person\> keeps it apart from the kit. Without it, root \<n\>'s plate regrows no seed.

**SI-8, end:**

> Press Enter to deliver the wallet.

**SI-8, restorable false:** (a path that is not restorable when the skip was not taken, a kit-builder fault; the sitting ends with SI-STOP-B, exit 2)

> This sitting cannot show a full backup for \<refuge\>: \<path\>. Nothing is delivered.

**SI-9:** Deliver. The marker gets `delivering` before the first byte of delivery; then the result file and the side files are written to the workspace and copied beside the `--hand-back` path (the closing pair is their transfer destination). "Public transfer pending" is kept; `later` also writes `delivering`. On success the marker gets `delivered`:

> Public wallet result and verification receipts delivered.

followed by one pause:

> Press Enter to continue.

From the save of the result file on, a stop shows SI-STOP-C; a stop while that save has failed (no result file is kept) shows SI-STOP-B.

**SI-10:** (the end; its first line is kept, and exit is 0)

> Result check for the desktop: \<xxxx xxxx xxxx xxxx\>. Keep this screen open until the desktop shows the wallet.
>
> Write the result check down too, if this screen may close before the desktop shows the wallet.

If a seed backup page was printed (P on a paper copy's record screen), or the recovery sheet (sheet at SI-PHOTO), the screen also reads, before the next line:

> Each seed backup page you printed was removed from this program's memory, but the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists before you leave this computer.

With swap active it reads "... this computer's disk (swap) can still hold those seeds, and the print system (CUPS) keeps each printed page as a file on this disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists before you leave this computer." If the page could not be removed from the RAM-only folder it reads:

> The seed backup page you printed is still a file in this program's memory, \<path\>, which this program could not remove: delete it now; the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists before you leave this computer.

When `lp` takes a seed backup page or the recovery sheet and reports no
job number, a screen titled `Print queue`, left with Enter, says:

> A page with a seed was printed and its print job's number was not reported, so mr-sitting cannot purge it. Before you leave this computer, in another terminal, run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists.

The sentence is said again with the last backup list, below the screen
when the run ends, and by the signal fallback and the emergency stop.

After the recovery sheet the line starts "The recovery sheet you printed was removed from this program's memory, but ..." (after both, "Each seed backup page and the recovery sheet you printed were removed from this program's memory, but ..."); a recovery sheet that could not be removed reads "The recovery sheet you printed is still a file in this program's memory, \<path\>, ...".

Then, with no skip:

> Every backup was read back. In Refugium Wallet, open the wallet. At your leisure, load each signing device and register it; Refugium Wallet says which backup each device is loaded from. Each kit's notes are printed from Refugium Wallet (Print kit notes): add them to the kits (beside a sealed bag, never inside it) before handing them over.

If the holder skipped the read-back of a printed public item (D28), the first sentence reads:

> Every backup was read back except these printed public items, whose read-back you skipped: \<kit\> · \<label\>[; \<kit\> · \<label\> ...]. Before you hand over a kit, check by eye that each of them is on its kit's printed page. In Refugium Wallet, open the wallet. At your leisure, load each signing device and register it; Refugium Wallet says which backup each device is loaded from. Each kit's notes are printed from Refugium Wallet (Print kit notes): add them to the kits (beside a sealed bag, never inside it) before handing them over.

With the skip:

> Backups were skipped on this test network. The seeds are wiped before the wallet is delivered: a seed whose words you did not write down is gone. Send this wallet test coins only.

The seeds and passphrases are wiped after the Enter that starts the delivery (SI-8), before the wallet is written, so this screen can stay open. From then on every earlier step in the step list is locked (ST-T-27): "locked: this sitting's seeds are no longer kept, so nothing can be shown or changed any more. Esc goes back to this sitting's last screens." If the wipe failed, a warning is printed at the end, in the full-screen view on this screen too, and the exit code is 32; the wallet is delivered all the same. While a photo that took more than a minute is still being read, the screen also reads:

> One photo of this sitting is still being read in the background, so a copy of it stays in memory until that ends: do not let this computer sleep or hibernate until then. End mr-sitting with Enter, not by closing the window. If it then says that a photo was still being read, turn this computer off before you use it for anything else.

The stop texts replace the earlier end texts. When a SeedHammer was used, each ends with the custody clause given under The steel plates step. When the stop beat the wipe, "The seeds and passphrases are wiped from mr-sitting's memory" is replaced by "mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else". The exit code is 130 when typed, 128+N for a signal and 2 at the end of input.

**SI-STOP-A:** (before SI-5)

> mr-sitting: the sitting stopped before the wallet was finalized: the seeds and passphrases are wiped from mr-sitting's memory, nothing is kept, and no backup was made yet. Run the sitting again from the same approval (new draws make new seeds)

**SI-STOP-B:** (after SI-5 and before SI-9)

> mr-sitting: the sitting stopped before every backup was checked: the wallet it finalized is not delivered and is never used. The seeds and passphrases are wiped from mr-sitting's memory. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. Then run the sitting again from the same approval (new draws make new seeds)

**SI-STOP-C:** (after the result file is saved)

> mr-sitting: the sitting stopped after the wallet was delivered: keep every backup made in it. The seeds and passphrases are wiped from mr-sitting's memory

Before SI-5 the quit question (`Ctrl-Q`, `Ctrl-C`) is ST-Q-01. It does not repeat the SI-STOP-A message printed after confirmation. From SI-5 until the result file is saved it is SI-Q-B, and from that save on it is SI-Q-C. `n` or Esc closes the overlay and changes nothing.

**SI-Q-B:** (the quit question from SI-5 until the result file is saved)

> quit the sitting? The wallet it finalized is not delivered and is never used: mr-sitting wipes the seeds and passphrases from its memory\<running\>. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup.\<device\>

**SI-Q-C:** (the quit question after the result file is saved)

> quit the sitting? The wallet was delivered: keep every backup made in this sitting; mr-sitting wipes the seeds and passphrases from its memory.\<device\>

In SI-Q-B, `<running>` is `; the check now running stops, and no result of it is written` while a check is running, and nothing otherwise. While a photo is still being read, the quit question ends with "A photo is still being read in the background: if that has not ended 5 seconds after you quit, its copy stays in memory, and mr-sitting says so." In SI-Q-B and SI-Q-C, `<device>` is the text given under The steel plates step (the same one ST-Q-02 adds after its last sentence), preceded by a space, while the SeedHammer may hold the payload, and nothing otherwise.

### What it refuses

**RF-M1:** (the plan file is not an approval; exit 8, before any prompt)

> mr-sitting: plan \<path\> is a text plan: this mr-sitting runs only an approval from Refugium Wallet (refugium-approval-\<id\>.json). Make the Refugium again in Refugium Wallet, approve it, and start the sitting from there.

**RF-M2:** (an approval of any format other than `refugium-offline-sitting-3`; exit 8). When the format has a number other than 3:

> mr-sitting: \<path\>: refugium-offline-sitting version \<n\> is not one this release reads (it reads 3). Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.

When the format is another text:

> mr-sitting: \<path\>: format "\<value\>" is not one this release reads (it reads refugium-offline-sitting-3). Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.

When there is no format, or it is not text:

> mr-sitting: \<path\> uses an unsupported Refugium Wallet approval format. Approve the Refugium again in this version and start the sitting from there.

**RF-M3:** (a `record-seed` block in the plan; exit 8)

> mr-sitting: \<path\> has a seat filled from a key record. This version makes or reads every seed in the sitting: approve the Refugium again in Refugium Wallet.

**RF-M5:** (a brought seed's letter is already another seed's; exit 2)

> mr-sitting: letter \<L\> is already \<name\>'s: two seeds of one card cannot share a letter. The session ends here, before any draw: \<name\>'s seed holds letter \<L\> in the plan. If this seed's first word is in block \<L\>, make one of the two seeds another way; otherwise correct the block answer in Refugium Wallet, at this seed ("Which block holds this seed's first word?"), approve again, and start a new sitting

**RF-M6:** (the answer `n` to ST-BR-08; exit 8)

> mr-sitting: \<person\>'s 12-word seed is not used. The session ends here, before any draw: bring a 24-word seed, or in Refugium Wallet have this seed drawn in the sitting, and start a new sitting

**RF-M9:** (`stop` at SI-2; exit 130)

> mr-sitting: stopped before any seed was made: nothing is kept. Run the sitting again from the same approval when you have the blanks. If the wallet is not what you want, change it in Refugium Wallet and approve it again first.

**RF-M12:** (the `--hand-back` path exists; exit 8, as for any output file that exists; before the marker and before any prompt)

> mr-sitting: \<path\> is the hand-back of an earlier sitting of this approval that reached delivery, and mr-sitting never overwrites one. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file (refugium-result-\<id\>.json), do not run this sitting again: take that result to Refugium Wallet and keep every plate and paper made in that sitting. Only if neither exists: destroy that sitting's plates and paper of the seeds made in it (a plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup), destroy that sitting's recovery sheet if one was made and delete every photo of it, move every file of that sitting that is still in this folder out of it (refugium-handback-\<id\>.txt and, if they exist, refugium-result-\<id\>.json, the refugium-closing-in/out-\<id\> files and their .kits.json, .holder-kits.json, .creator-check.json), then run this command again.

A failed wallet check (SI-6) ends with SI-STOP-B, exit 2.

## `mr-sitting verify`

### Synopsis

```sh
mr-sitting verify --plan <I1> --hand-back <I2> [--key <L> | --root <n> | --hot] [--passphrase-exact]
```

### Flags

| Flag | Purpose |
|---|---|
| `--plan <PLAN>` | An approval file Refugium Wallet (mr-gui) wrote (its embedded plan is read) or a text plan; RF-M1 applies to `sit` only |
| `--hand-back <HAND_BACK>` | The hand-back |
| `--key <L>` | Check seed `<L>` [possible values: A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P] |
| `--root <n>` | Check root `<n>` |
| `--hot` | Check the phone wallet seed |
| `--passphrase-exact` | Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note) |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12), or stops with ST-HARD-09 when the input is not a terminal |
| `-h, --help` | Print help |

### What it asks

`--plan -` or `--hand-back -` is refused first, exit 64: "mr-sitting: `--plan` and `verify`'s questions both read stdin, and stdin can be read once. Give `--plan` a file in place of `-`." (with `--hand-back` in both places for that flag).

**ST-V-12:** (the hand-back is of a practice; right before ST-V-01)

> warning: this hand-back is of a practice: its seeds are published, so anyone can have them. A plate that matches here is no backup of a real wallet

**ST-V-01:**

> type the plate as recorded, from the steel or the paper: its 12 or 24 words or its ms1 string, then an empty line:

The full-screen form adds "CompactSeedQR, if present: use hex scanner output, or type raw12/raw24 for binary."

**ST-HARD-05**, **ST-HARD-12** and **ST-HARD-13**, as under `sit` (ST-HARD-05 on test networks only; ST-HARD-12 and ST-HARD-13 on mainnet plans only; ST-HARD-13 comes before the plate or a passphrase is read, once, after the memory valve has fired). A refusal of ST-HARD-13 ends `verify` as ST-V-09 does, exit 130.

**ST-PL-15:**

> \<ST-NAME\>: its passphrase, as \<person\> types it to sign (empty for none; not shown):

**ST-PL-16:**

> \<ST-NAME-04\>: its own passphrase, if it was given one (empty for none; not shown):

**Spaces at a passphrase's ends.** Without `--passphrase-exact`, an answer that begins or ends with a space, a tab or a
byte-order mark loses them, and this line says so, once for each question. The full-screen view then waits for Enter
before a result that would clear the line off the screen:

> mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.

An answer that holds nothing else ends the run with exit 8, and no result is printed:

> mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.

An empty answer means an empty passphrase, as before. With `--passphrase-exact` every answer is taken as typed; give it
when the spaces are part of a passphrase.

### What it refuses

**ST-V-04:** (the plate reads, but its keys are not the ones this plan's sitting made; exit 1. This is the form for a seed
grown from a root; for another seed step (3) reads "if it still fails, this plate does not restore seed \<L\>, and no other
plate rebuilds it; keep this plate: it reads as a whole seed, which can be another card's", and a root's and the phone wallet seed's forms end with the same words on the plate)

> this plate has letter \<L\>; key \<L\> (\<person\>, \<role\>) does not match it: a wrong passphrase, or another set's seed \<L\>. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) if it still fails, keep this plate: it reads as a whole seed, which can be another card's. The creator regrows seed \<L\> from root \<n\>'s plate with mr-sitting child (with seed \<L\>'s own passphrase, if it has one), and engraves and checks a fresh plate for it. A forgotten passphrase cannot be rebuilt: the seat is lost and needs a new card

**ST-V-10:** (the hand-back does not cover its plan; `<reason>` says how; exit 1)

> mr-sitting: incomplete or inconsistent hand-back: \<reason\>

It is checked after the selector check (ST-V-08) and before the memory protections, the network test and every prompt, so nothing is asked and no secret is read.

**ST-V-11:** (the plate is the phone wallet seed and its keys match, but the hand-back's phone wallet block records another length than the plate's or another parent than the plan's; `<reason>` says which; exit 1, no verify code)

> mr-sitting: the phone wallet seed's plate matches, but the hand-back's phone wallet block does not: \<reason\>. No verify code: a card made from this hand-back would not regrow this seed from its parent. Next: verify with the hand-back the sitting wrote, unchanged

`<reason>` is `it records <n> words, and this plate has <m>`, `it records parent seed <L>, and the plan's parent is seed <P>`, or `it records parent seed <L>, and the plan's parent is the brought key of <person> (<role>)`. The length is checked against the hand-back, not the plan: a sitting that answered `y` to ST-HOT-02 records the other length, and its plate verifies.

## `mr-sitting root`

### Synopsis

```sh
mr-sitting root --network <net> --letters <L,…|none> --from coins|dice|pills|dice-hand
```

### Flags

| Flag | Purpose |
|---|---|
| `--network <NETWORK>` | Network: main, signet, testnet or regtest |
| `--letters <L,…>` | The letters this root's plate names, B to P, or `none` [possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, none] |
| `--from <FROM>` | Where the draws come from; they are read from stdin. `coins`: 237 coin flips; `dice`: Dice, hashed (at least 92 rolls); `pills`: 22 Entropia pill draws; `dice-hand`: Dice, hand-checkable (§9.2): 237 bits from the rolls, no hash |
| `--passphrase-exact` | Take the passphrase exactly as typed, a space or tab at its start or end included (without this, such a passphrase is refused) |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12), or stops with ST-HARD-09 when the input is not a terminal |
| `-h, --help` | Print help (see a summary with `-h`) |

### What it asks

**ST-R-01:** (`--from dice-hand` only; apart from the memory questions below, its other prompts are `mr root`'s, and ST-D-18 stands before the draws)

> type your dice rolls (1 to 6) as they land, on as many lines as you like, then an empty line to end: 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; 237 bits are needed, about 142 rolls

## `mr-sitting child`

### Synopsis

```sh
mr-sitting child [--check] --network <net> [--letters <L,…>] [MR1_CARD]... [--card <mr1> …]
```

### Flags

| Flag | Purpose |
|---|---|
| `[MR1_CARD]...` | The card (its mr1 strings), to check the children against |
| `--network <NETWORK>` | Network: main, signet, testnet or regtest |
| `--check` | Check the root's children against the card's seats and print no words (needs a card) |
| `--letters <L,…>` | The letters to print or check, B to P, comma-separated (default: with a card, every letter of its seats but A and the hot seat's; without a card, the letters the plate names) [possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P] |
| `--card <mr1>` | With --check and a card: another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card |
| `--passphrase-exact` | Take the passphrase exactly as typed, a space or tab at its start or end included (without this, such a root passphrase is refused; with `--check`, and at the question for a grown seed's own passphrase, those characters are removed, with a note) |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12), or stops with ST-HARD-09 when the input is not a terminal |
| `-h, --help` | Print help |

Apart from the memory questions below (including ST-HARD-12 and ST-HARD-13), the prompts of `child` are `mr child`'s. As in `mr`, a prompt of `root` or `child` (ST-R-01 included) prints its text only when stdin is a terminal.

Before their own prompts, `root` and `child` ask ST-HARD-05 (as under `sit`) on a test network when their memory could not be locked in RAM, and ST-HARD-12 (as under `sit`) on `--network main` when a memory protection could not be applied; `quit` at ST-HARD-05 prints ST-HARD-09 and exits 130 (2 at the end of input), and a refusal at ST-HARD-12 prints ST-HARD-14 and exits 130 (2 at the end of input). If the memory valve fires during a `root` or `child` run on `--network main`, they ask ST-HARD-13 (as under `sit`) once, before the next secret is read (the draws, the rolls, the root, a passphrase); a refusal or the end of input prints ST-HARD-15 and exits 130 (2 at the end of input), and nothing more is read.

## `mr-sitting restore-sheet`

### Synopsis

```sh
mr-sitting restore-sheet [OPTIONS] --network <NETWORK>
```

### Flags

| Flag | Purpose |
|---|---|
| `--photo <FILE>` | JPEG or PNG of native wallet plates or a recovery sheet |
| `--scan` | Scan the sheet’s text QR codes into a private multiline terminal input |
| `--holder` | Read an individual holder kit with partial wallet records |
| `--network <NETWORK>` | Wallet network: main, signet, testnet or regtest. Use the wallet's original network |
| `--public-out <NEW_FILE>` | Create a public kit for the desktop wallet after all checks pass |
| `--show-seeds` | Display recovered seed records locally, after verification |
| `--passphrase-exact` | Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note) |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12), or stops with ST-HARD-09 when the input is not a terminal |
| `-h, --help` | Print help |

Before it reads anything, `restore-sheet` takes the memory-lock rules of `sit`, with the texts given under `sit`: when its memory could not be locked in RAM and `--best-effort-memory` is absent, it asks ST-HARD-05 on a test network and ST-HARD-12 on `--network main`; `quit` at ST-HARD-05 prints ST-HARD-09 and exits 130 (2 at the end of input), and a refusal at ST-HARD-12 prints ST-HARD-14 and exits 130, as for `child`. When its input is not a terminal, it prints ST-HARD-09 and exits 32 instead, on every network, and reads nothing. Without `--best-effort-memory`, a run that needs more memory than can be locked, or a `--photo` picture that cannot be decoded in locked memory, prints no result, prints ST-HARD-11 and exits 32. Without `--best-effort-memory`, a photo added in `--scan` with Ctrl-O (the full-screen view's "Add another recovery photo") that cannot be decoded in locked memory is refused alone with ST-HARD-17, and the scan goes on.

A photo is read for a minute at most, here and in `sit`. The codes read by then count; with none it says "Reading this photo took more than a minute, so mr-sitting no longer waits for it, and no code was read. Take the photo again: the page fills the picture, on a plain background, in good light." The next photo waits until the one before it is done, for a minute at most: "The photo before this one is still being read. Wait a few minutes, then choose this photo again."

For an English seed, the reader accepts 12, 15, 18, 21 or 24 words.
Type an ms1 plate in lowercase without spaces or hyphens. An intact plate
in another word list needs the recovery route shown for `mr export`.
For an unreadable plate, scan again or compare it with the original.
The reader can fill in `?` marks only with the matching sheet metadata.
Without it, follow the plate repair prompt and compare the result.

**Spaces at a passphrase's ends.** Without `--passphrase-exact`, an answer that begins or ends with a space, a tab or a
byte-order mark loses them, and this line says so:

> mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.

An answer of nothing else ends the run, exit 8:

> mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.

An empty answer means no passphrase. A seat check is read as typed.

When the independent seat check appears, use the value the holder or kit
notes confirmed earlier. A kit for a card without fingerprints can lack
that value for its own seat. In that case Enter twice stops recovery.
The prompt gives a separate `mr export` route with the same card, seeds
and plates and `--accept-unconfirmed-seeds`. That scan does not establish
that the seed or its passphrase is correct.

## `mr-sitting practice`

### Synopsis

```sh
mr-sitting practice [<case>] [--dir <folder>]
```

### Flags

| Flag | Purpose |
|---|---|
| `[CASE]` | The case to run, as `mr-sitting practice` lists it; with no case, the cases are listed and the exit code is 0 |
| `--dir <DIR>` | The folder for the practice files: it must exist and hold none of them (default: a new folder `practice-<case>` here, or `practice-<case>-2`, `-3`, …, made mode 0700); needs a case |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12), or stops with ST-HARD-09 when the input is not a terminal |
| `-h, --help` | Print help |

`practice` runs on signet only, from a case built into the program; it reads and writes no secret of yours. It writes into its folder the case's approval (`refugium-approval-<id>.json`, the same for every run of the case, at start) and `refugium-handback-<plan-id>.txt`. The session is `sit`'s approval route, with every answer pre-filled and the practice rules of the spec; a banner marks every screen. No finalizer process runs: at the finalize step `practice` takes a stored finalized wallet and fits it when this run's hand-back equals the stored one apart from its made-by and networked lines. If it does not, the step ends with ST-PR-11 and exit 2. With no case, `practice` runs no hardening and takes no lock.

### What it prints

**ST-PR-03** (no case; the cases of this build):

```text
practice cases (run one with mr-sitting practice <case>):
  full-1: every kind of seed; passphrases on root 1, seeds B and C and erin's; two passphrases typed differently; a wrong passphrase at root 1's plate check; phone wallet from seed B
  full-2: every kind of seed; passphrases on seed E and dave's; a passphrase typed differently; a wrong passphrase at seed C's plate check; phone wallet from seed B, no plate
  full-3: every kind of seed; passphrases on root 1, seeds E and C and erin's; passphrases typed differently twice; phone wallet from seed C
  full-4: every kind of seed; passphrases on seed B and dave's; passphrases typed differently twice; phone wallet from seed C, no plate
  brought-phone-1: a brought seed with a passphrase and its phone wallet
  brought-phone-2: a brought seed with no passphrase and its phone wallet, no plate
  one-seed: one drawn seed, no phone wallet
```

**ST-PR-01:**

> PRACTICE on signet, case \<case\>: not a real wallet; values are public

**ST-PR-02:**

> PRACTICE on signet, case \<case\>, changed: differs from the stored files

**ST-PR-08:**

> practice files go into \<dir\>: the plan \<file\> and approval now; the hand-back, result and closing files as the sitting goes on

**ST-PR-09:**

> [practice: \<value\>; press Enter to take it]

**Practice hint at SI-5:** (the hint of the finalize step)

> Filled in: the stored finalized wallet, as mr-finalize-sitting would make it from this hand-back. A real holder's sitting runs the finalizer beside mr-sitting here. Case: wallet check

**ST-PR-11:** (exit 2)

> practice: this run changed, so no stored wallet fits its hand-back.

**ST-PR-04:**

> mr-sitting: practice case \<case\> is on \<network\>: practice runs on signet only

**ST-PR-05:**

> mr-sitting: \<path\> already exists: practice writes its files into a folder that has none of them; give another --dir

**ST-PR-06:**

> mr-sitting: there is no practice case \<case\>: mr-sitting practice lists them

**ST-PR-07:**

> mr-sitting: the folder \<dir\> does not exist

**ST-PR-12:**

> mr-sitting: could not make \<path\> (\<os error\>): practice writes its files into a folder it can write; give another --dir

ST-PR-04 is exit 2, ST-PR-05 exit 8 (the file exists), ST-PR-06 exit 64 (an unknown case), ST-PR-07 and ST-PR-12 exit 32 (the folder); ST-PR-01 is the banner while the run matches the stored files and ST-PR-02 once it differs.

### The steel plates step in practice

Only the Steel plates step runs against the SeedHammer emulator, never a SeedHammer and never `picotool` (not even `picotool version`). mr-sitting serves the emulator page on `127.0.0.1` (port 8270, or a port the system chooses when that one is busy; the address is printed at ST-SH-30) from the three files `index.html`, `wasm_exec.js` and `emu.wasm` in `/usr/share/mr-sitting/emulator/`, and stops serving when the practice ends. You open the address in a browser on the same computer. The sealed payload is written to the emulator file `refugium-emulator-<plan-id>.bin` in the RAM-only folder (not in the practice folder); you load it in the emulator with `Load sealed region`, open Sealed Payload, type the plates password, cut the plates the emulator draws, and type each plate's ms1 string here (nothing is pre-filled on these prompts). The erase overwrites the emulator file with `0xFF` bytes and reads it back; the emulator file is wiped with the plates file when the practice ends. If the three files cannot be read or no port can be bound, ST-SH-37 says so once and Enter is refused at ST-SH-30 (ST-SH-38): type `f` to make that payload's backups on paper instead (SI-SF's `f`).

For ST-SH-30, `<open>` is ST-SH-38 if the emulator cannot start. Otherwise it reads:

> Open `http://127.0.0.1:<port>/` in a browser on this computer: mr-sitting serves the SeedHammer emulator there until this practice ends. Press Enter when it is open

ST-SH-30 and ST-SH-02 can offer `none` to skip the remaining steel plates. This option is absent on the approval -2 route. If a payload may already be on the device, the prompt says it will be erased.

For ST-SH-33 and ST-SH-15, `<escape>` initially says the practice or sitting cannot end until erasure. After a failed attempt it explains how to proceed by typing `leave the payload on the SeedHammer`. That leaves the payload in place.

`practice` also shows steel prompts printed below, ST-SH-01 and ST-SH-08 among them. There, "the SeedHammer" means the emulator: keep a real SeedHammer unplugged.

**ST-SH-30:**

> payload \<x\> of \<y\>: practice writes it to a file for the SeedHammer emulator, never to a SeedHammer. \<open\>

**ST-SH-31:**

> warning: the emulator file \<path\> was not written (\<detail\>)

**ST-SH-32:**

> payload \<x\> of \<y\> is written to the emulator file \<path\> and read back the same. In the SeedHammer emulator, load that file with Load sealed region. If asked to load a systemwide payload after restart, choose SKIP. Open Sealed Payload and type the \<n\> words of the plates password; it then works for about 80 seconds. Cut the plates it offers, in this order: \<list\>; the emulator draws each plate beside its screen. Type each plate here from that drawing once all of them are cut.

**ST-SH-33:**

> erase the practice payload: press the SeedHammer emulator's Erase sealed region button, then press Enter here; mr-sitting then erases the emulator file \<path\>\<escape\>

**ST-SH-34:**

> the emulator file \<path\> was not erased (\<detail\>)

**ST-SH-35:**

> the emulator file \<path\> is erased and reads back blank: no practice payload is left in it

**ST-SH-36:**

> the emulator file \<path\> was not erased and may still hold the practice payload; mr-sitting goes on without erasing it and wipes the file when this practice ends. In a real sitting this step tells you how to keep the SeedHammer and erase it later.

**ST-SH-37:**

> warning: mr-sitting cannot serve the SeedHammer emulator on this computer (\<detail\>)

**ST-SH-38:**

> mr-sitting cannot serve the SeedHammer emulator here. Type f to make this payload's backups on paper instead

**ST-SH-39:** (a final line of a practice at its end, printed by a TUI quit and by the end of input too, before SI-10, SI-STOP-A, SI-STOP-B or SI-STOP-C, when the emulator page was served and a write to the emulator file was attempted, even if it failed)

> Close the emulator's browser tab now: it keeps this practice's payload until it is closed.

**ST-PF-11:**

> Shown: practice words, which are published: engrave or keep none of them; this practice's steel plates step cuts them only in the SeedHammer emulator. A real holder writes or engraves them now, seen by no one. Case: \<case tags\>

**ST-PF-28:**

> Practice: the steel plates step writes a file for the SeedHammer emulator and never a SeedHammer; nothing is filled in. A real holder writes the SeedHammer in BOOTSEL, cuts each plate on steel and types it here from the steel. Case: \<case tags\>

## `mr-sitting kit-write`

Use a regular file of at most 262144 bytes for `--kit`. A larger file or a nonregular file is refused before parsing (exit 8): "mr-sitting: --kit needs a regular file of at most 262144 bytes. Export the kit again from Refugium Wallet."

### Synopsis

```sh
mr-sitting kit-write --kit <FILE>
```

### Flags

| Flag | Purpose |
|---|---|
| `--kit <FILE>` | A saved kit payload plan file (line 1 `refugium-kit-payload 1`); neither `sit` nor the current Refugium Wallet writes one |
| `-h, --help` | Print help |

`kit-write` writes a saved kit payload plan to the SeedHammer's kit payload region (address `0x10D00000`) with `picotool load --verify`, the SeedHammer in BOOTSEL. It reads no secret and runs no hardening, lock, network test or logging-terminal check. It needs a RAM-only folder (`$XDG_RUNTIME_DIR` on tmpfs or ramfs; an empty value counts as not set; the `refugium-sitting` folder `sit` makes in it is not checked) for the one file picotool reads, `refugium-device-<pid>.bin`, which it overwrites with zeros and unlinks before it exits, also when a signal stops it. A signal (Ctrl-C, SIGTERM, SIGHUP) that comes before the first device step stops the command there once its checks pass (ST-KIT-14; it then ends by the signal, which the shell reports as 128+N; a Ctrl-C while `picotool version` runs ends that run, and ST-KIT-09 says so); Ctrl-C in its terminal during a device step also ends picotool, and that step is reported as failed (ST-KIT-07); a signal sent to mr-sitting alone lets the step end, and the command reports its result. The plan is read strictly (ASCII lines: `refugium-kit-payload 1`, `set`, `payload <x> of <y>`, `digest`, `records`, then each card's `card <k> <kind>` and `record` lines, then `end`); its digest line is recomputed from its records.

### What it prints

**ST-KIT-01:**

> mr-sitting: the kit payload plan \<path\> cannot be read: \<os error\>

**ST-KIT-02:**

> mr-sitting: kit payload plan \<path\> line \<n\>: \<reason\>

**ST-KIT-16:**

> mr-sitting: \<path\> is a Refugium public kit, not a kit payload plan: kit-write writes only a kit payload plan, which Refugium Wallet no longer saves. To read a public kit, run `mr-sitting kit-view --kit FILE`

(exit 2; it replaces ST-KIT-02 for a file whose line 1 is `# Refugium public kit v1`, the file `kit-view` reads.)

`sit` engraves the steel plates itself and writes no kit payload plan file.

**ST-KIT-03:**

> mr-sitting: kit payload plan \<path\>: its digest line says \<given\>, but its records give \<computed\>: the plan changed after mr-gui wrote it; save it again from mr-gui

When a card of the plan is of a version, a type or a field that this release does not read, or has reserved bits that are not 0, `kit-write` writes nothing (exit 2):

> mr-sitting: kit payload plan \<path\>: nothing was written: card \<n\>: \<the card's refusal, for example `mr1 version 2 is not one this release reads (it reads 1)`\>

**ST-KIT-04:**

> mr-sitting: the packed kit payload did not read back as the plan's records (\<why\>): nothing was written

**ST-KIT-05:**

> mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR \<is not set, or is not on tmpfs or ramfs\>): this command needs one for the file picotool reads

**ST-KIT-06:**

> kit payload \<x\> of \<y\> (\<R\> records, Payload Digest \<digest\>) is written to the SeedHammer and read back the same. Unplug it, connect it to its power supply, and compare the Payload Digest it shows with this one, all 8 groups, before you engrave

`<done>` is `written` for a write and `erased` for an erase.

**ST-KIT-07:**

> mr-sitting: the SeedHammer was not \<done\> (picotool exit \<code\>: \<last\>): check that it is the only board plugged into this computer and that it is in BOOTSEL, then run this command again

**ST-KIT-14:**

> mr-sitting: stopped by a signal before changing the device: the SeedHammer was not \<done\>. Check the connected device and repeat the intended command.

**ST-KIT-09:**

> mr-sitting: picotool, the program that writes the SeedHammer, cannot be used: \<why\>

**ST-KIT-13:**

> mr-sitting: the file \<path\> cannot be written: \<os error\>

The reasons of ST-KIT-02, by number:

| `<reason>` | Text |
|---|---|
| r1 | the plan is ASCII text, each line ended by one line feed, with no empty line |
| r2 | line 1 must be refugium-kit-payload 1 |
| r3 | expected set and 16 lower-case hex digits |
| r4 | expected payload \<x\> of \<y\>, with 1 \<= x \<= y |
| r5 | expected digest and 8 groups of 4 lower-case hex digits |
| r6 | expected records and a number from 1 to 255 |
| r7 | expected card \<k\> mr1, card \<k\> mk1 or card \<k\> md1 (`<k>` the number due) |
| r8 | card \<k\> holds no record |
| r9 | a record of an \<kind\> card starts \<kind\> and then holds only the characters qpzry9x8gf2tvdw0s3jn54khce6mua7l |
| r10 | expected a record line, the next card or end |
| r11 | nothing may follow end |
| r12 | records says \<R\> but the plan holds \<r\> record lines |
| r13 | the records joined by line feeds are \<b\> bytes; a kit payload holds at most 32734 |

## `mr-sitting kit-view`

Use a regular file of at most 262144 bytes for `--kit`. A larger file or a nonregular file is refused before parsing (exit 8): "mr-sitting: --kit needs a regular file of at most 262144 bytes. Export the kit again from Refugium Wallet."

### Synopsis

```sh
mr-sitting kit-view --kit <FILE> [--network <NETWORK>]
```

### Flags

| Flag | Purpose |
|---|---|
| `--kit <FILE>` | A public kit file (Refugium Wallet's "Export kit file" on a saved wallet, or `restore-sheet --public-out`), or a saved kit payload plan file (the file `kit-write` takes) |
| `--network <NETWORK>` | The network the wallet was made for: `main`, `signet`, `testnet` or `regtest`. Needed for a kit with a wallet card unless its key plates are for mainnet |
| `-h, --help` | Print help |

`kit-view` opens a saved public kit in a full-screen viewer, so a holder can copy its cards to paper by hand or by scanning, or read what a card holds. Line 1 of the file says which it is. A kit payload plan (`refugium-kit-payload 1`) is read with the checks of `kit-write` (ST-KIT-02, ST-KIT-03 and the ST-KIT-04 digest check, same exit codes), and each record is headed `Kit <x>/<y>  Card <k>  Part <i>/<n>`. A public kit (`# Refugium public kit v1`, which Refugium Wallet's "Export kit file" and `mr-sitting restore-sheet --public-out` write) is read line by line: empty lines and lines starting `#` are skipped, and every other line is one entry, shown in the file's order: an `mr1`, `mk1` or `md1` record (an `mk1` record may start `@<n>=`, its seat), headed `Public kit  Card <k>  Part <i>/<n>` (with `Seat @<n>` added after two more spaces for a seat's key), or a `card digest:`, `seat key:` or `--seat-check` line, headed `Public kit  Card digest`, `Public kit  Seat key` or `Public kit  Seat check`. Consecutive records of one kind and seat are one card. A seat's key shows without its `@<n>=`: its QR and text are the record as engraved. Each entry shows on the screen titled `REFUGIUM  /  KIT BACKUP`. A kit holds public data only: it reads no secret and touches no SeedHammer, no picotool and no RAM-only folder, and it writes nothing. It needs a terminal on both standard input and standard error. The `--network` value changes only the decoded description, never the records. With no flag, mainnet key plates give the description for mainnet; a wallet card beside test-network key plates, or beside no key plate, makes `kit-view` exit 2 and ask for `--network`; a `--network` that does not fit the key plates exits 8. A kit with no wallet card needs no flag.

At 80 columns by 20 rows or larger, the viewer lists the views on the left when they fit beside the content. On smaller screens the footer lists the keys. Choose a view by key:

| Key | View |
|---|---|
| `Q` | `QR code`: the record as one QR code, when the terminal is large enough for it (otherwise `Full QR needs <c> columns x <r> rows.`; a record too large for one QR says `Too large for one QR. Press T for exact text.`) |
| `C` | `Hand copy`: the QR one module at a time, `Row <r> of <R>    Column <c> of <C>`, each marked `[###]  FILL BLACK` or `[   ]  LEAVE WHITE`; copy left to right and leave a 4-cell white border (start at row 1, column 1 inside it). The border reminder appears at heights of 15 rows or more. `N` or Space moves on one cell, `P` or Backspace back |
| `T` | `Backup text`: the exact record text |
| `D` | `Decoded`: for a public key card, `Public key` with its fingerprint, path, xpub and the wallets it names (`Names wallet: 7cb27ebf`, or `Names no wallet`); for a wallet card, `Wallet card (<network>)` with what `mr decode` prints for it on that network; for another card, a line saying the exact record is under `T`; for a card digest, seat key or seat check line of a public kit, a line naming it (the exact text is under `T`) |
| `[`, `]` | the previous or next record (across cards); copy every part of a card, in order |
| Up, Down, PgUp, PgDn | scroll |
| Esc or end of input | close the viewer: exit 0 |
| Ctrl-Q, Ctrl-C | stop the viewer: exit 0 (it holds no secret and changes nothing) |
| a signal (SIGINT, SIGTERM, SIGHUP, SIGQUIT and the like) sent to `mr-sitting` | stop the viewer: exit 128 + the signal's number |

A card that cannot be decoded shows its reason under `D` ("Cannot decode key. Any command options below apply to mr, outside kit-view." or "Cannot decode wallet for \<network\>. Any command options below apply to mr, outside kit-view.", each followed by the reason); its QR and exact text still show.

### What it prints

**ST-KIT-15:**

> mr-sitting: kit-view needs an interactive terminal

(stderr, exit 32; it comes after the file is read and checked, so a bad file gives the refusals below first.)

**ST-QV-07:**

> mr-sitting: \<file\> is neither a public kit nor a kit payload plan (line 1 is not "# Refugium public kit v1" or "refugium-kit-payload 1"): open a public kit file. Refugium Wallet saves one: on Restore, open the saved wallet, press Get public records from this wallet, then View records, then Export kit file. `mr-sitting restore-sheet --public-out FILE` writes one too

**ST-QV-08:**

> mr-sitting: \<file\> is a Refugium public kit in a version other than v1, the only one this mr-sitting reads: install the mr-sitting released with your mr-gui, then open the file again

**ST-QV-09:**

> mr-sitting: public kit \<file\> line \<n\>: \<reason\>: export the kit file again from Refugium Wallet

`<reason>` is `not a public record (an mr1, mk1 or md1 record, a card digest, a seat key or a seat check line)` (also for a line that is not UTF-8), or `a record of an <kind> card starts <kind> and then holds only the characters qpzry9x8gf2tvdw0s3jn54khce6mua7l`.

**ST-QV-10:**

> mr-sitting: public kit \<file\> holds no record: export the kit file again from Refugium Wallet

A file that cannot be read gives `mr-sitting: the kit file <file> cannot be read: <error>` (exit 32). ST-QV-07 to ST-QV-10 are exit 2, and all of them come before the terminal check.

## `mr-sitting kit-wipe`

### Synopsis

```sh
mr-sitting kit-wipe
```

### Flags

| Flag | Purpose |
|---|---|
| `-h, --help` | Print help |

`kit-wipe` overwrites the SeedHammer's kit payload region with 65,536 random bytes (not secret, not kept) with `picotool load --verify`, the SeedHammer in BOOTSEL. Its prerequisites are `kit-write`'s.

If the system cannot supply random bytes, the wipe stops before writing to the device (exit 32). The kit remains on the device.

> mr-sitting: the random bytes for the wipe could not be drawn

### What it prints

**ST-KIT-08:**

> the SeedHammer's kit payload region is overwritten with random bytes and read back the same: the kit payload is gone from it. This does not touch the sealed payload region: if a sitting stopped or ended with its payload on this SeedHammer, run mr-sitting erase-sealed too

**ST-KIT-07:**

> mr-sitting: the SeedHammer was not \<done\> (picotool exit \<code\>: \<last\>): check that it is the only board plugged into this computer and that it is in BOOTSEL, then run this command again

**ST-KIT-14:**

> mr-sitting: stopped by a signal before changing the device: the SeedHammer was not \<done\>. Check the connected device and repeat the intended command.

## `mr-sitting erase-sealed`

### Synopsis

```sh
mr-sitting erase-sealed
```

### Flags

| Flag | Purpose |
|---|---|
| `-h, --help` | Print help |

`erase-sealed` erases the SeedHammer's sealed payload region (`0x10E00000` to `0x10E10000`) with `picotool erase`, reads it back with `picotool save` and counts the bytes that are not `0xFF`. Run it, with the SeedHammer in BOOTSEL, for a sitting that stopped or left the payload on the device, until it reports the region blank. Its prerequisites are `kit-write`'s; the file picotool saves into may hold ciphertext, so it is overwritten with zeros before it is unlinked.

### What it prints

**ST-KIT-07:**

> mr-sitting: the SeedHammer was not \<done\> (picotool exit \<code\>: \<last\>): check that it is the only board plugged into this computer and that it is in BOOTSEL, then run this command again

**ST-KIT-10:**

> the SeedHammer's sealed payload region is erased and reads back blank

**ST-KIT-11:**

> mr-sitting: the SeedHammer's sealed payload region did not read back blank (\<b\> of 65536 bytes are not erased): run this command again

**ST-KIT-12:**

> mr-sitting: the SeedHammer's sealed payload region could not be read back: \<detail\>

**ST-KIT-14:**

> mr-sitting: stopped by a signal before changing the device: the SeedHammer was not \<done\>. Check the connected device and repeat the intended command.

## `mr-sitting kit-seed`

### Synopsis

```sh
mr-sitting kit-seed --request <FILE> --check <NEW_FILE> [--passphrase-exact] [--best-effort-memory]
```

### Flags

| Flag | Purpose |
|---|---|
| `--request <FILE>` | The kit request file Refugium Wallet saved |
| `--check <NEW_FILE>` | The check file to write; it must not exist |
| `--passphrase-exact` | Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note) |
| `--best-effort-memory` | Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap). Without it, a failed lock asks ST-HARD-05 (on `main`, ST-HARD-12). Non-terminal input is refused first (KS-46) |
| `-h, --help` | Print help |

`kit-seed` makes a second plate of one person's seed for a kit, checks it, and writes a small public check file. It runs offline, on any day, and takes one seed per run: for the next person, run it again. It draws no seed, makes no wallet, and reads and writes no approval, plan, hand-back or receipt. Your wallets, the card and every earlier plate are not changed.

### The two files

Both are UTF-8 text of at most 65,536 bytes. Every line ends with one line feed; there is no empty line, no carriage return and no space at either end of a line. The keys come in the order shown. An unknown, missing, repeated or misplaced line refuses the whole file. Neither file holds a secret. The files carry no signature: a check file alone does not mark a plate in Refugium Wallet, which also asks for the check code.

The kit request (Refugium Wallet writes it, `kit-seed` reads it), with test seeds on signet:

```text
refugium-kit-request 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seeds 2
seed E fay
key @1 c54303d1 m/270028'/1'/1' tpubDDMjX4f7Neaw4J4wGiuPrpQVXKnYFYcLtMbomxRZt2fkLueHMgrN66jDpJbzbJYkEk2U8uMe3RcLQr7FDr24rWdnuHB6nVE4mUvk114ehiC
seed F bob
key @2 0d9dbf98 m/270028'/1'/2' tpubDCytpUXawMApMn6CTyFkqrfhgR24YfgzRrChqX4LDAq99PpEEand4c7PMgtWMQVJHLgA48bjBd7qzqAH37SYCKaJXCgXzrChCdmwM7CwZkE
end
```

`request` is 32 random hex digits, new for each saved file; `network` is `main`, `signet`, `testnet` or `regtest`; `set` and `card` are the card's set id and digest; `seeds` is the number of `seed` blocks, 1 to 32. A `seed` line is a letter `A` to `P` and the person's name (1 to 64 letters and digits of any script, spaces and `. , ' - ’ _ ( )`). Each `key` line is one seat the seed fills: the seat, the master fingerprint (`00000000` when the card was made without fingerprints), the path from `m` and the extended public key.

The check file (`kit-seed` writes it, Refugium Wallet reads it):

```text
refugium-kit-check 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
request-sha256 130cb0dca23269a7cdc9a99f928ba3852dc4663c23068576d6db09c069057da3
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seed F @2
from plate
passphrase none
copy steel
read-back full
seedhammer erased
end
```

`request-sha256` is the SHA-256 of the request file. `from` is `plate` or `root` (grown from a root plate); `passphrase` is `none` or `typed` (that one exists, never what it is); `copy` is `steel`, `paper` or `have`; `seedhammer` is `erased`, `left` (the way out was used after this run's own load) or `unused` (no steel was cut in this run). There is no date.

The check code is the first 4 bytes, as upper-case hex `XXXX-XXXX`, of the SHA-256 of the line `refugium-kit-check-code 1` followed by the check file's bytes.

### What it asks

At the start, in this order: the session lock of `sit` (a sitting and a `kit-seed` cannot run at once) and its wipe of what a stopped run left; then the request; then the check file's path; standard input and standard error must be a terminal; then the host checks, the memory lock and the terminal of `verify`. Before each read of a seed, a passphrase or the six words the memory valve's consent is asked, as in `verify`.

**The kit marker.** If an earlier run of this computer may have left a locked seed on the SeedHammer, that is dealt with first:

> A kit sitting on this computer stopped while the SeedHammer may still have held a locked seed. It must be erased before this run can go on. Plates that were answered matches are good. Cut through every line of any second plate cut in that stopped run and not answered matches. If a later sitting loaded the SeedHammer and you have not cut all of its plates yet, type stop and cut them first. Otherwise connect the SeedHammer with BOOTSEL held and type erase, or type gone if you no longer have it:
>
> This computer cannot erase it now: \<why\>. Type stop and start again once that is put right, or use the offline stick.

`erase` runs the erase with its read-back; Enter asks again; `stop` ends the run and erases nothing; `gone` asks:

> Is the SeedHammer lost, or was it already erased with mr-sitting erase-sealed? If it is lost, destroy the old paper with the six words. Go on without erasing? (y/n)

**Whose kit**, from a numbered list of the request's seeds; a number or a name:

> Make a second seed plate for a kit. Your wallets are not changed. Whose kit? Type a number or a name:
>
> There is no \<answer\> here. Type a number or a name from the list:
>
> \<answer\> has more than one seed here. Type the number:

**How** the second copy is made: `steel`, `paper` or `have`:

> How do you want the second copy of SEED \<L\>? Type steel (the SeedHammer cuts it), paper (you write it down), or have (you already have a second copy and want it checked):
>
> Steel is not possible on this computer: \<why\>. Type paper or have, or stop and use the offline stick:

**The plate from the backup box**, its words or its `ms1` line. A typed seed must match the request's public keys, fingerprint and key together, or the key alone where the fingerprint is `00000000`; a passphrase is asked when it is needed, is never shown, written or cut, and is wiped with the seed. Without a match no plate is cut and no check file is written.

> Take SEED \<L\> out of your backup box. Type its words, or its ms1 line, from the plate. Spaces and capitals do not matter. If SEED \<L\> has no plate of its own and grows from your root plate, type the root plate instead. Then an empty line:
>
> That does not read as a seed: \<reason\>. Nothing is wrong yet. Type it again:
>
> SEED \<L\> for \<name\> matches your wallets. If you entered a root, this is the seed grown from it.
>
> This is SEED \<M\>, \<other name\>, not SEED \<L\>, \<name\>. Put it back and take out SEED \<L\>.
>
> This looks like your root plate. If the root has a passphrase, type it now (not shown). If it has none, press Enter:
>
> SEED \<L\> does not match without a passphrase. Type the passphrase \<name\> uses with this seed (not shown). It is not engraved and not stored. If there is none, press Enter:
>
> That passphrase does not match. Capitals matter, and so do spaces inside it. Type it again, or press Enter to give up:
>
> No match. Retry the root passphrase (hidden), or press Enter to read the plate again:

At each of these four questions, without `--passphrase-exact`, an answer that begins or ends with a space, a tab or a
byte-order mark loses them, and this line says so:

> mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.

An answer that holds nothing else ends the run with exit 8: this line, then the endings of a stop ("Stops" below).

> mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.

An empty answer means what the question says. With `--passphrase-exact` every answer is taken as typed.
>
> This is not shown to be SEED \<L\>, \<name\>. If the seed has a passphrase, check that first: without it this plate cannot be checked against your wallets, and no second plate is made. It may be another person's seed, a root plate or your phone wallet's seed. Do not throw the plate away.

After the text that begins `This is SEED <M>` and after the text that begins `This is not shown to be SEED <L>` comes `press Enter to go on`, because the form for the typed plate covers the screen; then the plate is asked for again.

The plate from the box goes back before the new one is typed. Only the typed word `away` goes on:

> Put the plate you just typed back in your backup box now. Keep the new copy separate. A root plate and the seed grown from it are different. Type away when it is done:

**Steel.** Six words from the computer's random source lock the seed on its way to the SeedHammer; they are typed back. The seed is loaded as one sealed payload with the title `SEED <L>: DEVICE`, cut, and its `ms1` line typed back from the new steel:

> Write these six words on paper. They lock the seed on its way to the SeedHammer. Show them to nobody, and keep the paper until this run ends: \<six words\>. Then type them back:
>
> Those are not the six words. Look at the paper again.
>
> Loading replaces a locked seed that is still on the SeedHammer. If a sitting left one there that you have not cut yet, stop here and cut it first. Hold the SeedHammer's BOOTSEL button while you plug it into this computer, and unplug every other board. Press Enter when it is connected, or type paper to write the seed down instead:
>
> This computer cannot remember that the SeedHammer is loaded. If this run stops, run mr-sitting erase-sealed before anything else.
>
> The SeedHammer is loaded. Unplug it, connect it to its own power, open Sealed Payload and type the six words. It then works for about 80 seconds. Cut SEED \<L\>: DEVICE. When it is cut, type its ms1 line here, read from the new steel and from no other copy, then an empty line:
>
> The copy of SEED \<L\> you typed matches.

A match is answered with this last text on all three routes: steel, paper and have. On steel, ST-UI-01 follows it, because the erase starts on a new screen.

A new plate that does not match, or does not read, is answered with:

> The new copy is not right: \<reason\>. Type a to type it again\<choices\>, or press Ctrl-C to stop:

It can be typed again (`a`), cut again (`e`), loaded again (`w`) or made on paper (`p`). No answer accepts an unmatched plate. Before `e`, `w` and `p`, one of these two is shown, the second when the typed plate is another person's seed:

> If the SeedHammer cut a new SEED \<L\> plate in this run, that plate still holds readable parts of the seed. Destroy that plate only, never a plate that was not cut in this run: cut through every line. Type destroyed when it is done, or none if nothing was cut:
>
> The plate you typed is SEED \<M\>, \<other name\>, so this run did not cut it. It may be the only plate of that seed: do not destroy it. Put it back where it came from. If the SeedHammer also cut a new SEED \<L\> plate in this run, cut through every line of that one. Type destroyed when it is done, or none if nothing was cut:

The SeedHammer is then erased and read back, as in `sit`; the run cannot go on before the region reads back blank. The way out for a stuck device is the one of `sit`, and shows the first of these two texts after this run's own load, the second when the erase was the one asked for at the start:

> The SeedHammer was not erased and may still hold SEED \<L\>, locked with the six words. Destroy the paper with the six words now. Keep the SeedHammer with you until mr-sitting erase-sealed says it is blank. If somebody could have both the SeedHammer and that paper, treat SEED \<L\> as stolen: in Refugium Wallet open Kits and choose This kit is gone.
>
> The SeedHammer was not erased and may still hold the locked seed of an earlier run. If you still have the paper with its six words, destroy it now. Keep the SeedHammer with you until mr-sitting erase-sealed says it is blank. If somebody could have both the SeedHammer and that paper, treat that seed as stolen: in Refugium Wallet open Kits and choose This kit is gone.

After an erase that reads back blank:

> The SeedHammer is erased. Now destroy the paper with the six words. Type destroyed when it is done:

**Paper.** The title `SEED <L>: SIGNING DEVICE ONLY`, the words and the `ms1` line are shown; after Enter the screen is cleared and the copy is typed back in full:

> Write this down exactly, with the title. Seen by no one, no photo. Press Enter when it is written; this program then clears the screen.
>
> Type it back from the paper, its words or its ms1 line, then an empty line:

**Have.** A second copy that existed already is typed in full:

> Type your second copy of SEED \<L\>, words or ms1 line, not the one you just put back. This program cannot tell two equal copies apart. Then an empty line:

**The check file** is then created (nothing is ever replaced), written and read back, and its code is typed back:

> The check file could not be written to \<path\>: \<why\>. Press Enter to try again, or type another path that does not exist yet, with its folder (./name puts it in the folder this program was started in):
>
> The check file is written: \<path\>. It holds no secret. Write this check code on paper: \<code\>. Refugium Wallet asks for it.
>
> Type the check code from your paper:
>
> That is not the code. It is on the screen above.

At the path prompt, Enter alone takes the same path. A new path must begin with `/`, `./` or `../` and is taken as typed, without the spaces around it. Any other answer shows the prompt again and makes no file, because a seed, a passphrase or the six words typed there by mistake would become a file's name. `<why>` in that text is the system's own text of the failure, or `it read back different bytes`.

**The end.**

> Done. Put the new SEED \<L\> copy in an envelope marked \<NAME\>, SECRET, and keep it apart from your backup box until you pack the kit. Take the check file and the code to Refugium Wallet. For the next person, run this command with a new --check file name.
>
> This window may still hold the seed that was typed or shown in it. Write down what you still need from this screen, then close this window.

`<choices>` is, for steel `, e to cut it again, w to load the SeedHammer again, p for paper instead`; paper `, e to see it again`; have: nothing.

`<why>`, in the text that says steel is not possible, is `no RAM-only folder was found (XDG_RUNTIME_DIR <is not set, is not on tmpfs or ramfs, or holds refugium-sitting, a folder of another user>)`, `the RAM-only folder <path> cannot be made: <os error>`, `picotool cannot be used: <the reason of its own check>`, or `this computer's random source failed (<os error>)`. In the text that says this computer cannot erase it now, it is one of the first two.

`<reason>`, when a typed plate does not read, is one of `word <n> is not a word of the BIP-39 English list`, `word <n> is the start of more than one BIP-39 English word: give at least its first 4 letters`, `a seed has 12 or 24 words; this has <n>`, `the words' checksum fails: a word is mistyped, or two are swapped`, `the ms1 string does not read as a seed: a character is mistyped`.

When the new copy is not right, `<reason>` is `it does not read as a seed (<why>)`, `it is SEED <M>, <other name>`, `it is a seed, but not SEED <L>`.

### Stops

End of input, Ctrl-C, SIGTERM, SIGHUP, the full-screen view's stop, or `stop` alone at any prompt but the hidden passphrase prompts, stops the run. The RAM files are wiped. No check file exists unless it was already written. A stop at a question of the shared host checks ends as in `verify`, without the texts below. When the memory limit ends the run, ST-HARD-11 comes first and the exit code is 32. The run then says where things stand, and, if a plate was asked for, the text above about the window:

> Stopped. The SeedHammer has not read back blank: it may still hold a locked seed from an earlier run. If a later sitting loaded it, cut and check its plates first. Then connect it with BOOTSEL held and run: mr-sitting erase-sealed. No check file was written. Your wallets and your backup are as they were. If you wrote a new copy on paper in this run and it was not answered matches, destroy that new paper only. Keep every plate and paper you had before this run.
>
> Stopped. Nothing was put on the SeedHammer in this run. An earlier load may still be on it. No check file was written. Your wallets and your backup are as they were. If you wrote a new copy on paper in this run, destroy that new paper only. Keep every plate and paper you had before this run.
>
> Stopped. Your wallets and your backup are as they were, but the SeedHammer may still hold SEED \<L\>, locked. Connect it with BOOTSEL held and run: mr-sitting erase-sealed. Then destroy the paper with the six words. A new plate that was not answered matches: cut through every line.
>
> Stopped. The SeedHammer holds nothing and no check file was written. Your wallets and your backup are as they were. Cut through every line of any new plate that was not answered matches, and destroy any new paper copy written in this run. Keep every plate and paper you had before this run.
>
> Stopped. The copy matched, but no check file was written. Keep the matching copy safe. Run this command again and choose have.
>
> Stopped after the check file was written: \<path\>. Its code is \<code\>. The new copy is good.

A stop at the start-up question or the start-up erase, or before this run's first write while that erase has not read back blank, shows the first of these. Then, in order: a stop before any write to the SeedHammer; from the first write until the erase reads back blank; after the erase while a paper copy that replaced steel is not yet matched; with the new copy matched and no check file, on steel after the erase, and on paper or with `have`, where nothing was written to the SeedHammer; and after the check file is written.

### What it refuses

A refusal at the start is printed to standard error after `mr-sitting:`, before any secret is read, and nothing is written:

> the kit request \<path\> cannot be read: \<os error\>
>
> \<path\> line \<n\> is not a kit request this program reads: \<reason\>. Save the request again from Refugium Wallet (Kits, Save the kit request)
>
> \<path\> was written for a different version (line 1 is \<line 1\>). Use a Refugium Wallet and an offline stick of the same release
>
> the check file \<path\> cannot be used: \<it already exists; name a new file, or its folder does not exist\>
>
> kit-seed shows and reads a seed, so it runs only in a terminal. Start it again there, and redirect neither its input nor its messages

In the second of these, `<n>` is the line number and `<reason>` one of: `more than 65,536 bytes`, `not plain text`, `there is a line after end`, `expected <key>`, `seat @<i> appears twice`, `<key>: <form of the value>`, `the file does not end with end`. A first line that names another format version has the third of these texts.

### Exit codes

| Code | Meaning |
|---|---|
| 0 | The check file was written and its code typed back |
| 2 | The request's contents (its lines or its version); the end of the input before that, or at a prompt |
| 8 | The check file's path is taken; standard input or standard error is not a terminal; a passphrase that holds only spaces, tabs or a byte-order mark |
| 32 | The request cannot be read, the check file's folder does not exist, a RAM file could not be wiped, the session lock is held or cannot be taken, or the memory valve ended the run (ST-HARD-11) |
| 64 | Usage |
| 128+N, 130 | A signal N; a typed stop |
| others | Only those of the shared start checks, unchanged |

---

## `mr-sitting glossary`

### Synopsis

```sh
mr-sitting glossary [<term>]...
```

### Flags

| Flag | Purpose |
|---|---|
| `[TERM]...` | The term, in any case; a space reads as `-`. The words after `glossary` are one term, joined by one space |
| `-h, --help` | Print help |

`glossary` reads no secret and takes no hardening, lock or file. With no term it prints every entry, a header line, then one `<term>: <text>` per line, on stdout (exit 0); with a term it prints that entry alone (exit 0), or ST-G-02 on stderr (exit 64) if there is none. In the sitting, Ctrl-G opens the same entries as an overlay.

**ST-G-02:**

> mr-sitting: there is no glossary entry \<term\>: mr-sitting glossary lists them

The entries, as this build prints them:

```text
mr-sitting glossary: each term and what it means (mr-sitting glossary <term> shows one):
card: the wallet card (its mr1 strings): the wallet's public description, which the sitting's finalizer makes from the approval and the seeds. It holds no secret: it records which seed fills each seat and how the wallet spends.
seat: a place on the wallet card for one key, numbered @0, @1 and so on. One seed may fill more than one seat.
seed: the secret a signer makes its keys from, written as 12 or 24 words. Each seed of a wallet card has its own letter, A to P, read from its words.
root: a seed kept only to make other seeds again: its plate, titled like ROOT 1: OFFLINE COMPUTER ONLY, regrows the seeds grown from it. A root is never loaded on a signer.
grown: a grown seed is made from a root by BIP-85, so it can be made again from the root's plate (and the root's passphrase, if any) with mr-sitting child.
brought: a brought seed is one its holder already has, typed into the sitting so that its keys go on the wallet card. Its letter is read from its words.
drawn: a drawn seed is a new seed made in the sitting from random bits its holder draws: dice, coin flips or Entropia pills.
hand-checkable: dice, hand-checkable: each roll becomes bits by a fixed table (1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1), so each word can be checked by hand from its rolls. It needs more rolls than hashed dice.
hashed: dice, hashed: the rolls are mixed by SHA-256 into the seed's bits. Fewer rolls, but no word can be checked by hand.
coins: coin flips: each flip is one bit, H for 1 and T for 0.
pills: Entropia pills: pills drawn one at a time, each landing on a word that gives 11 bits, with a few coin flips for the bits left over.
passphrase: an extra secret typed with a seed's words. The same words with another passphrase make another wallet; empty means none. No plate holds it: its holder keeps it in memory or apart from every plate.
ms1: an ms1 string is the same seed as its words, written another way (codex32, BIP-93): either one alone restores the seed.
plate: a seed's words and its ms1 string, written on paper or engraved on steel under the plate's title. It restores that seed, so it is a secret.
plates-file: the plates file is the sealed payload mr-sitting writes to the SeedHammer for the steel plates, encrypted with the plates password. On this computer it is kept only in RAM and wiped when the sitting ends; the copy written to the SeedHammer stays in it until it is erased (the Steel plates step erases it, or mr-sitting erase-sealed).
phone-wallet: the phone wallet seed is made from its holder's seed by BIP-85, for a phone wallet app or Refugium Wallet's hot wallet, with a letter no other seed of the wallet card has.
bip85: BIP-85 is a published way to make child seeds from a seed: the same seed always gives the same child at the same number.
hand-back: the hand-back is the file the sitting writes beside its result: each seed's public keys and fingerprints, and no secret. Refugium Wallet reads it with the result.
wallet-check: the wallet check: once the sitting has finalized the wallet, it works each seat's key out again from the seeds it holds, proving that the seeds made and typed in tonight rebuild the wallet. It comes before any backup is made, and nothing is delivered if it fails.
fingerprint: a short public number (8 hex digits) that names a seed with its passphrase: another passphrase gives another fingerprint.
practice: practice mode (mr-sitting practice) runs a stored sitting on signet with every answer filled in from published values. Nothing made there is a real wallet.
bootsel: BOOTSEL is the SeedHammer's mode for being written by a computer: hold its BOOTSEL button while you plug its USB cable into the computer, then let go. mr-sitting writes and erases the sealed payload only in this mode.
```

## `mr-sitting --sitting-format`

### Synopsis

```sh
mr-sitting --sitting-format
```

### What it prints

The newest approval format this `mr-sitting` reads, on one line on stdout, exit 0:

```text
refugium-offline-sitting-3
```

Refugium Wallet asks this before it passes an approval to `mr-sitting sit`. `--sitting-format` reads no secret and takes no hardening, lock or file. It is answered before the other arguments are read, so `mr-sitting --help` does not list it. Given with any other argument, it is not answered and the command line is read as usual: `mr-sitting --sitting-format sit`, say, is the usual usage error on stderr, exit 64, while a `-h` or `--help` before it (`mr-sitting --help --sitting-format`), or a `-V` or `--version` right after `mr-sitting`, prints that text instead, exit 0.

## The TUI

When `sit` or `practice` runs on a terminal of at least 80 columns and 24 rows, the sitting draws a screen with a step list. The keys:

| Key | On a step screen | In the step list | In an overlay |
|---|---|---|---|
| printable, Backspace, Enter | the answer (a passphrase does not echo) | Enter: go to the chosen step | `y` yes, `n` no (questions) |
| Esc | open the step list | back to the current screen | `n` (questions); close (glossary) |
| Up, Down | nothing | move the choice | glossary: scroll by one row |
| PgUp, PgDn | scroll the body | nothing | glossary: scroll by a page |
| Ctrl-G | the glossary overlay | the glossary overlay | nothing |
| Ctrl-Q, Ctrl-C | the quit question | the quit question | quit question: `n` |
| `s` | the first seed backup's screen, when it shows `S: all seed QRs (print/scan)`: the seed series (below) | nothing | nothing |
| `c` | on the screen that keeps an answer: change the kept answer | nothing | nothing |
| `b` | the dice-hand words screen: toggle | nothing | nothing |
| `q` | the seed backup screen (below): open the paper backup viewer | nothing | nothing |

`Esc` in `Camera preview`: back to the seed series; `Enter`: verify the shown frame.

On the show step of a paper backup, the full-screen view shows the task `Record the seed backup` with the line `Q: view backup (QR, words or text). Enter: continue.` Enter goes on; on a paper copy of the approval -2 route, with the RAM-only folder, the line reads "Q: view backup (QR, words or text) · P: print this backup · Enter: continue with your copy." and P writes a page with this seed only (its words, its ms1 string, an ms1 QR and a CompactSeedQR) to the RAM-only folder: "Open \<path\> in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy.", then "This page is a copy of \<title\>: anyone who reads it can restore this seed. The viewer and the printer's own memory can keep a copy: use a printer that is not shared and not on a network. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file. After printing, run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists. Show the page to no one, and do not photograph it." Enter removes the page and the record screen returns; the printed page is then read back like any paper copy; `Q` opens the private paper backup viewer (title `REFUGIUM  /  SEED BACKUP`), the viewer of `kit-view` for one seed. Its first QR is CompactSeedQR (the raw BIP-39 entropy); `F` switches it to a QR of the exact ms1 text, for scanners that read text. `T` shows the ms1 text, `D` the English words, `C` the hand-copy view; Esc closes it, and Ctrl-Q or Ctrl-C asks the quit question. A screenshot of either seed QR is a copy of the seed: keep it offline and private, and record the seed's title and keep any required passphrase separately. In line mode (no full-screen view) these screens are not offered; the step waits for Enter as before. The prompt ST-PL-01 below ends with the sentence `Press Enter when the backup is done` in both line and full-screen modes.

You can also press `Q` on the words screen of a grown key or phone wallet seed. The QR viewer needs 50 columns and 10 rows. Below that it shows `Resize to 50 x 10`.

After printing with P, the record screen reminds you:

> backup "&lt;title&gt;" is on the printed page: its words and ms1 string under the title "&lt;title&gt;". If that page did not print, write them on paper under that title now.

On the first seed backup of the sitting, while every plate is still unchecked, that line reads `Q: view backup · S: all seed QRs (print/scan) · Enter: continue`, and `S` opens the seed series (`Seed backup series`), which checks every planned seed backup from one screen. Scan a seed's ms1 QR (or its hex; type `raw12` or `raw24` before a binary CompactSeedQR scan) or type its words; each seed read asks its passphrase, as a plate check does. `print` writes the private print sheet to the sitting's RAM-only folder (the sitting removes it when you leave the series), `view` shows each seed, and `single` goes back to checking one plate at a time. `camera` captures the whole sheet from a Linux MJPEG or YUYV camera into memory and leaves no file; the mr-sitting-stick has no camera support. In the full-screen view `camera` opens `Camera preview`, a live grayscale picture of the whole frame (footer `Camera  Enter: verify  Esc: back`): Enter verifies the frame on screen at full resolution and Esc goes back to the series; while a seed is still pending after the `Sheet check` screen, the preview opens again. `photo` reads a JPEG or PNG of the sheet from a file (up to 25 megapixels and 32 MiB). The seed series is the one exception to the plate screen's "photograph neither". The `photo` path prompt reads:

> Photo path · This photo is a copy of every seed on the sheet: anyone who has it can restore those seeds. Copies of it are on the phone or camera that took it, in that phone's cloud photo backup if it is turned on, on this drive and on any computer that copied it. After this check, delete every copy. Enter the JPEG or PNG path on this computer or a mounted USB drive. Spaces are fine. Leave blank to go back. Reading a photo can take up to a minute.

Every import whose path was given ends, whatever it found, with the line below, and the series' result screen repeats it when a photo path was given in the series, whatever that import found:

> Delete the photo now from the phone or camera that took it, from that phone's recently deleted album and cloud photo backup, from this drive and from any computer that copied it: it is a copy of every seed on the sheet.

With no camera, `camera` says:

> No accessible camera found. Connect a USB camera, or scan each seed with the scanner. A photo of the sheet is a copy of every seed on it; type photo to import one that already exists.

Each printed page begins with a line for you, the creator, then a dashed cut line, then the plate's name and its two QR codes. The line names the page and its plate, for example `Seed A · hand this page only to the holder of plate SEED A · do not copy` (a root's page: `Root 1 · hand this page only to the holder of root 1's plate · do not copy`). No page names a person. Cut along the dashed line and hand each page to its plate's holder.

After `print` writes the sheet, the screen `Hand out the printed pages` shows this text, then the print line (`Private print sheet: …`), then one row per page, for example:

> Give each page only to the holder of the plate its top line names, and mark it here when it is handed out. This series checks a seed only after its page is marked.
>
> [ ] Seed K: page 1
>
> [ ] Seed A: page 2
>
> Shred any misprint or spare copy.
>
> Type a page number to mark it handed out (again to clear the mark). Enter: back to the series.

Type a page's number when you hand it out (type it again to clear the mark); Enter goes back to the series. The series then ends with `Other choices: view, print, hand, single.`, and `hand` opens the list again. Printing again keeps the marks and opens the list again. While a page is unmarked, its seed read in the series is not checked and asks no passphrase: `Page 2 (Seed A) is not marked handed out: type hand and mark it, then scan it again.` `view`, each plate's own check and `mr-sitting verify` do not use the list. The marks end when you leave the series.

## After the sitting ends

The stop texts of `sit` are SI-STOP-A, SI-STOP-B and SI-STOP-C, and its end is SI-10 (see `mr-sitting sit` above). After every end of a session of `sit` and `practice`, one that delivered its wallet too, this line is printed:

**ST-END-19:** (stderr)

> The terminal program that showed your words can keep text it displayed, outside mr-sitting's control (the mr-sitting-stick's terminal is designed with scrollback disabled): close this terminal window now.

When a run ends while a photo is still being read, it waits 5 seconds at most for that. If the read goes on, a stop text has the sentence given under SI-10 in place of the one on the wipe, and an end with no stop text, of `restore-sheet` too, prints this line:

**ST-END-20:** (stderr)

> mr-sitting: a photo was still being read, so mr-sitting ended before it could wipe that photo from its memory: turn this computer off before you use it for anything else

## The plates file and its password

If startup cleared a stale plates folder after an interrupted session, you may see this message.

**ST-START-01:**

> a session that did not finish left its plates file: it is now wiped (overwritten, then deleted). That session cannot be resumed: run a sitting's plan again with new draws, or start a kit sitting (kit-seed) again

The sitting writes the plates file only encrypted, with a plates password it generates: a sub-row `Plates password` of `Backups`, only when a steel copy is chosen (a practice too), from 6 to 12 BIP-39 words. The file is the sealed payload the `Steel plates` step writes to the SeedHammer. It is wiped when the sitting ends. Three pages hold seeds in plaintext: the seed series' printable sheet (removed when you leave the series), the recovery sheet (SI-PHOTO) and a seed's own backup page (P on a paper copy's record screen, approval -2 route), each removed from the RAM-only folder when you press Enter or leave the series; the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x \<job\> for each of your jobs it lists before you leave this computer.

**ST-PW-01:**

> plates password. The SeedHammer cuts this sitting's seed plates on steel from a sealed payload, encrypted with this password: you type its words on the SeedHammer to open it. The password is words from the BIP-39 English list, drawn at random: you do not choose them, and you will write them down. It is not a seed passphrase and goes on no plate. mr-sitting erases the payload from the SeedHammer before the sitting ends; then destroy the paper. How many words, from 6 to 12? More words are stronger. Press Enter for 6, or type 6 to 12:

**ST-PW-02:**

> type a number from 6 to 12, or press Enter for 6

**ST-PW-03:**

> how are the \<n\> words drawn? 0 this computer's random source (selected); 1 dice, hand-checkable; 2 dice, hashed; 3 coin flips; 4 Entropia pills. Press Enter for 0, or type 1, 2, 3 or 4:

**ST-PW-04:**

> type 0, 1, 2, 3 or 4, or press Enter for 0

**ST-PW-05:**

> Entropia pills: type the \<n\> words that landed face up, one draw at a time, on as many lines as you like, then an empty line:

**ST-PW-06:**

> plates password, \<n\> words: write them down now, in this order, and keep the paper until the session ends:

**ST-PW-07:**

> check: type word \<a\> and word \<b\> of the plates password, from your paper, on one line:

**ST-PW-08:**

> those are not words \<a\> and \<b\> of the plates password: here are the words again; write them down as shown

**ST-PW-09:**

> plates password set: the sealed payload for the SeedHammer is encrypted with it

**ST-PW-10:**

> the plates password is set for this session and cannot be changed

**ST-PW-11:**

> this computer's random source failed (\<os error\>): choose another way to draw the words

## The steel plates step

In the `Backups` step, when a steel copy is chosen (SI-7c), `sit` and `practice` list two sub-rows, `Plates password` and `Steel plates`, when this computer has a RAM-only folder. They run after all paper copies (SI-7e). The plates password is drawn there (ST-PW-01 to ST-PW-11). The steel set is every item chosen on steel, in list order (the public items together when the batch is steel). The `Steel plates` row seals the steel set into payloads (at most 23 seed records and 253 bytes of titles each), and for each payload: mr-sitting writes it to the SeedHammer with `picotool load --verify` (the SeedHammer in BOOTSEL; picotool 2.0 or later found on `PATH`); you open it on the SeedHammer with the plates password and cut its plates; then you type each cut plate's ms1 string here to check it against the seed, once the payload's plates are cut. When the last payload is checked, mr-sitting erases the region with `picotool erase` and reads it back blank: the sitting cannot end before that. A failed write or readback is SI-SF.

The paper step writes no plates file: the show screen of a paper copy (ST-PL-01) makes none. If picotool cannot be used, the Start screen warns (ST-SH-20), and each write or erase says so (ST-SH-05) and asks again.

Going back to a row before `Steel plates` while the SeedHammer may hold the payload asks first (ST-SH-21, an overlay titled `Erase first`) and erases it; a plate whose seed you then change is owed again (`Steel plates` is marked `!`), and a plate already checked on steel from an unchanged seed is not cut twice. If the erase cannot be done, after one failed try you can type `leave the payload on the SeedHammer` at ST-SH-15 to go on; the SeedHammer then stays in your custody and `mr-sitting erase-sealed` erases it later (ST-SH-22). `Ctrl-Q` or the end of input while the SeedHammer may hold the payload stops the sitting with the same warning (ST-Q-02, SI-STOP-B, SI-STOP-C).

**ST-SH-01:**

> steel plates: the SeedHammer can cut \<list\> on steel from \<payloads\>. For each payload, mr-sitting writes it to the SeedHammer; you open it there with the plates password (about 80 seconds) and cut its plates (about 21 minutes each); then you type each steel plate here to check it. Last, mr-sitting erases the payload from the SeedHammer: the sitting cannot end before that.

**ST-SH-02:**

> payload \<x\> of \<y\>: connect the SeedHammer to this computer in BOOTSEL: unplug every other board from this computer, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go. Press Enter when it is connected

**ST-SH-03** (legacy route only; the approval route never prints it, because it offers no `none` here):

> cut no more steel plates in this sitting? \<list\> then keep only their paper copy: you can type their words on the SeedHammer later. (y/n)

**ST-SH-04** (legacy route only; the approval route never prints it):

> press Enter, or type none

**ST-SH-05:**

> picotool, the program that writes the SeedHammer, cannot be used: \<why\>. Install picotool 2.0 or later to write the SeedHammer from this computer

**ST-SH-06:**

> payload \<x\> of \<y\> is written to the SeedHammer and read back the same. Now unplug it from this computer, connect it to its power supply, open Sealed Payload and type the \<n\> words of the plates password; it then works for about 80 seconds. Cut the plates it offers, in this order: \<list\>. Type each plate here once all of them are cut.

**ST-SH-07:**

> the SeedHammer was not written (picotool exit \<code\>: \<last\>): check that it is the only board plugged into this computer and that it is in BOOTSEL

**ST-SH-08:**

> steel plate \<k\> of \<m\>, \<PLATE\>: once the SeedHammer has cut it, type its ms1 string from the steel (spaces and capitals do not matter), then an empty line. If it was not cut, type skip

**ST-SH-09:**

> those are words: the steel plate holds the ms1 string, not the words; type the ms1 string

**ST-SH-10:**

> \<PLATE\> on steel does not match: \<reason\>. Type it again from the steel; if it fails again, cut it again (on the SeedHammer: open the payload again and skip to it), then type it

Where the string reads as a seed and is the wrong one, \<reason\> and what follows are "this reads as a different seed. Check the plate label and the record. Type it again from the steel; ..."; a string that does not read as a seed gives "the ms1 string does not read as a seed: a character is mistyped or mis-cut. Type it again from the steel; ...".

**ST-SH-11:**

> \<PLATE\> on steel is checked: it matches

**ST-SH-12:**

> this is \<OTHER\>, not \<PLATE\>: type \<PLATE\>

**ST-SH-13:**

> leave \<PLATE\> without a steel copy from this sitting? It keeps only its paper copy; you can type its words on the SeedHammer later. (y/n)

**ST-SH-14:**

> payload \<x\> of \<y\> is done; payload \<x+1\> holds \<list\>.

**ST-SH-15:**

> erase the sealed payload from the SeedHammer now: connect it to this computer in BOOTSEL (unplug every other board, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go). Press Enter when it is connected\<escape\>

**ST-SH-16:**

> the SeedHammer's sealed payload region is erased and reads back blank: no payload of this sitting is left on it

**ST-SH-17:**

> the SeedHammer was not erased (\<why\>): check that it is the only board plugged into this computer and that it is in BOOTSEL

**ST-SH-18:**

> the SeedHammer's sealed payload region did not read back blank (\<b\> of 65536 bytes are not erased): erase it again

**ST-SH-19:**

> steel plates: \<done\>

In `practice`, where the emulator file was not erased at this step, the line says "the emulator file was not erased at this step. mr-sitting will try to wipe it when practice ends".

**ST-SH-20:**

> warning: picotool, the program that writes the SeedHammer, cannot be used: \<why\>. The steel plates step after the wallet check needs it: install picotool 2.0 or later before then, or make the steel plates by typing their words on the SeedHammer

**ST-SH-21:**

> go back to \<row\>? First mr-sitting erases this sitting's sealed payload from \<device\>, which may still hold it: \<how\>. A plate already cut on steel from a seed you then change must be cut again. Erase it and go back?

**ST-SH-22:**

> the SeedHammer was not erased and may still hold this sitting's sealed payload; mr-sitting goes on without erasing it. Keep the SeedHammer in your custody: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed until it says the region reads back blank. If the SeedHammer is already out of your custody, your seeds stand while the plates password paper is in your custody: destroy it when this sitting ends. If that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it. Your paper plates and the steel plates checked here stay good while the plates password paper is in your custody.

**ST-HARD-01:** (stderr, once for each memory protection that could not be applied: turn core dumps off, mark this process undumpable, lock its memory in RAM; `<what>` names the step, `<risk>` its consequence)

> warning: could not \<what\> (\<os error\>): \<risk\>. For real funds, use the mr-sitting-stick on an offline computer.

**ST-HARD-14:** (stderr, after a refused or unanswered ST-HARD-12; exit 130 for a refusal)

> mr-sitting: stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given

**ST-HARD-15:** (stderr, `root` and `child` only, after a refused or unanswered ST-HARD-13; exit 130 for a refusal, 2 at the end of input)

> mr: stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given

**ST-HARD-06:** (test networks only, in best-effort mode, once, when mr-sitting's memory had to be unlocked to go on; in the full-screen view a line of the current screen)

> warning: mr-sitting's memory is no longer locked in RAM (\<os error\>): from now on this computer can write the seeds in mr-sitting's memory to its disk (swap). You chose best-effort, so mr-sitting goes on

**ST-HARD-07:** (stderr, `sit` and `practice`, without --best-effort-memory, when the sitting needs more memory than the limit; the wipe report follows; exit 32. It is also printed when memory runs out past the reserve, above the emergency report (SI-STOP-A, SI-STOP-B or SI-STOP-C in their form for a stop before the wipe). \<next\> is the second sentence below while the hand-back is not yet written, and nothing once it is)

> mr-sitting: stopped: this sitting needs more memory than can be locked in RAM (\<os error\>), and mr-sitting does not go on unlocked. It now wipes your secrets with its memory still locked; the lines below say what was wiped.\<next\>
>
> To go on, run the plan again with a higher memory lock limit (ulimit -l), or with --best-effort-memory.

**ST-HARD-09:** (stderr; exit 130 after `quit` at ST-HARD-05, 2 at the end of input there, 32 when the input is not a terminal and --best-effort-memory is absent, on every network)

> mr-sitting: stopped before any secret was read: its memory could not be locked in RAM (\<os error\>). To go on without the lock, run it again with --best-effort-memory; for real funds, run mr-sitting from the mr-sitting-stick on an offline computer.

**ST-HARD-11:** (stderr, `verify`, `root`, `child`, `restore-sheet` and `kit-seed`, without --best-effort-memory, when the run needs more memory than the limit, and `restore-sheet --photo` when the picture cannot be decoded in locked memory; nothing else is printed, except ST-END-20 when `restore-sheet` was still reading a photo; exit 32)

> mr-sitting: stopped: this run needs more memory than can be locked in RAM (\<os error\>), and mr-sitting does not go on unlocked. To go on, run it again with a higher memory lock limit (ulimit -l), or with --best-effort-memory.

**ST-HARD-16:** (without --best-effort-memory, a `photo` or `camera` read of the seed series whose decode needs more memory than can be locked; the read is refused, the sitting goes on at the same prompt)

> This sheet picture cannot be read here: decoding it needs more memory than mr-sitting can keep locked in RAM (\<os error\>), and mr-sitting does not go on unlocked. Enter each seed another way instead.

**ST-HARD-17:** (without --best-effort-memory, a `photo` or `camera` read in the read-back of the creator recovery sheet or of a holder kit, or Ctrl-O in the scan of `restore-sheet --scan` or of the creator sheet, whose decode needs more memory than can be locked; that read is refused, the run goes on at the same prompt)

> This sheet picture cannot be read here: decoding it needs more memory than mr-sitting can keep locked in RAM (\<os error\>), and mr-sitting does not go on unlocked. Use the scanner or type the records instead.

**ST-HARD-18:** (without --best-effort-memory, on the approval route, when the photo check's probe is refused before SI-PHOTO's question; no question and no page, and the TUI waits for Enter)

> The recovery sheet is not offered on this computer: checking it needs more memory than mr-sitting can keep locked in RAM (\<os error\>). Every backup is already read back.

After a D28 skip that sentence is "Every backup is already read back, except the printed public items whose read-back you skipped."

**ST-HARD-03:**

> warning: the plates file could not be written (\<os error\>): the SeedHammer was not written

In `practice` the line ends "the emulator file was not written".

ST-Q-02, SI-Q-B, SI-Q-C, SI-STOP-A, SI-STOP-B and SI-STOP-C (also in their form for a stop before the wipe) end with the text below while the SeedHammer may hold the payload; otherwise they add nothing, and in `practice` they never add it. ST-Q-02 adds it after its last sentence, as shown. Each SI-STOP text adds it at its end, beginning `; the SeedHammer may still hold` (a semicolon and a lower-case `the` in place of the space and the capital `The`) and without the final full stop.

> The SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it.

**ST-PL-01:**

> make backup "\<TITLE\>" now: write these words and the ms1 string on paper under the title "\<TITLE\>". Press Enter when the backup is done

## Exit codes

`mr-sitting` uses the constellation codes of
[Appendix J](#appendix-j-exit-codes) (errata E105), and its `--help`
ends with their legend. The ST- codes named are those of the sitting
text above.

| Code | Meaning |
|---|---|
| 0 | `sit`: the session ended at SI-10. `verify`: exactly one block matched in full. `root`, `child`: as `mr root`, `mr child`. `kit-write`, `kit-wipe`, `erase-sealed`: the SeedHammer was written or erased and read back as the command says (ST-KIT-06, ST-KIT-08, ST-KIT-10). `kit-view`: the viewer was closed. `kit-seed`: the check file was written and its code typed back. `--sitting-format`: its line was printed. |
| 1 | A check said no: `verify` mismatch (ST-V-04, ST-V-05, ST-V-06); `verify` given a hand-back that does not cover its plan (ST-V-10); `verify` given a hand-back whose phone wallet block disagrees with a matching plate or the plan (ST-V-11); a well-formed hand-back that belongs to another plan. |
| 2 | An input is invalid: a brought seed's letter that is taken (RF-M5), a malformed plan, hand-back or kit file (ST-PLAN-…, ST-FILE-…, ST-KIT-02 to ST-KIT-04, ST-KIT-13, ST-KIT-16, ST-QV-07 to ST-QV-10), a refused input value. Also the end of input at a prompt, which can come mid-session, after secrets were read (they are wiped first), and the end of input at the mainnet questions (ST-NET-06) or the memory-risk questions (ST-HARD-12, ST-HARD-13), or at the memory-lock question (ST-HARD-05 with ST-HARD-09). `kit-seed`: a kit request whose lines or version are refused, and the end of the input. |
| 8 | Refused under a rule an override or a different destination would waive: a refused approval (RF-M1, RF-M2, RF-M3), an approval that `sit` tried and could not make into a wallet, a brought-seed refusal that ends the session (RF-M6), an output file that exists (RF-M12; `practice --dir` included); `kit-seed` with a check file path that is taken, or without a terminal; a passphrase that holds only spaces, tabs or a byte-order mark, read by `verify`, `kit-seed` or `restore-sheet`. |
| 32 | Something needed from the system failed: another session holds the lock (ST-START-02), an unreadable plan, hand-back or kit-view file (ST-KIT-01 for the kit), a missing `--dir`, no RAM-only folder (ST-KIT-05), `kit-view` without a terminal (ST-KIT-15), picotool not usable (ST-KIT-09), a failed picotool `load` or erase (ST-KIT-07, ST-KIT-11, ST-KIT-12); memory that cannot be locked: input not from a terminal without --best-effort-memory (ST-HARD-09), the mr-sitting-stick's lock (ST-HARD-08), or a run that needs more locked memory than the limit (ST-HARD-07 in `sit` and `practice`, ST-HARD-11 in `verify`, `root`, `child`, `restore-sheet` and `kit-seed`), or memory that runs out past the reserve or after the unlock in a best-effort session (the emergency stop). A wipe that fails during a stop adds 32 to the code (a code of 64 or more becomes 32); one that fails in a sitting that delivered its wallet gives 32. A write to stdout that fails (a full disk, a closed stdout) prints `mr-sitting: cannot write the output: <error>` and adds 32. For `kit-seed` also: a kit request that cannot be read, and a check file folder that does not exist. |
| 64 | The command line alone is wrong (clap errors, `--sitting-format` given with any other argument and no `-h`, `--help`, `-V` or `--version` before it, a bad setting, an unknown practice case or glossary term); nothing ran. |
| 130 | The operator stopped it by typing: Ctrl-C, or Ctrl-Q then `y`, in the full-screen view, or `stop` in `sit` (SI-STOP-A, SI-STOP-B, SI-STOP-C; RF-M9) and `quit` in `verify` (ST-V-09); any answer but `yes` to the mainnet questions (ST-NET-06); and any answer but the phrase to the memory-risk questions (ST-HARD-12 with ST-HARD-14, ST-HARD-13, with ST-HARD-15 in `root` and `child`), or `quit` at the memory-lock question (ST-HARD-05 with ST-HARD-09); `stop` at a `kit-seed` prompt that is not a passphrase prompt. |
| 128+N | A signal N that ends a program by default (SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2, SIGALRM, SIGVTALRM, SIGPROF, SIGXCPU, SIGXFSZ, SIGIO, SIGPWR, SIGSTKFLT, a real-time signal) during a session, or during `verify`, `root`, `child`, `restore-sheet` or `kit-seed` (`verify` prints ST-V-09 first; `root`, `child` and `restore-sheet` print no result) (ST-KIT-14 among them, and a signal at the mainnet questions, ST-NET-02 to ST-NET-05, which ends the run by the signal after SI-STOP-A, never ST-NET-06) (a signal at ST-HARD-05 prints ST-HARD-09, and no SI-STOP-A): `mr-sitting` wipes, then raises the signal again, so the shell reports 128+N. |
