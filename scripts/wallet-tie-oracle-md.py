#!/usr/bin/env python3
"""A second program for what `md` says of key cards and the wallet they name.

Written from SPEC_mk1_optional_wallet_tie v0.4 alone (3.2 the tie, 3.3 the card, 5.1 to 5.4 the
verdict and its texts), without md's or mk's code. Curve, scripts and card strings are those of the
spec's own programs (tie2.py, example.py). Test-network keys only, all from fixed public phrases.

  wallet-tie-oracle.py rows              the fixture cards.txt of the test wallet_tie.rs
  wallet-tie-oracle.py sets SEED N       N random sets with the output they must give (sets.txt)
  wallet-tie-oracle.py more-sets SEED N  the same for the kinds of more_set (more.txt): --seat, shared
                                         set ids, tap trees, cards that do not fit, damaged strings,
                                         many orders, mainnet
  wallet-tie-oracle.py run MD SEED N [BITCOIN-CLI ARGS...]
  wallet-tie-oracle.py more MD SEED N [BITCOIN-CLI ARGS...]
                                         runs md on N random sets, compares, and counts; the
                                         addresses of the seated ones also against Bitcoin Core
"""
import collections, functools, hashlib, hmac, itertools, os, random, re, struct, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

# ---- curve and base58 (tie2.py)
P = 2**256 - 2**32 - 977
G = (0x79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798, 0x483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8)
ORDER = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141
NUMS = bytes.fromhex("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0")
sha = lambda b: hashlib.sha256(b).digest()
rip = lambda b: hashlib.new("ripemd160", b).digest()
B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def jdbl(p):
    x, y, z = p
    if not y: return (0, 1, 0)
    s = 4 * x * y * y % P; m = 3 * x * x % P
    x2 = (m * m - 2 * s) % P
    return x2, (m * (s - x2) - 8 * pow(y, 4, P)) % P, 2 * y * z % P


def jadd(p, q):
    if not p[2]: return q
    if not q[2]: return p
    z1, z2 = p[2] * p[2] % P, q[2] * q[2] % P
    u1, u2 = p[0] * z2 % P, q[0] * z1 % P
    s1, s2 = p[1] * z2 * q[2] % P, q[1] * z1 * p[2] % P
    if u1 == u2: return jdbl(p) if s1 == s2 else (0, 1, 0)
    h, r = u2 - u1, s2 - s1
    h2 = h * h % P; h3 = h2 * h % P
    x = (r * r - h3 - 2 * u1 * h2) % P
    return x, (r * (u1 * h2 - x) - s1 * h3) % P, h * p[2] * q[2] % P


def affine(p):
    i = pow(p[2], -1, P)
    return p[0] * i * i % P, p[1] * i * i * i % P


TAB = [(G[0], G[1], 1)]
for _ in range(255): TAB.append(jdbl(TAB[-1]))


def gmul(k):
    r = (0, 1, 0)
    for i in range(256):
        if k >> i & 1: r = jadd(r, TAB[i])
    return r


def lift(x, odd):
    y = pow(x**3 + 7, (P + 1) // 4, P)
    assert (y * y - x**3 - 7) % P == 0
    return x, y if (y & 1) == odd else P - y


ser = lambda q: bytes([2 + (q[1] & 1)]) + q[0].to_bytes(32, "big")


def tweak_add(pub, k):
    """compressed public key + k*G, compressed"""
    q = lift(int.from_bytes(pub[1:], "big"), pub[0] & 1)
    return ser(affine(jadd(gmul(k), (q[0], q[1], 1))))


def b58d(s):
    v = 0
    for c in s: v = v * 58 + B58.index(c)
    b = v.to_bytes(82, "big")
    assert sha(sha(b[:78]))[:4] == b[78:]
    return b[:78]


def b58e(b):
    b += sha(sha(b))[:4]
    v, o = int.from_bytes(b, "big"), ""
    while v: v, r = divmod(v, 58); o = B58[r] + o
    return "1" * (len(b) - len(b.lstrip(b"\0"))) + o



# ---- scripts (tie2.py)
@functools.lru_cache(None)
def child(node, i):
    c, p = node
    h = hmac.new(c, p + i.to_bytes(4, "big"), hashlib.sha512).digest()
    return h[32:], tweak_add(p, int.from_bytes(h[:32], "big"))


def pub(key, alt, i):
    name, alts = key
    n = NODE[name]
    if alts is not None: n = child(n, alts[alt])
    return child(n, i)[1]


# ---------------------------------------------------------------- scripts. at(is_sorted_multi, keys) -> index

def num(n):
    if n == 0: return b"\0"
    if n <= 16: return bytes([0x50 + n])
    b = n.to_bytes(n.bit_length() // 8 + 1, "little")
    return bytes([len(b)]) + b


HASH = {"sha256": b"\xa8", "hash256": b"\xaa", "ripemd160": b"\xa6", "hash160": b"\xa9"}


def multi_keys(kind, keys, alt, ix, tap):
    cut = (lambda p: p[1:]) if tap else (lambda p: p)
    i = ix(kind, keys, alt, cut)
    ks = [cut(pub(k, alt, i)) for k in keys]
    return sorted(ks) if kind.startswith("sorted") else ks


def ms(n, alt, ix, tap):
    """miniscript fragment -> script"""
    op, r = n[0], lambda m: ms(m, alt, ix, tap)
    key = lambda k: (lambda p: p[1:] if tap else p)(pub(k, alt, ix("", (k,), alt, None)))
    push = lambda b: bytes([len(b)]) + b
    if op == "pk": return push(key(n[1])) + b"\xac"
    if op == "pkh": return b"\x76\xa9\x14" + rip(sha(key(n[1]))) + b"\x88\xac"
    if op in ("multi", "sortedmulti"):
        return num(n[1]) + b"".join(map(push, multi_keys(op, n[2], alt, ix, tap))) + num(len(n[2])) + b"\xae"
    if op in ("multi_a", "sortedmulti_a"):
        return b"".join(push(k) + (b"\xba" if j else b"\xac") for j, k in enumerate(multi_keys(op, n[2], alt, ix, tap))) + num(n[1]) + b"\x9c"
    if op == "older": return num(n[1]) + b"\xb2"
    if op == "after": return num(n[1]) + b"\xb1"
    if op in HASH: return b"\x82\x01\x20\x88" + HASH[op] + push(n[1]) + b"\x87"
    if op == "and_v":
        x = r(n[1]); last = x[-1]
        x = x[:-1] + bytes([last + 1]) if last in (0xac, 0xae, 0x9c, 0x87) else x + b"\x69"
        return x + r(n[2])
    if op == "or_d": return r(n[1]) + b"\x73\x64" + r(n[2]) + b"\x68"
    if op == "or_i": return b"\x63" + r(n[1]) + b"\x67" + r(n[2]) + b"\x68"
    if op == "thresh": return b"".join(r(x) if j == 0 else b"\x7c" + r(x) + b"\x93" for j, x in enumerate(n[2])) + num(n[1]) + b"\x87"
    raise ValueError(op)


tag = lambda t, b: sha(sha(t) * 2 + b)


def taphash(t, alt, ix):
    if t[0] == "{}": return tag(b"TapBranch", b"".join(sorted(taphash(x, alt, ix) for x in t[1:])))
    s = ms(t, alt, ix, True)
    return tag(b"TapLeaf", b"\xc0" + (bytes([len(s)]) if len(s) < 253 else b"\xfd" + len(s).to_bytes(2, "little")) + s)



def address(s, hrp):
    if s[:2] == b"\xa9\x14": return b58e((b"\5" if hrp == "bc" else b"\xc4") + s[2:22])
    if s[:2] == b"\x76\xa9": return b58e((b"\0" if hrp == "bc" else b"\x6f") + s[3:23])
    v = 0 if s[0] == 0 else s[0] - 0x50
    n = int.from_bytes(s[2:], "big"); bits = len(s[2:]) * 8; pad = -bits % 5; n <<= pad
    d = [v] + [n >> i & 31 for i in range(bits + pad - 5, -1, -5)]
    c = 1
    for x in [ord(q) >> 5 for q in hrp] + [0] + [ord(q) & 31 for q in hrp] + d + [0] * 6:
        b = c >> 25; c = (c & 0x1FFFFFF) << 5 ^ x
        for i, g in enumerate((0x3B6A57B2, 0x26508E6D, 0x1EA119FA, 0x3D4233DD, 0x2A1462B3)):
            if b >> i & 1: c ^= g
    c ^= 0x2BC830A3 if v else 1
    return hrp + "1" + "".join(AL[x] for x in d + [c >> 5 * (5 - i) & 31 for i in range(6)])

# ---- card strings (example.py)
AL = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
GR = [0x19dc500ce73fde210, 0x1bfae00def77fe529, 0x1fbd920fffe7bee52, 0x1739640bdeee3fdad, 0x07729a039cfc75f5a]
GL = [0x3d59d273535ea62d897, 0x7a9becb6361c6c51507, 0x543f9b7e6c38d8a2a0e, 0x0c577eaeccf1990d13c, 0x1887f74f8dc71b10651]
_h = int.from_bytes(hashlib.sha256(b"shibbolethnumskey").digest(), "big")
CR, CL = _h >> (256 - 65), _h >> (256 - 75)
HRP = [3, 3, 0, 13, 11]  # "mk"

# ---------------------------------------------------------------- string layer


def polymod(vals, gen, shift):
    r = 0x23181b3
    for v in vals:
        b = r >> shift
        r = ((r & ((1 << shift) - 1)) << 5) ^ v
        for i in range(5):
            if (b >> i) & 1:
                r ^= gen[i]
    return r


def to5(b):
    n = len(b) * 8
    pad = (-n) % 5
    v = int.from_bytes(b, "big") << pad
    k = (n + pad) // 5
    return [(v >> (5 * (k - 1 - i))) & 31 for i in range(k)]


def from5(s):
    n = len(s) * 5
    v = 0
    for x in s:
        v = v << 5 | x
    pad = n % 8
    assert pad < 5 and v & ((1 << pad) - 1) == 0, "padding"
    return (v >> pad).to_bytes(n // 8, "big")


def string(syms):
    if len(syms) + 13 <= 93:
        g, sh, c, k = GR, 60, CR, 13
    else:
        assert 96 <= len(syms) + 15 <= 108, len(syms)
        g, sh, c, k = GL, 70, CL, 15
    p = polymod(HRP + syms + [0] * k, g, sh) ^ c
    return "mk1" + "".join(AL[x] for x in syms + [(p >> (5 * (k - 1 - i))) & 31 for i in range(k)])


def encode(code, version, csid=None):
    h = hashlib.sha256(code).digest()
    if csid is None:
        csid = h[0] << 12 | h[1] << 4 | h[2] >> 4
    st = code + h[:4]
    parts = [st[i:i + 53] for i in range(0, len(st), 53)]
    hd = [version, 1] + [(csid >> s) & 31 for s in (15, 10, 5, 0)] + [len(parts) - 1]
    return [string(hd + [i] + to5(p)) for i, p in enumerate(parts)]


STD = {"44'/0'/0'": 1, "49'/0'/0'": 2, "84'/0'/0'": 3, "86'/0'/0'": 4, "48'/0'/0'/2'": 5, "48'/0'/0'/1'": 6, "87'/0'/0'": 7,
       "44'/1'/0'": 0x11, "49'/1'/0'": 0x12, "84'/1'/0'": 0x13, "86'/1'/0'": 0x14, "48'/1'/0'/2'": 0x15, "48'/1'/0'/1'": 0x16, "87'/1'/0'": 0x17}


def pbytes(t):
    t = t.replace("m/", "", 1) if t != "m" else ""
    if t in STD:
        return bytes([STD[t]])
    comps = steps(t) if t else []
    o = bytes([0xFE, len(comps)])
    for v in comps:
        while v > 127:
            o += bytes([v & 127 | 128])
            v >>= 7
        o += bytes([v])
    return o



# ---- keys: masters from fixed public phrases, test network
def bip32(seed, path):
    """(master fingerprint, parent fingerprint, chain code, public key) at a path of hardened steps"""
    i = hmac.new(b"Bitcoin seed", seed, hashlib.sha512).digest(); k, c = int.from_bytes(i[:32], "big"), i[32:]
    fp = parent = rip(sha(ser(affine(gmul(k)))))[:4]
    for n in steps(path):
        parent = rip(sha(ser(affine(gmul(k)))))[:4]
        i = hmac.new(c, b"\0" + k.to_bytes(32, "big") + n.to_bytes(4, "big"), hashlib.sha512).digest()
        k, c = (int.from_bytes(i[:32], "big") + k) % ORDER, i[32:]
    return fp, parent, c, ser(affine(gmul(k)))


steps = lambda t: [int(c.rstrip("'")) + (1 << 31 if c.endswith("'") else 0) for c in t.split("/")]
PHRASES = {"A": "abandon " * 11 + "about", "B": "legal winner thank year wave sausage worth useful legal winner thank yellow",
           "C": "letter advice cage absurd amount doctor acoustic avoid letter advice cage above", "D": "zoo " * 11 + "wrong"}
NODE, FP, PARENT = {}, {}, {}


def key(master, path):
    """name of the account key of a master (a letter, or a number for the random sets) at a path"""
    name = f"{master}:{path}"
    if name not in NODE:
        s = PHRASES.get(master)
        seed = hashlib.pbkdf2_hmac("sha512", s.encode(), b"mnemonic", 2048) if s else sha(b"wallet tie oracle, signet only, %d" % master)
        FP[name], PARENT[name], c, k = bip32(seed, path); NODE[name] = c, k
    return name


path_of = lambda name: name.split(":")[1]


def tpub(name):
    s = steps(path_of(name))
    return b58e(bytes.fromhex("043587cf") + bytes([len(s)]) + PARENT[name] + s[-1].to_bytes(4, "big") + b"".join(NODE[name]))


# ---- 3.2: the tie. A policy is a tuple tree; a key place is ("@", number, alternatives or None)
def seat(p, names):
    """the policy with keys in its places"""
    if isinstance(p, tuple) and p and p[0] == "@": return names[p[1]], p[2]
    return tuple(seat(x, names) for x in p) if isinstance(p, tuple) else p


def keys_of(p):
    if isinstance(p, tuple) and len(p) == 2 and p[0] in NODE: return [p]
    return [k for x in p for k in keys_of(x)] if isinstance(p, tuple) else []


def liana(p):
    """Liana's unspendable internal key: chain code = SHA-256 of the leaf keys (33 bytes) in written order, public key 02||NUMS"""
    c = sha(b"".join(NODE[k[0]][1] for k in keys_of(p[2]))); name = f"liana {c.hex()}:m"
    NODE[name] = c, b"\2" + NUMS
    return name, (0, 1)


def spk(p, alt, ix):
    op = p[0]
    if op == "tr":
        x = NUMS if p[1] == "NUMS" else pub(liana(p), alt, ix("", (), alt, None))[1:] if p[1] == "LIANA" else pub(p[1], alt, ix("", (p[1],), alt, None))[1:]
        t = tag(b"TapTweak", x + (taphash(p[2], alt, ix) if p[2] else b""))
        return b"\x51\x20" + tweak_add(b"\x02" + x, int.from_bytes(t, "big"))[1:]
    sh = lambda s: b"\xa9\x14" + rip(sha(s)) + b"\x87"
    if op in ("wpkh", "pkh", "sh(wpkh"):
        h = rip(sha(pub(p[1], alt, ix("", (p[1],), alt, None))))
        return {"wpkh": b"\0\x14" + h, "pkh": b"\x76\xa9\x14" + h + b"\x88\xac", "sh(wpkh": sh(b"\0\x14" + h)}[op]
    s = ms(p[1], alt, ix, False)
    return {"wsh": b"\0\x20" + sha(s), "sh": sh(s), "sh(wsh": sh(b"\0\x20" + sha(s))}[op]


def w1_index(kind, keys, alt, _):
    if not kind.startswith("sorted"): return 0
    derived = {NODE[k[0]] if k[1] is None else child(NODE[k[0]], k[1][alt]) for k in keys}
    return 1 if len(derived) > 1 else 0


@functools.lru_cache(None)
def preimage(p):
    a = max([len(k[1]) for k in keys_of(p) if k[1]] or [1]); out = b"mk1 wallet tie" + bytes([a])
    for j in range(a):
        s = spk(p, j, w1_index); out += bytes([len(s)]) + s
    ks = sorted({c + k for c, k in (NODE[k[0]] for k in keys_of(p)) if k != b"\2" + NUMS})
    return out + bytes([len(ks)]) + b"".join(ks)


tie = lambda p: sha(preimage(p))[:4].hex()
first = lambda p, i, hrp="tb": address(spk(p, 0, lambda *_: i), hrp)


def text(p, key, mark=lambda p: "UNSPENDABLE(liana)"):
    """a policy as written: md's template, or a descriptor for Bitcoin Core"""
    t = lambda n: text(n, key, mark); op = p[0]
    if op == "{}": return "{" + ",".join(map(t, p[1:])) + "}"
    if op == "tr": return "tr(" + (NUMS.hex() if p[1] == "NUMS" else mark(p) if p[1] == "LIANA" else key(p[1])) + ("," + t(p[2]) if p[2] else "") + ")"
    if op in ("pk", "pkh", "wpkh", "sh(wpkh"): return op + "(" + key(p[1]) + ")" * (1 + op.count("("))
    if "multi" in op: return f"{op}({p[1]},{','.join(map(key, p[2]))})"
    if op in ("older", "after"): return f"{op}({p[1]})"
    if op == "and_v": return f"and_v(v:{t(p[1])},{t(p[2])})"
    if op == "or_d": return f"or_d({t(p[1])},{t(p[2])})"
    if op == "thresh": return f"thresh({p[1]}," + ",".join(("s:" if j else "") + t(x) for j, x in enumerate(p[2])) + ")"
    return op + "(" + t(p[1]) + ")" * (1 + op.count("("))


def form(p):
    """the policy with the keys of each sorted multisig in one order: what `md` compares orders by"""
    if isinstance(p, tuple) and p[:2] == ("tr", "LIANA"): return p                        # its internal key follows the written order
    if isinstance(p, tuple) and p and isinstance(p[0], str) and p[0].startswith("sorted"): return p[0], p[1], tuple(sorted(p[2]))
    return tuple(map(form, p)) if isinstance(p, tuple) else p


# ---- 3.3: the card
class Card:
    def __init__(self, name, ties, with_fp=True, csid=None, version="043587cf"):
        self.key, self.ties, self.path, self.fp = name, sorted(set(ties)), path_of(name), FP[name] if with_fp else None
        body = bytes([8 | (4 if with_fp else 0) | (2 if ties else 0)])
        if ties: body += bytes([len(self.ties)]) + b"".join(map(bytes.fromhex, self.ties))
        body += (self.fp or b"") + pbytes(self.path) + bytes.fromhex(version) + PARENT[name] + b"".join(NODE[name])
        self.body, self.strings, h = body, encode(body, 1, csid), sha(body)
        self.id = self.name = "%05x" % (h[0] << 12 | h[1] << 4 | h[2] >> 4 if csid is None else csid)

    said = property(lambda s: f"names {', '.join(s.ties)}" if s.ties else "names no wallet")
    names = property(lambda s: f"{s.name} {s.said}")
    label = property(lambda s: f"{s.name} ({s.said})")


def number(cards):
    """cards that share a set id are told apart by #1, #2 in the order of their content; all cards in the order of their ids"""
    cards = sorted(cards, key=lambda c: (c.id, c.body))
    for c in cards:
        same = [x for x in cards if x.id == c.id]
        c.name = c.id if len(same) == 1 else f"{c.id}#{same.index(c) + 1}"
    return cards


# ---- 5.1 to 5.4: the verdict and its lines
def verdict(shape, places, strings, cards, accept, seats=(), hrp="tb"):
    """places: (fingerprint or None, path); strings: all strings in the order given; cards: the cards they make.
    Returns kind, exit, lines, the seated policy or None. A line that ends in ~ is the start of a refusal that is as before."""
    n, p = len(cards), len(places); no = "md: seating refused: "; cards = number(cards); pairs = list(itertools.combinations(cards, 2))
    crowd = [i for i in sorted({c.id for c in cards}) if sum(c.id == i for c in cards) > 5]
    if crowd: return "over 5 cards with one id", 2, [f"{no}chunk-set {crowd[0]}: these pieces~"], None
    for a, b in pairs:
        if a.fp and (a.fp, a.path) == (b.fp, b.path) and a.key != b.key: return "impossible pair", 2, [f"{no}cards {a.label} and {b.label} both declare origin ~"], None
    for a, b in pairs:                                                         # among too many cards: only two that the list by wallet does not part
        if a.key == b.key and (n <= p or set(a.ties) & set(b.ties) or not a.ties + b.ties): return "one key twice", 2, [f"{no}cards {a.label} and {b.label} carry the SAME ~"], None
    fits = [[j for j, c in enumerate(cards) if c.path == path and (fp is None or c.fp == fp)] for fp, path in places]; pinned = {}
    for i, name in seats:                                                      # --seat takes one of the cards that fit, or is refused
        if pinned.setdefault(i, name) != name: return "--seat refused", 2, [f"{no}--seat @{i}: named twice~"], None
        if i >= p: return "--seat refused", 2, [f"{no}--seat @{i}: this policy has {p} slot~"], None
        at = [j for j, c in enumerate(cards) if c.name == name]
        if not at: return "--seat refused", 2, [f"{no}--seat @{i}: ~"], None
        if at[0] not in fits[i]: return "--seat refused", 2, [f"{no}--seat @{i}: card {cards[at[0]].label} cannot sit~"], None
    for i, name in pinned.items(): fits[i] = [j for j, c in enumerate(cards) if c.name == name]
    if n > p:
        first_at = lambda c: min(strings.index(s) for x in cards if x.id == c.id for s in x.strings); given = sorted(cards, key=first_at)
        by = [f"{t}: " + ", ".join(c.name for c in given if t in c.ties) for t in sorted({t for c in cards for t in c.ties})]
        free = [c.name for c in given if not c.ties]; some = f"{p} card" + "s" * (p > 1)
        end = (f"Give the cards of one wallet. A wallet made after its cards were cut can need cards from another group: if a group has fewer than {some}, try it with cards of the others." if by else
               f"None names its wallet, so md cannot tell which belong together. If you know an address of the wallet and have one of its seeds, let mnemonic restore search: give it the seed with --from, each other key card once with --cosigner, and --search-cosigner-subset and --search-address. Without a seed, try {some} at a time and compare the first address with one you know.")
        return ("X1" if by else "X3"), 2, [f"{no}{n} key cards for {p} place{'s' * (p > 1)}. By the wallet they name: {'; '.join(by + (['none: ' + ', '.join(free)] if free else []))}. {end}"], None
    alone = n == p and any(all(j not in f for f in fits) for j in range(n))   # a card for no place: no order, known at once
    orders = [] if alone else list(itertools.islice(matchings(fits, n), 721))
    if len(orders) > 720: return "over 720 orders", 2, [no + "this card set admits more than 720~"], None
    if not orders:
        pair = next(((a.name, b.name) for a, b in pairs if a.ties and b.ties and not set(a.ties) & set(b.ties)), None)
        return "N1" if pair else "place without a card", 2, ([f"note: key cards {pair[0]} and {pair[1]} name different wallets"] if pair else []) + [no + "this card set does not seat.~"], None
    seated = [seat(shape, [cards[j].key for j in o]) for o in orders]
    unclear = f"{no}this card set has {len(orders)} complete candidate assignments~"
    named = {t for c in cards for t in c.ties}
    if len({form(s) for s in seated}) > 1:                                     # V5
        if not named: return "orders, no card tied", 2, [unclear], None
        ties = {s: tie(s) for s in seated}; hit = {t for t in ties.values() if t in named}
        if len(hit) > 1 or (not hit and len(set(ties.values())) > 1 and accept): return "orders, not decided", 2, [unclear], None
        if hit: seated = [s for s in seated if ties[s] in hit]
        elif len(set(ties.values())) > 1:
            return "V2 several orders", 2, [f"{no}in none of the {len(orders)} orders in which they fit do the keys make a wallet that a key card names: {'; '.join(c.names for c in cards)}. {V2_ORDERS_SEAT if seats else V2_ORDERS}"], None
        decided = "V5 "
    else: decided = ""
    s = seated[0]; T = tie(s); say = [c for c in cards if T in c.ties]; one = n == p == 1
    old = ["note: address %d (chain 0, index %d) is %s — compare against your wallet software before trusting." % (i, i, first(s, i, hrp)) for i in (0, 1)]
    if say:                                                                    # V1
        ids = ", ".join(c.name for c in say)
        lines = [f"note: the key makes wallet {T}, and the key card names it: {ids}" if one else f"note: the keys make wallet {T}, and {len(say)} of {n} key cards name it: {ids}"]
        lines += [f"note: key card {c.name} names no wallet; its key is one of this wallet's" for c in cards if not c.ties]
        lines += [f"warning: key card {c.name} names another wallet ({', '.join(c.ties)}), not the one that these keys make. That is right only if its key is also used in wallet {T}. Compare the first address with one you know before you trust it." for c in cards if c.ties and T not in c.ties]
        return decided + "V1", 0, lines + old[:1], s
    if named:                                                                  # V2
        facts = f"the keys make wallet {T}, and no key card names it: {'; '.join(c.names for c in cards)}. "
        if accept: return "V2 accepted", 0, ["warning: " + facts + "Accepted by --accept-tie-mismatch. Compare the first address with one you know before you trust it."] + old[:1], s
        return "V2", 2, [no + facts + (V2_SEAT if seats else V2_END)], None
    return "V3", 0, ["warning: the key card names no wallet, so nothing shows that it belongs to this policy. Compare the first two addresses with ones you know before you trust it." if one else
                     "warning: no key card names its wallet, so nothing shows that these keys belong together. Compare the first two addresses with ones you know before you trust it."] + old, s


V2_END = "A card of another wallet may be among them. If you know that these keys belong together, add --accept-tie-mismatch, and compare the first address before you trust it."
V2_ORDERS = "A card of another wallet may be among them, or a card is in the wrong place. If you know which place each card has, say it with --seat; if the wallet they then make is still named by no card, --accept-tie-mismatch goes with it. Compare the first address before you trust it."
SEATED = "A card of another wallet may be among them, or --seat puts a card in the wrong place: leave --seat out, and md takes the order that a key card names, if there is one. "
V2_SEAT = SEATED + "If you know that these keys belong together and that each card is in its place, add --accept-tie-mismatch, and compare the first address before you trust it."
V2_ORDERS_SEAT = SEATED + "If you know which place each card has, say it for every place with --seat; if the wallet they then make is still named by no card, --accept-tie-mismatch goes with it. Compare the first address before you trust it."


def matchings(fits, n):
    """every way to give each place its own card, all cards used"""
    if len(fits) != n: return
    used, now = [False] * n, []

    def go(i):
        if i == n: yield tuple(now); return
        if any(all(used[j] for j in f) for f in fits[i:]): return
        for j in fits[i]:
            if not used[j]:
                used[j] = True; now.append(j); yield from go(i + 1); now.pop(); used[j] = False
    yield from go(0)


# ---- random sets
PATHS = ["48'/1'/0'/2'", "48'/1'/1'/2'", "48'/1'/2'/2'", "48'/1'/0'/3'", "87'/1'/0'", "84'/1'/0'", "86'/1'/3'", "270028'/1'/0'"]
MASTERS = 60


def shape_of(r, n):
    alts = r.choice([(0, 1)] * 6 + [(0, 2), (2, 3), None]); at = lambda i: ("@", i, alts)
    if alts == (0, 1) and n > 1 and r.random() < .1: at = lambda i: ("@", i, (2, 3) if i == n - 1 else alts)
    A = lambda a, b: tuple(at(i) for i in range(a, b)); k = lambda m: r.randint(1, m); wait = ("older", r.choice([1, 144, 4320, 65535]))
    if r.random() < .3: wait = ("after", r.choice([500, 900000, 1893456000]))
    if n == 1: return r.choice([("wpkh", at(0)), ("sh(wpkh", at(0)), ("pkh", at(0)), ("tr", at(0), None), ("wsh", ("pk", at(0))), ("wsh", ("and_v", ("pk", at(0)), wait)),
                                ("tr", "NUMS", ("pk", at(0))), ("wsh", ("sortedmulti", 1, A(0, 1)))])
    sort, sort_a = r.choice(["multi", "sortedmulti"]), r.choice(["multi_a", "sortedmulti_a"]); m = r.randint(1, n - 1)
    some = lambda a, b: ("pk", at(a)) if b - a == 1 else ("multi", k(b - a), A(a, b))
    leaf = lambda a, b: ("pk", at(a)) if b - a == 1 else (r.choice(["multi_a", "sortedmulti_a"]), k(b - a), A(a, b))
    pick = r.randrange(12)
    if pick < 5 or n > 12: return (r.choice(["wsh", "wsh", "sh(wsh", "sh"]), (sort, k(n), A(0, n)))
    if pick == 5: return ("tr", "NUMS", (sort_a, k(n), A(0, n)))
    if pick == 6: return ("tr", at(0), leaf(1, n))
    if pick == 7: return ("tr", "NUMS", ("{}", leaf(0, m), leaf(m, n)))
    if pick == 8 and n > 2: m = r.randint(2, n - 1); return ("tr", at(0), ("{}", leaf(1, m), ("and_v", ("pk", at(m)), wait) if n - m == 1 else leaf(m, n)))
    if pick == 9 and n < 6: return ("wsh", ("thresh", k(n), tuple(("pk", at(i)) for i in range(n))))
    return ("wsh", ("or_d", some(0, m), ("and_v", some(m, n), wait)))


# seats: (place, card name) for --seat; sent: the strings as typed, when they are not `strings`; broken: they make no cards
Set = collections.namedtuple("Set", "shape places strings cards accept wallets plan keys seats net sent broken", defaults=[(), (), "signet", None, False])


def one_set(r, shape_of=shape_of, n=None, PATHS=PATHS, version="043587cf"):
    n = n or r.choices([1, r.randint(2, 5), r.randint(6, 9), r.randint(10, 15)], [15, 55, 15, 15])[0]
    shape = shape_of(r, n); fps = r.choices(["all", "some", "none"], [15, 12, 73])[0]
    group = 1 if r.random() < .55 or len(PATHS) < 2 else r.randint(2, len(PATHS)); paths = r.sample(PATHS, group)
    where = [r.choice(paths) for _ in range(n)]
    if n > 6 and r.random() < .95 and len(PATHS) > 1: where = r.sample(PATHS * 2, n)              # two places a path at most: at most 128 orders
    who = r.sample(range(MASTERS), n) if r.random() < .8 else None
    while who is None:                                                         # one person with several keys
        who = [r.randrange(MASTERS) for _ in range(n)]
        if len(set(zip(who, where))) < n: who = None
    W = [key(a, b) for a, b in zip(who, where)]
    has = [fps == "all" or (fps == "some" and r.random() < .5) for _ in W]
    if fps == "some" and n > 1 and len({path_of(x) for x in W}) == 1 and not any(has): has[0] = True
    places = [(FP[x] if h else None, path_of(x)) for x, h in zip(W, has)]
    # wallet two: the same shape, other keys in some places (where a place names a fingerprint, mostly the same key)
    W2 = list(W)
    for i in r.sample(range(n), r.randint(1, n)):
        if has[i] and r.random() < .96: continue
        while W2[i] in W or W2.count(W2[i]) > 1: W2[i] = key(r.randrange(MASTERS), where[i])
    if W2 == W:
        i = r.randrange(n)
        while W2[i] in W: W2[i] = key(r.randrange(MASTERS), where[i])
    W3 = list(W); i, j = r.randrange(n), r.randrange(n)
    if where[i] == where[j]: W3[i], W3[j] = W3[j], W3[i]                       # two places exchanged
    T = {id(w): tie(seat(shape, w)) for w in (W, W2, W3)}; stray = "%08x" % r.getrandbits(32)
    plan = r.choices(["right", "swapped", "all of wallet two", "missing", "one too many", "two wallets poured out", "one doubled", "ties of another order"], [18, 44, 8, 5, 8, 4, 6, 7])[0]
    style = r.choices(["home", "mixed", "none", "others"], [35, 40, 17, 8])[0]
    if plan == "ties of another order": home = [(x, W3) for x in W]
    elif plan == "all of wallet two": home = [(x, W2) for x in W2]
    else: home = [(x, W) for x in W]
    diff = [i for i in range(n) if W2[i] != W[i]]
    if plan == "swapped":
        for i in r.sample(diff, r.randint(1, len(diff))): home[i] = (W2[i], W2)
    if plan == "missing" and n > 1: del home[r.randrange(n)]
    if plan == "missing" and r.random() < .5 and diff:
        i = r.choice(diff); home = [(W2[i], W2) if x == W[i] else (x, w) for x, w in home]
    if plan == "one too many": home.append((W2[r.choice(diff)], W2))
    if plan == "two wallets poured out": home += [(x, W2) for x in W2]
    if plan == "one doubled":
        home.append((r.choice(home)[0], W2))
        if n > 1 and r.random() < .5: del home[r.randrange(n)]
    cards = []
    for x, w in home:
        t = [T[id(w)]]; s = style if style != "mixed" else r.choices(["home", "none", "others", "several"], [45, 30, 10, 15])[0]
        if s == "none": t = []
        if s == "others": t = [r.choice([T[id(W2)], T[id(W3)], stray])]
        if s == "several": t += r.sample(list(T.values()) + [stray, "00000000"], r.randint(1, 3))
        c = Card(x, t, r.random() < (.98 if any(has) else .85), version=version)
        if all(c.strings != o.strings for o in cards): cards.append(c)
    if len({c.id for c in cards}) < len(cards): return one_set(r, shape_of, n, PATHS, version)  # two cards with one set id: not of this test
    r.shuffle(cards); strings = [s for c in cards for s in c.strings]
    if r.random() < .3: r.shuffle(strings)
    if r.random() < .1: strings += r.sample(strings, r.randint(1, len(strings)))
    return Set(shape, places, strings, cards, r.random() < .25, [seat(shape, w) for w in (W, W2, W3)], plan, tuple(W))


def tap_shape(r, n):
    """a tree of any form under a key, the NUMS point or Liana's key"""
    inside = r.choice(["LIANA", "LIANA", "NUMS", "key"]) if n > 1 else r.choice(["LIANA", "NUMS"])
    alts = (0, 1) if inside == "LIANA" else r.choice([(0, 1), (0, 1), (0, 1, 2), (0, 2), None]); at = lambda i: ("@", i, alts)
    wait = lambda: (("older", r.choice([1, 144, 65535])) if r.random() < .6 else ("after", r.choice([500, 900000, 1893456000])))

    def leaf(ks):
        some = ("pk", at(ks[0])) if len(ks) == 1 else ("multi_a", r.randint(1, len(ks)), tuple(map(at, ks)))
        if len(ks) > 1 and inside != "LIANA" and r.random() < .5: return ("sortedmulti_a",) + some[1:]  # md refuses it under Liana's key
        return ("and_v", some, wait()) if r.random() < .4 else some

    def tree(ks, deep=0):
        if len(ks) == 1 or deep > 5 or r.random() < .35: return leaf(ks)
        m = r.randint(1, len(ks) - 1)
        return "{}", tree(ks[:m], deep + 1), tree(ks[m:], deep + 1)
    ks = list(range(n))
    return ("tr", at(0), tree(ks[1:])) if inside == "key" else ("tr", inside, tree(ks))


def typed(r, s):
    """the strings of a set as a person may give them; True if they cannot be read"""
    out = list(s.strings); i = r.randrange(len(out)); how = r.choice(["wrong characters", "capitals", "groups", "one missing", "too many wrong"])
    wrong = lambda x, k: "".join(r.choice(AL.replace(c, "")) if j in at else c for at in [set(r.sample(range(4, len(x)), min(k, len(x) - 4)))] for j, c in enumerate(x))
    if how == "wrong characters": out[i] = wrong(out[i], r.randint(1, 4))
    if how == "capitals": out[i] = out[i].upper()
    if how == "groups": out[i] = r.choice(" -").join(out[i][j:j + 5] for j in range(0, len(out[i]), 5))
    if how == "one missing": out = [x for x in out if x != out[i]]
    if how == "too many wrong": bad = wrong(out[i], r.randint(12, 30)); out = [bad if x == out[i] else x for x in out]
    return s._replace(sent=tuple(out), plan=how, broken=how in ("one missing", "too many wrong"))


def more_set(r):
    """the kinds that one_set leaves out"""
    kind = r.choices(["seat", "shared ids", "tap", "no fit", "typed", "many orders", "mainnet"], [30, 15, 20, 10, 8, 7, 10])[0]
    if kind == "tap": s = one_set(r, tap_shape, r.choice([1, 2, 2, 3, 3, 4, 5, 6]))
    elif kind == "many orders":
        s = one_set(r, n=r.randint(6, 8), PATHS=PATHS[:1])
    elif kind == "mainnet": s = one_set(r, PATHS=[re.sub("/1'", "/0'", x, count=1) for x in PATHS], version="0488b21e")._replace(net="mainnet")
    else: s = one_set(r)
    version = "0488b21e" if kind == "mainnet" else "043587cf"; cards = s.cards
    if kind == "shared ids":
        ids = [0x12345, 0x54321]; cards = [Card(c.key, c.ties, bool(c.fp), r.choice(ids) if r.random() < .8 else None) for c in cards]
    if kind == "no fit":
        cards = list(cards); j = r.randrange(len(cards)); c = cards[j]; how = r.choice(["no fingerprint", "other path", "other key under one origin"])
        if how == "no fingerprint": cards[j] = Card(c.key, c.ties, False)
        if how == "other path": cards[j] = Card(key(int(c.key.split(":")[0]), r.choice(PATHS)), c.ties, bool(c.fp))
        if how == "other key under one origin":
            other = key(r.randrange(MASTERS), c.path); fake = f"{c.key.split(':')[0]} as {other}"
            if other != c.key:
                NODE[fake], FP[fake], PARENT[fake] = NODE[other], FP[c.key], PARENT[other]
                g = Card(fake, r.choice([c.ties, [], ["%08x" % r.getrandbits(32)]]))
                if r.random() < .5: cards.append(g)
                else: cards[r.randrange(len(cards))] = g
    if cards is not s.cards:
        if len({c.body for c in cards}) < len(cards) or len({c.id for c in cards}) < len(cards) and kind != "shared ids": return more_set(r)
        strings = [x for c in cards for x in c.strings]
        if r.random() < .3: r.shuffle(strings)
        s = s._replace(cards=cards, strings=strings)
    s = s._replace(plan=f"{kind}: {s.plan}")
    if kind == "typed": s = typed(r, s); s = s._replace(plan="typed: " + s.plan)
    if kind == "seat" or r.random() < .35:
        cards = number(s.cards); n = len(s.places); seats = []; how = r.choice(["right", "right", "part", "part", "any", "any", "swapped", "not there"])
        fit = lambda i: [c for c in cards if c.path == s.places[i][1] and s.places[i][0] in (None, c.fp)]
        for i in range(n):
            mine = [c for c in fit(i) if c.key == s.keys[i]]
            if how in ("right", "swapped") and mine: seats.append((i, mine[0].name))
            if how == "part" and mine and r.random() < .5: seats.append((i, mine[0].name))
            if how == "any" and fit(i) and r.random() < .6: seats.append((i, r.choice(fit(i)).name))
        if how == "swapped" and len(seats) > 1:
            a, b = r.sample(range(len(seats)), 2); (i, x), (j, y) = seats[a], seats[b]; seats[a], seats[b] = (i, y), (j, x)
        if how == "not there": seats.append(r.choice([(n, cards[0].name), (0, "fffff"), (r.randrange(n), r.choice(cards).name), (r.randrange(n), cards[-1].id)]))
        if r.random() < .05 and seats: seats.append((seats[0][0], r.choice(cards).name))
        r.shuffle(seats); s = s._replace(seats=tuple(seats), plan=f"{s.plan}, --seat {how}")
    return s


def sets(seed, n, one=one_set):
    r = random.Random(seed)
    for _ in range(n): yield one(r)


def arguments(s):
    """the template of the policy card, and its fingerprints"""
    def at(k): return f"@{k[1]}/{s.places[k[1]][1]}" + ("/<%s>" % ";".join(map(str, k[2])) if k[2] else "") + "/*"
    return text(s.shape, at), [f"@{i}={fp.hex()}" for i, (fp, _) in enumerate(s.places) if fp]


def judge(s):
    if s.broken: return "strings that make no card", 2, ["md: ~"], None
    return verdict(s.shape, s.places, s.strings, s.cards, s.accept, s.seats, "bc" if s.net == "mainnet" else "tb")


def show(s, name):
    kind, code, lines, p = judge(s); t, fps = arguments(s); hrp = "bc" if s.net == "mainnet" else "tb"
    out = [f"set {name}: {s.plan}; {kind}", "template " + t] + ["fingerprint " + f for f in fps] + ["mk1 " + x for x in s.sent or s.strings] + ["accept"] * s.accept
    out += [f"seat @{i}={x}" for i, x in s.seats] + [f"network {s.net}"] * (s.net != "signet")
    return "\n".join(out + [f"exit {code}"] + ["line " + x for x in lines] + (["address " + first(p, i, hrp) for i in (0, 1)] if p else [])) + "\n"


def rows():
    P48 = "48'/1'/0'/2'"; K = {n: key(n, P48) for n in "ABCD"}; at = lambda i: ("@", i, (0, 1))
    shape = lambda kind, n=3: ("wsh", (kind, 2, tuple(map(at, range(n)))))
    t = lambda order, kind="sortedmulti": tie(seat(shape(kind), [K[c] for c in order]))
    one, two = t("ABC"), t("ABD"); acb, abc = t("ACB", "multi"), t("ABC", "multi"); wp = tie(seat(("wpkh", at(0)), [K["A"]]))
    print("# Key cards of wallet_tie.rs, made by scripts/wallet-tie-oracle.py rows (not by mk). Keys A to D: published BIP-39 test phrases,")
    print(f"# m/{P48} on the test network. Column: name, set id, ties, strings.")
    for name, x, ties in [("A", "A", [one]), ("B", "B", [one]), ("C", "C", [one]), ("D", "D", [two])] + [(c + "0", c, []) for c in "ABCD"] + \
            [(c + "_acb", c, [acb]) for c in "ABC"] + [("A_two_orders", "A", [acb, abc]), ("A_wpkh", "A", [wp]), ("A_both", "A", [one, two])]:
        c = Card(K[x], ties); print("\t".join([name, c.id, ",".join(c.ties) or "-", " ".join(c.strings)]))
    fake, d = "A as " + K["D"], K["D"]; NODE[fake], FP[fake], PARENT[fake] = NODE[d], FP[K["A"]], PARENT[d]   # one origin, another key
    c = Card(fake, [one]); print("\t".join(["A_other_key", c.id, one, " ".join(c.strings)]))


SAID = re.compile(r"(note: the keys? makes? wallet|note: key cards? |warning: key card |warning: no key card |warning: the key card |warning: the keys make |note: address \d|md: )")


def run(md, seed, n, core, one=one_set):
    def go(*a): return subprocess.run([md, *a], capture_output=True, text=True)
    all_sets = list(sets(seed, n, one)); count, by_plan = collections.Counter(), collections.Counter(); asked = []

    def check(s):
        kind, code, want, p = judge(s); t, fps = arguments(s); net = ["--network", s.net]; hrp = "bc" if s.net == "mainnet" else "tb"
        o = go("encode", t, *net, *[x for f in fps for x in ("--fingerprint", f)]); assert o.returncode == 0, (t, o.stderr)
        a = o.stdout.split() + ["--from-mk1", *(s.sent or s.strings)] + net + ["--accept-tie-mismatch"] * s.accept + [x for i, y in s.seats for x in ("--seat", f"@{i}={y}")]
        for verb in (["address", "--count", "2"], ["descriptor"]):
            o = go(verb[0], *a, *verb[1:]); said = [x for x in o.stderr.splitlines() if SAID.match(x)]
            # md hides a run of more than three card ids that were typed in --seat too: "(not echoed)" stands for them
            like = lambda g, w: re.fullmatch(".*".join(map(re.escape, g.split("(not echoed)"))) if s.seats else re.escape(g), w)
            same = len(said) == len(want) and all(g.startswith(w[:-1]) if w.endswith("~") else like(g, w) for g, w in zip(said, want))
            assert o.returncode == code and same, ("\n".join([show(s, "that differs"), "GOT", str(o.returncode)] + said))
            assert (o.stdout == "") == (p is None)
            if p and verb[0] == "address": assert o.stdout.split() == [first(p, 0, hrp), first(p, 1, hrp)]
        return s, kind, p, said
    with ThreadPoolExecutor(os.cpu_count() // 2) as x: done = list(x.map(check, all_sets))
    foreign = collections.Counter()
    for s, kind, p, said in done:
        count[kind] += 1; by_plan[f"{s.plan}: {kind}"] += 1
        if not p: continue
        asked.append(p)
        if not any(x.startswith("warning: ") for x in said):                   # no warning: the cards that name a wallet name this one
            assert any(c.ties for c in s.cards) and all(tie(p) in c.ties or not c.ties for c in s.cards), show(s, "seated without a warning")
        # Above all: a card whose key is not of the wallet that the holder means (wallet one) is never seated in silence.
        strange = [c for c in s.cards if c.key not in [k[0] for k in keys_of(s.wallets[0])]]
        if strange:
            warned = any(x.startswith("warning: ") for x in said)
            whole = tie(p) in {t for c in s.cards for t in c.ties} and all(tie(p) in c.ties or not c.ties for c in s.cards)
            assert warned or whole, show(s, "seated in silence")
            foreign["warned" if warned else "no warning: the cards that name a wallet all name the one that is made"] += 1
    print(f"{len(done)} sets (seed {seed}), md address and md descriptor: exit, lines and addresses equal")
    print("cards per set 1 to", max(len(s.cards) for s in all_sets), "| places", dict(sorted(collections.Counter(len(s.places) for s in all_sets).items())))
    print("kinds", dict(count.most_common())); print("plans", dict(sorted(by_plan.items())))
    print("seated with a key that is not wallet one's:", dict(foreign), "| refused with one:", sum(1 for s, _, p, _ in done if not p and any(c.key not in [k[0] for k in keys_of(s.wallets[0])] for c in s.cards)))
    if core:
        rpc = lambda *a: subprocess.run([*core, *a], capture_output=True, text=True, check=True).stdout.strip()
        def ask(p):
            at = lambda k: tpub(k[0]) + (f"/{k[1][0]}" if k[1] else "") + "/*"
            d = text(p, at, lambda t: b58e(bytes.fromhex("043587cf") + bytes(9) + b"".join(NODE[liana(t)[0]])) + "/0/*")
            sum_ = re.search(r'"checksum": "(\w+)"', rpc("getdescriptorinfo", d))[1]
            return re.findall(r'"(\w+)"', rpc("deriveaddresses", f"{d}#{sum_}", "[0,1]")) == [first(p, i, "bcrt") for i in (0, 1)]
        some = list(dict.fromkeys(asked))[:1000]
        with ThreadPoolExecutor(4) as x: right = sum(x.map(ask, some))
        assert right == len(some); print(f"Bitcoin Core: {rpc('--version').splitlines()[0]}, the first two addresses of {right} seated wallets equal")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["rows"]: rows()
    elif a[:1] == ["sets"] and len(a) == 3:
        print(f"# {a[2]} random sets of key cards with what md must say, made by scripts/wallet-tie-oracle.py sets {a[1]} {a[2]} (not by md or mk).")
        print("# A line that ends in ~ is the start of a refusal that is as before.\n")
        for i, s in enumerate(sets(int(a[1]), int(a[2]))): print(show(s, i))
    elif a[:1] == ["more-sets"] and len(a) == 3:
        print(f"# {a[2]} random sets of the kinds that sets.txt leaves out, made by scripts/wallet-tie-oracle.py more-sets {a[1]} {a[2]} (not by md or mk).\n")
        for i, s in enumerate(sets(int(a[1]), int(a[2]), more_set)): print(show(s, i))
    elif a[:1] == ["run"] and len(a) >= 4: run(a[1], int(a[2]), int(a[3]), a[4:])
    elif a[:1] == ["more"] and len(a) >= 4: run(a[1], int(a[2]), int(a[3]), a[4:], more_set)
    else: sys.exit(__doc__)
