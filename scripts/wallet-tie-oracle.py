#!/usr/bin/env python3
"""A second program for what `mnemonic` says of key cards and the wallet they name.

Written from SPEC_mk1_optional_wallet_tie v0.4 alone (3.2 the tie, 3.3 the card, 4.2, 5.1 to 5.5),
without the toolkit's, md's or mk's code. The tie, the scripts, the card strings and the random
sets are those of `wallet-tie-oracle-md.py` beside it, a byte copy of descriptor-mnemonic's
scripts/wallet-tie-oracle.py. Test-network keys only, all from phrases made of fixed public text.

  wallet-tie-oracle.py sets MD SEED N    N random sets with the output they must give, the fixture
                                         sets.txt of the test wallet_tie_random_sets
  wallet-tie-oracle.py run MNEMONIC MD SEED N [BITCOIN-CLI ARGS...]
                                         runs `mnemonic` on N random sets, compares and counts; the
                                         tie and the first two addresses of every restored wallet
                                         also against MD, and 1000 at most against Bitcoin Core

MD is the `md` that writes the policy cards.
"""
import collections, hashlib, importlib.util, itertools, json, os, random, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
spec_ = importlib.util.spec_from_file_location("oracle_md", os.path.join(HERE, "wallet-tie-oracle-md.py"))
O = importlib.util.module_from_spec(spec_); spec_.loader.exec_module(O)

# ---- the random people have BIP-39 phrases, so that `restore --from` can hold one of them
WORDS = re.findall(r'"([a-z]+)"', open(os.path.join(HERE, "../vendor/bip39/src/language/english.rs")).read())
assert len(WORDS) == 2048 and WORDS[0] == "abandon"


def phrase(i):
    e = O.sha(b"mnemonic tie oracle, signet only, %d" % i)[:16]
    bits = int.from_bytes(e, "big") << 4 | O.sha(e)[0] >> 4
    return " ".join(WORDS[bits >> 11 * j & 2047] for j in reversed(range(12)))


for i in range(O.MASTERS): O.PHRASES[i] = phrase(i)
master = lambda name: int(name.split(":")[0])

V3 = "warning: no key card names its wallet, so nothing shows that these keys belong together. Compare the first two addresses with ones you know before you trust it."
# No run here has a passphrase, and every policy card states its paths: no account is in doubt.
V2_CAUSES = "Either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card or --cosigner key is from another wallet"
V2_END = V2_CAUSES + ". Keep the cards. If you know that these keys belong together, add --accept-tie-mismatch, and compare the first two addresses before you trust it."
V2_PLACED = V2_CAUSES + ", or --cosigner @N= puts a card in the wrong place: leave every @N= out, and restore takes the order that a key card names, if there is one. Keep the cards. If you know that these keys belong together and that each card is in its place, add --accept-tie-mismatch, and compare the first two addresses before you trust it."
V2_ORDERS = V2_CAUSES + ", or a card is in the wrong place. Keep the cards. If you know which place each card has, say it with --cosigner @N=; if the wallet they then make is still named by no card, --accept-tie-mismatch goes with it. Compare the first two addresses before you trust it."
NO_TARGET = "error: supply a recorded --expect-wallet-id, a --search-address, or explicit --cosigner @N= assignments~"
WITHOUT = {True: "warning: explicit --cosigner @N= mode builds the wallet from the ASSERTED~", False: "warning: restore builds the wallet from the keys given WITHOUT verifying~"}

# how: restore, restore of a policy card with its keys, verify-bundle, bundle
# cards: (card, place or None); own: the seed's person; target: an address or None; want: one of `wallets`
# hard (bundle only): the keys with a hardened step after them, and which step that is
Set = collections.namedtuple("Set", "how shape places cards own accept target plan keys wallets hard", defaults=[{}])
NO_CARDS = "error: no cards made: this wallet has a hardened step after a key (as in /*h), so its addresses cannot be worked out from the public keys that cards hold, and nobody could compare one. Keep its seeds and its descriptor text; to use cards, make a wallet whose keys end in /<0;1>/*"


# ---- 5.5: what restore must say
def beside(cards, T):
    return ([f"note: key card {c.name} names no wallet; its key is one of this wallet's" for c in cards if not c.ties] +
            [f"warning: key card {c.name} names another wallet ({', '.join(c.ties)}), not the one that these keys make. That is right only if its key is also used in wallet {T}. Compare the first two addresses with ones you know before you trust it." for c in cards if c.ties and T not in c.ties])


def second(p):
    """5.2 T1: a text that asks for the first two addresses comes with both; the first is on stdout"""
    return f"note: address 1 (chain 0, index 1) is {O.first(p, 1)} — compare against your wallet software before trusting."


def asks_for_two(lines): return any(x.startswith("warning: ") and ("first two addresses" in x or "compare a second one" in x) for x in lines or [])


def judged(p, cards, placed, accept, target):
    """V1 to V3 on one wallet"""
    kind, code, lines, wallet = verdict(p, cards, placed, accept, target)
    if wallet and asks_for_two(lines):
        after = lines[-1:] if lines[-1] == WITHOUT[placed] else []
        lines = lines[:len(lines) - len(after)] + [second(p)] + after
    return kind, code, lines, wallet


def verdict(p, cards, placed, accept, target):
    T = O.tie(p); say = [c for c in cards if T in c.ties]
    if not any(c.ties for c in cards):
        return ("target, no card tied", 0, [], p) if target else ("V3", 0, [V3, WITHOUT[placed]], p)
    if say:
        lines = [f"note: the keys make wallet {T}, and {len(say)} of {len(cards)} key cards name it: {', '.join(c.name for c in say)}"] + beside(cards, T)
        doubt = any(c.ties and T not in c.ties for c in cards)
        return ("V1, a card of another wallet" if doubt else "V1"), 0, lines + [WITHOUT[placed]] * (doubt and not target), p
    facts = f"the keys make wallet {T}, and no key card names it: {'; '.join(c.names for c in cards)}. "
    if target: return "V2, the target holds", 0, ["warning: " + facts + "Accepted, because this wallet has the address given with --search-address. Another wallet of these keys can share that address: compare a second one with one you know before you trust it."], p
    if accept: return "V2 accepted", 0, ["warning: " + facts + "Accepted by --accept-tie-mismatch. Compare the first two addresses with ones you know before you trust it.", WITHOUT[placed]], p
    return "V2", 1, ["error: " + facts + (V2_PLACED if placed else V2_END)], None


def fits(place, key, fp): return O.path_of(key) == place[1] and place[0] in (None, fp)


def trunk_of(p):
    """sorted keys whose order does not matter, all with one use-site path: (True, trunk place or None)"""
    alts = {k[2] for k in places_of(p)}
    leaf = p[1] if p[0] in ("wsh", "sh", "sh(wsh") else p[2] if p[0] == "tr" else None
    if len(alts) > 1 or not leaf or not str(leaf[0]).startswith("sorted"): return False
    return True


def places_of(p):
    if isinstance(p, tuple) and p and p[0] == "@": return [p]
    return [k for x in p for k in places_of(x)] if isinstance(p, tuple) else []


def restore(s):
    """kind, exit, lines, the wallet or None. A line that ends in ~ is the start of one that is as before."""
    cards = O.number([c for c, _ in s.cards]); n, m = len(s.places), len(cards); placed = any(at is not None for _, at in s.cards)
    mine = {path: O.key(s.own, path) for path in sorted({p for _, p in s.places})}
    pairs = list(itertools.combinations(cards, 2)); refused = lambda kind, *x: (kind, 2, list(x) or ["error: ~"], None)
    pair = next(((a.name, b.name) for a, b in pairs if a.ties and b.ties and not set(a.ties) & set(b.ties)), None)
    apart = [f"note: key cards {pair[0]} and {pair[1]} name different wallets"] if pair else []   # N1
    if any(c.fp is None for c in cards) and any(fp for fp, _ in s.places): return None   # what such a card fits is not decided here
    no_key = {fp for fp, _ in s.places if fp} - {c.fp or O.FP[c.key] for c in cards} - {O.FP[k] for k in mine.values()}
    stranger = "a stated fingerprint that no key has", None, ["error: ~"], None
    if no_key and not placed: return stranger
    if placed:
        at = {i: c for c, i in s.cards}; left = [i for i in range(n) if i not in at]
        # A card that states another path than its place is refused as it is read. After that a place without a key
        # comes first (5.4), and only then is a card's fingerprint compared with its place.
        if any(O.path_of(c.key) != s.places[i][1] for i, c in at.items()): return "a card that does not fit its place", None, ["error: ~"], None
        if len(left) > 1: return "places not filled", None, apart + ["error: ~"], None
        if any(not fits(s.places[i], c.key, c.fp or O.FP[c.key]) for i, c in at.items()): return "a card that does not fit its place", None, ["error: ~"], None
        if len(left) != 1 or len(at) != m: return "places not filled", None, ["error: ~"], None
        if no_key: return stranger
        own = mine[s.places[left[0]][1]]
        if not fits(s.places[left[0]], own, O.FP[own]): return "a card that does not fit its place", None, ["error: ~"], None
        keys = [own if i == left[0] else at[i].key for i in range(n)]
        if len(set(keys)) < n: return refused("one key twice")
        return judged(O.seat(s.shape, keys), cards, True, s.accept, None)
    if m > n - 1 and not s.target:                                             # X1 to X3
        if any(c.key in mine.values() for c in cards): return refused("X1, a card of the seed's key", "error: key card ~")
        for a, b in pairs:
            if a.fp and (a.fp, a.path) == (b.fp, b.path) and a.key != b.key: return refused("impossible pair")
        for a, b in pairs:
            if a.key == b.key and (set(a.ties) & set(b.ties) or not a.ties + b.ties): return refused("X1, one key twice", "error: cards ~")
        given = [c for c, _ in s.cards]; by = [f"{t}: " + ", ".join(c.name for c in given if t in c.ties) for t in sorted({t for c in cards for t in c.ties})]
        free = [c.name for c in given if not c.ties]; p = n - 1; some = f"{p} card" + "s" * (p > 1)
        end = (f"Give the cards of one wallet. A wallet made after its cards were cut can need cards from another group: if a group has fewer than {some}, try it with cards of the others." if by else
               f"None names its wallet, so restore cannot tell which belong together. If you know an address of the wallet, give each key card once and add --search-cosigner-subset and --search-address. Without one, try {some} at a time, each with its place (--cosigner @N=), and compare the first two addresses with ones you know.")
        return refused("X1" if by else "X3", f"error: {m} key cards for {p} place{'s' * (p > 1)}. By the wallet they name: {'; '.join(by + (['none: ' + ', '.join(free)] if free else []))}. {end}")
    if m > n - 1: return "too many keys for a target", None, ["error: ~"], None
    if m + len(mine) < n:
        return ("N1" if pair else "a key is missing"), None, apart + ["error: ~"], None
    if len({c.key for c in cards} | set(mine.values())) < m + len(mine): return "one key twice", None, ["error: ~"], None
    # every way to fill the places: each card once, the seed's keys in the others
    orders = []
    pool = [(c.key, c.fp or O.FP[c.key], True) for c in cards] + [(k, O.FP[k], False) for k in mine.values()]

    def go(i, now, used):
        if len(orders) > 5000: return
        if i == n:
            if sum(pool[j][2] for j in now) == m: orders.append([pool[j][0] for j in now])
            return
        for j, (k, fp, _) in enumerate(pool):
            if j not in used and fits(s.places[i], k, fp): go(i + 1, now + [j], used | {j})
    go(0, [], frozenset())
    if len(orders) > 5000: return None
    if not orders: return "a card fits no place", None, None, None
    seated = {}
    for o in orders: p = O.seat(s.shape, o); seated.setdefault((O.form(p), O.tie(p)), p)
    wallets = {}
    for p in seated.values(): wallets.setdefault(O.tie(p), p)
    if s.target:
        hit = [p for p in seated.values() if O.first(p, 0) == s.target]
        if not hit: return "no wallet has the address", 1, ["error: ~"], None
        if len(hit) > 1 or (len(orders) > 1 and not trunk_of(s.shape)and sum(O.first(O.seat(s.shape, o), 0) == s.target for o in orders) > 1): return None
        return judged(hit[0], cards, False, s.accept, s.target)
    if not any(c.ties for c in cards): return refused("V3, no places given", V3, NO_TARGET)
    wide = "over 720 orders"
    if not trunk_of(s.shape) and len(orders) > 720: return refused(wide, NO_TARGET)
    hits = [p for t, p in wallets.items() if any(t in c.ties for c in cards)]
    if len(hits) == 1 or len(wallets) == 1:
        kind, *rest = judged((hits or list(wallets.values()))[0], cards, False, s.accept, None)
        return ("by the tie of one order, " if len(wallets) > 1 else "") + kind, *rest
    if hits or s.accept: return refused("orders, not decided", NO_TARGET)
    m = "~" if trunk_of(s.shape) else len(orders)
    return "V2 several orders", 1, [f"error: in none of the {m} orders in which they fit do the keys make a wallet that a key card names: {'; '.join(c.names for c in cards)}. {V2_ORDERS}"], None


def keyed(s):
    """V7: the policy card holds the keys, and they decide"""
    cards = O.number([c for c, _ in s.cards]); T = O.tie(s.wallets[0])
    if any(c.key not in s.keys for c in cards): return "V7, another key", None, ["error: ~"], None
    if len({c.key for c in cards}) < len(cards): return "V7, one key twice", None, None, None
    if not any(c.ties for c in cards): return "V7, no card tied", 0, beside(cards, ""), s.wallets[0]
    lines = beside(cards, T) or [f"note: the md1 card makes wallet {T}, and {len(cards)} of {len(cards)} key cards name it: {', '.join(c.name for c in cards)}"]
    return "V7", 0, lines + [second(s.wallets[0])] * asks_for_two(lines), s.wallets[0]


def verify(s):
    """the rows mk1_wallet_tie: what each card says, and the last word"""
    T = O.tie(s.wallets[0]); cards = [c for c, _ in s.cards]; named = any(T in c.ties for c in cards)
    if sorted(c.key for c in cards) != sorted(s.keys): return "verify: not the wallet's keys", None, ["not ok"], None
    rows, bad = [], False
    for c in cards:
        t = ", ".join(c.ties)
        if not c.ties: rows.append("not checked: the card names no wallet")
        elif T in c.ties: rows.append(f"ok the card names this wallet ({T})")
        elif named: rows.append(f"ok the card names {t}; another card names this wallet ({T}). That is right only if its key is also used in {T}")
        else: rows.append(f"fail the card names {t}; this wallet is {T}"); bad = True
    if any(c.fp is None for c in cards): return "verify: a card without a fingerprint", 1, sorted(rows) + ["result: mismatch"], None  # as before: its row says that
    k = sum(not c.ties for c in cards)
    cards_ = "1 key card: it names no wallet" if k == 1 else f"{k} key cards: they name no wallet"
    end = "mismatch" if bad else f"ok (wallet tie not compared for {cards_})" if k else "ok"
    return ("verify: a tie of another wallet" if bad else "verify: ok, not compared" if k else "verify: ok"), int(bad), sorted(rows) + ["result: " + end], None


def bundle(s):
    """4.2: the key cards themselves, each with the tie, or with none (`accept` stands for --untied)"""
    p = s.wallets[0]
    if s.hard: return f"bundle{' --untied' * s.accept}: a hardened step after {'every key' if len(s.hard) == len(s.keys) else 'some keys'}", 2, [NO_CARDS], None  # B4
    return ("bundle --untied" if s.accept else "bundle"), 0, [" ".join(O.Card(k, [] if s.accept else [O.tie(p)]).strings) for k in s.keys], None


JUDGE = {"restore": restore, "keyed": keyed, "verify": verify, "bundle": bundle}


# ---- random sets
def unread(p):
    """shapes that a policy card without keys, or restore, does not take today, with ties or without"""
    alts = {k[2] for k in places_of(p)}
    return p[0] == "tr" and (len(alts) > 1 or (bool(p[2]) and p[2][0] == "{}" and "sortedmulti_a" in str(p)))


def one_set(r):
    while True:
        how = r.choices(["restore", "keyed", "verify", "bundle"], [76, 8, 10, 6])[0]
        n = r.choices([2, 3, 4, 5, 6, 7], [22, 34, 20, 12, 7, 5])[0]
        b = O.one_set(r, n=n, PATHS=O.PATHS[:1] if r.random() < .4 else O.PATHS)
        if unread(b.shape): continue
        W = list(b.keys); W2 = [k[0] for k in O.keys_of(b.wallets[1])]; own_at = r.randrange(n); own = master(W[own_at]); cards = list(b.cards)
        target = None
        if how == "restore":
            # the seed holds one key: its card is not given, nor the card that wallet two has in its place, mostly
            order = [k for k in seats(b.wallets[1], b.shape)]
            cards = [c for c in cards if c.key != W[own_at] or r.random() < .02]
            if r.random() < .85: cards = [c for c in cards if c.key != order[own_at] or c.key in W]
            if r.random() < .22: target = O.first(b.wallets[0 if r.random() < .7 else 1], 0)
        if not cards and how != "bundle": continue
        at = [None] * len(cards)
        if how == "keyed" or how == "restore" and not target and r.random() < .35:
            two = [k for k in seats(b.wallets[1], b.shape)]
            at = [W.index(c.key) if c.key in W else two.index(c.key) if c.key in two else None for c in cards]
            if None in at or len(set(at)) < len(at): at = [None] * len(cards)
            elif how == "restore" and r.random() < .15 and len(at) > 1: at[0], at[1] = at[1], at[0]
            if how == "keyed" and None in at: continue
        s = Set(how, b.shape, b.places, list(zip(cards, at)), own, b.accept if how != "bundle" else r.random() < .3, target, b.plan, W, b.wallets, hardened(W) if how == "bundle" else {})
        if JUDGE[how](s) is None: continue                                     # a set that this program cannot judge
        return s


def hardened(keys):
    """for half of the bundles, some keys or all with a hardened step after them (`r` is not asked: the other sets stay)"""
    r = random.Random(" ".join(keys))
    if r.random() < .5: return {}
    return {k: r.choice(["*h", "*'", "alt"]) for k in r.sample(keys, r.choice([1, len(keys)]))}


def seats(wallet, shape):
    """the keys of a wallet in the order of the places"""
    out = {}

    def go(p, q):
        if isinstance(p, tuple) and p and p[0] == "@": out[p[1]] = q[0]
        elif isinstance(p, tuple):
            for x, y in zip(p, q): go(x, y)
    go(shape, wallet)
    return [out[i] for i in range(len(out))]


def policy(s, md, keys):
    """the policy card that md makes: a template with the fingerprints that it states, or all keys"""
    at = lambda k: f"@{k[1]}/{s.places[k[1]][1]}" + ("/<%s>" % ";".join(map(str, k[2])) if k[2] else "") + "/*"
    a = [md, "encode", O.text(s.shape, at), "--network", "signet"]
    for i, (fp, _) in enumerate(s.places):
        if keys: a += ["--key", f"@{i}={O.tpub(keys[i])}", "--fingerprint", f"@{i}={O.FP[keys[i]].hex()}"]
        elif fp: a += ["--fingerprint", f"@{i}={fp.hex()}"]
    o = subprocess.run(a, capture_output=True, text=True); assert o.returncode == 0, (a, o.stderr)
    return o.stdout.split()


def key_text(s, k):
    hard = s.hard.get(k[0]); h = "h" if hard == "alt" and k[1] else ""           # a key without a multipath gets /*h instead
    last = hard if hard and hard != "alt" else "*h" if hard and not h else "*"
    return f"[{O.FP[k[0]].hex()}/{O.path_of(k[0])}]{O.tpub(k[0])}" + ("/<%s>" % ";".join(f"{x}{h}" for x in k[1]) if k[1] else "") + "/" + last


def descriptor(s): return O.text(s.wallets[0], lambda k: key_text(s, k))


def arguments(s, md):
    if s.how == "bundle": return ["bundle", "--network", "signet", "--json", "--no-engraving-card", "--descriptor", descriptor(s)] + ["--untied"] * s.accept
    if s.how == "verify": a = ["verify-bundle", "--network", "signet", "--descriptor", descriptor(s)]
    else: a = ["restore", "--network", "signet", "--json"] + ["--count", "2"] * (not asks_for_two(JUDGE[s.how](s)[2]))
    if s.how == "restore": a += ["--from", "phrase=" + O.PHRASES[s.own]] + ["--accept-tie-mismatch"] * s.accept
    for x in policy(s, md, None if s.how == "restore" else s.keys): a += ["--md1", x]
    flag = "--mk1" if s.how == "verify" else "--cosigner"
    for c, at in s.cards:
        for x in c.strings: a += [flag, (f"@{at}=" if at is not None else "") + x]
    return a + (["--search-address", s.target] if s.target else [])


SAID = re.compile(r"note: the (?:keys make|md1 card makes) wallet|note: key cards? |note: address |warning: key card |warning: no key card |warning: the keys make |warning: explicit |warning: restore builds |error: ")


def got(s, o):
    """what the run said, in the form of the judges above"""
    if s.how == "bundle" and o.returncode: return ["stdout"] * bool(o.stdout) + o.stderr.splitlines()
    if s.how == "bundle": return [" ".join(c) for c in json.loads(o.stdout)["mk1"]]
    if s.how == "verify":
        rows = [re.sub(r"^mk1_wallet_tie(\[\d+\])?: ", "", x) for x in o.stdout.splitlines() if x.startswith("mk1_wallet_tie")]
        return sorted(rows) + [x for x in o.stdout.splitlines() if x.startswith("result: ")]
    return [x for x in o.stderr.splitlines() if SAID.match(x)]


def same(have, want):
    if want is None: return True
    if want == ["not ok"]: return not any(x.startswith("result: ok") for x in have)
    return len(have) == len(want) and all(re.fullmatch(".*".join(map(re.escape, w.split("~"))), h) for h, w in zip(have, want))


def addresses(s, o):
    if s.how in ("bundle", "verify") or o.returncode: return None
    noted = re.findall(r"^note: address \d+ \(chain 0, index \d+\) is (\w+) ", o.stderr, re.M)
    return [a if isinstance(a, str) else a["address"] for a in json.loads(o.stdout)["wallets"][0]["first_addresses"]] + noted


def show(s, name, md):
    kind, code, lines, p = JUDGE[s.how](s)
    out = [f"set {name}: {s.how}; {s.plan}; {kind}"] + ["arg " + a for a in arguments(s, md)]
    out += [f"exit {'refused' if code is None else code}"] + (["any"] if lines is None else ["line " + x for x in lines])
    return "\n".join(out + (["address " + O.first(p, i) for i in ((0,) if asks_for_two(lines) else (0, 1))] if p else [])) + "\n"


def run(mnemonic, md, seed, n, core):
    r = random.Random(seed); all_sets = [one_set(r) for _ in range(n)]

    def check(s):
        kind, code, want, p = JUDGE[s.how](s); a = arguments(s, md)
        o = subprocess.run([mnemonic, "--allow-argv-secret", *a], capture_output=True, text=True); have = got(s, o); where = addresses(s, o)
        ok = (o.returncode in (1, 2, 3, 4) if code is None else o.returncode == code) and same(have, want) and where == ([O.first(p, 0), O.first(p, 1)] if p else None)
        if not ok: return s, kind, None, "\n".join([show(s, "that differs", md), f"GOT {o.returncode} {where}"] + have + (o.stderr.splitlines()[-6:]))
        if p:                                                                  # the tie and the addresses, by the md of the pin
            q = policy(s._replace(places=[(None, O.path_of(k)) for k in seats(p, s.shape)]), md, seats(p, s.shape))
            j = json.loads(subprocess.run([md, "inspect", "--json", *q], capture_output=True, text=True, check=True).stdout)
            x = subprocess.run([md, "address", "--network", "signet", "--count", "2", *q], capture_output=True, text=True, check=True).stdout.split()
            assert j["wallet_tie"] == O.tie(p) and x == where, (show(s, "that md sees otherwise", md), j["wallet_tie"], x)
        return s, kind, p, have
    with ThreadPoolExecutor(os.cpu_count() // 2) as x: done = list(x.map(check, all_sets))
    bad = [d for d in done if isinstance(d[3], str)]
    for d in bad[:6]: print(d[3], "\n")
    if bad: print("DIFFERENT", len(bad), collections.Counter(f"{d[0].how}: {d[1]}" for d in bad)); sys.exit(1)
    count = collections.Counter(f"{s.how}: {kind}" for s, kind, *_ in done); foreign = collections.Counter(); wallets = {}
    for s, kind, p, have in done:
        right = set(s.keys); strange = [c for c, _ in s.cards if c.key not in right]
        if p: wallets.setdefault(p)
        # Above all: a card of another wallet than the holder's is never taken in silence.
        if s.how == "restore" and strange:
            if not p: foreign["restore refused"] += 1; continue
            warned = any(x.startswith("warning: ") for x in have); T = O.tie(p)
            whole = any(T in c.ties for c, _ in s.cards) and all(T in c.ties or not c.ties for c, _ in s.cards)
            assert warned or whole or s.target, show(s, "taken in silence", md)
            foreign["restored with a warning" if warned else "restored: it has the address asked for" if s.target else "restored: every card that names a wallet names the one that is made"] += 1
        if s.how in ("keyed", "verify") and strange:
            assert not p and not any(x.startswith("result: ok") for x in have), show(s, "taken in silence", md); foreign[f"{s.how}: refused or failed"] += 1
    print(f"{len(done)} sets (seed {seed}): exit, lines and addresses equal")
    print("places", dict(sorted(collections.Counter(len(s.places) for s in all_sets).items())), "| cards", dict(sorted(collections.Counter(len(s.cards) for s in all_sets).items())))
    print("kinds", json.dumps(dict(count.most_common()), indent=1)); print("plans", dict(collections.Counter(s.plan for s in all_sets).most_common()))
    print("sets with a card whose key is not the holder's wallet's:", dict(foreign)); print("wallets restored, tie and first two addresses equal in md:", len(wallets))
    if core:
        rpc = lambda *a: subprocess.run([*core, *a], capture_output=True, text=True, check=True).stdout.strip()

        def ask(p):
            at = lambda k: O.tpub(k[0]) + (f"/{k[1][0]}" if k[1] else "") + "/*"
            d = O.text(p, at); sum_ = re.search(r'"checksum": "(\w+)"', rpc("getdescriptorinfo", d))[1]
            return re.findall(r'"(\w+)"', rpc("deriveaddresses", f"{d}#{sum_}", "[0,1]")) == [O.first(p, i, "bcrt") for i in (0, 1)]
        some = list(wallets)[:1000]
        with ThreadPoolExecutor(4) as x: right = sum(x.map(ask, some))
        assert right == len(some); print(f"Bitcoin Core: {rpc('--version').splitlines()[0]}, the first two addresses of {right} restored wallets equal")
        hard = [s for s in all_sets if s.hard][:200]
        for s in hard:                                                         # the reason of B4: from public keys there is no address
            keys = []; O.text(s.wallets[0], lambda k: keys.append(k) or "")    # one key at a time: Core takes two such keys in one wsh for one key twice
            for k in [k for k in keys if k[0] in s.hard]:
                d = f"wpkh({key_text(s, k)})"; sum_ = re.search(r'"checksum": "(\w+)"', rpc("getdescriptorinfo", d))[1]
                o = subprocess.run([*core, "deriveaddresses", f"{d}#{sum_}", "[0,1]"], capture_output=True, text=True)
                assert o.returncode and "without private keys" in o.stderr, (d, o)
        print(f"Bitcoin Core derives no key of the {len(hard)} wallets with a hardened step after a key, where that step is")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["sets"] and len(a) == 4:
        r = random.Random(int(a[2]))
        print(f"# {a[3]} random sets of key cards with what mnemonic must say, made by scripts/wallet-tie-oracle.py sets MD {a[2]} {a[3]} (not by mnemonic).")
        print("# A ~ stands for text that is as before. `exit refused`: 1, 2, 3 or 4.\n")
        for i in range(int(a[3])): print(show(one_set(r), i, a[1]))
    elif a[:1] == ["run"] and len(a) >= 5: run(a[1], a[2], int(a[3]), int(a[4]), a[5:])
    else: sys.exit(__doc__)
