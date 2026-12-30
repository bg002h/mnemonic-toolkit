#!/usr/bin/env python3
"""Random wallets: `export-wallet`, `bundle` with `restore`, and `import-wallet`
against Bitcoin Core on the first addresses of both chains.

The keys are derived here (BIP-39, BIP-32), the wallet is written down here from
its scheme, and Core says its addresses. Each exported file is read here as the
program that it is for reads it, then `import-wallet` reads it too. Every refusal
is counted with its reason. Keys of mainnet come from the published test phrases
only; the other keys are random and made for the test networks.

    random-wallets-against-core.py MNEMONIC DATADIR SEED N [FILE]

SEED `frozen` uses the published test phrases alone: `... frozen 64 FILE` writes
the fixture of the test `random_wallets_agree_with_core`. Exit 1 on a difference;
the wallets that differ are in DATADIR/wrong-SEED.json.

The keys that `restore` reads from the cards must be the ones derived here, with
their parent fingerprints. With MD=/path/to/md, `md` also reads each card: its
keys must be the same and its addresses the ones of Core. With NO_MAINNET=1 no
wallet is of mainnet.

DATADIR is that of three offline nodes (Bitcoin Core 26 or later):

    for c in "main 28401" "signet 28402" "regtest 28403"; do set -- $c
      bitcoind -chain=$1 -rpcport=$2 -datadir=DATADIR -daemonwait -networkactive=0 \
        -connect=0 -listen=0 -disablewallet -rpcthreads=8 -rpcworkqueue=256; done
"""
import base64
import collections
import concurrent.futures as cf
import hashlib
import hmac
import http.client
import json
import os
import random
import re
import subprocess
import sys

M, HERE = sys.argv[1:3]
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
WORDS = open(os.path.join(ROOT, "docs/manual/tests/bip39-english.txt")).read().split()
assert len(WORDS) == 2048
NODE = {"mainnet": ("main", 28401), "signet": ("signet", 28402), "testnet": ("signet", 28402), "regtest": ("regtest", 28403)}
COOKIE = {"main": ".cookie", "signet": "signet/.cookie", "regtest": "regtest/.cookie"}
NUMS = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"
COUNT = 3

# ---- secp256k1, BIP-32, BIP-39 ------------------------------------------------
P = 2**256 - 2**32 - 977
NN = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141
G = (0x79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798, 0x483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8)


def add(a, b):
    if a is None or b is None:
        return a or b
    if a[0] == b[0]:
        if (a[1] + b[1]) % P == 0:
            return None
        m = 3 * a[0] * a[0] * pow(2 * a[1], -1, P) % P
    else:
        m = (b[1] - a[1]) * pow(b[0] - a[0], -1, P) % P
    x = (m * m - a[0] - b[0]) % P
    return x, (m * (a[0] - x) - a[1]) % P


POW = [G]
for _ in range(255):
    POW.append(add(POW[-1], POW[-1]))


def pub(k):
    r = None
    for i in range(256):
        if k >> i & 1:
            r = add(r, POW[i])
    return bytes([2 + (r[1] & 1)]) + r[0].to_bytes(32, "big")


A58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def b58(b):
    b += hashlib.sha256(hashlib.sha256(b).digest()).digest()[:4]
    n, s = int.from_bytes(b, "big"), ""
    while n:
        n, r = divmod(n, 58)
        s = A58[r] + s
    return "1" * (len(b) - len(b.lstrip(b"\0"))) + s


def unb58(s):
    n = 0
    for c in s:
        n = n * 58 + A58.index(c)
    b = n.to_bytes(82, "big")
    assert hashlib.sha256(hashlib.sha256(b[:-4]).digest()).digest()[:4] == b[-4:]
    return b[:-4]


def h160(b):
    return hashlib.new("ripemd160", hashlib.sha256(b).digest()).digest()


class Seed:
    def __init__(self, rng, entropy=None):
        self.entropy = entropy or bytes(rng.randrange(256) for _ in range(rng.choice([16, 16, 20, 24, 28, 32])))
        e = self.entropy
        bits = "".join(f"{b:08b}" for b in e) + f"{hashlib.sha256(e).digest()[0]:08b}"[: len(e) // 4]
        self.phrase = " ".join(WORDS[int(bits[i : i + 11], 2)] for i in range(0, len(bits), 11))
        self.cache = {}

    def master(self, passphrase):
        if passphrase not in self.cache:
            s = hashlib.pbkdf2_hmac("sha512", self.phrase.encode(), b"mnemonic" + passphrase.encode(), 2048)
            i = hmac.new(b"Bitcoin seed", s, "sha512").digest()
            self.cache[passphrase] = (int.from_bytes(i[:32], "big"), i[32:])
        return self.cache[passphrase]

    def key(self, path, network, passphrase=""):
        k, c = self.master(passphrase)
        fp = h160(pub(k))[:4]
        parent, child, depth = b"\0" * 4, 0, 0
        for step in path:
            parent = h160(pub(k))[:4]
            child = step + 2**31
            i = hmac.new(c, b"\0" + k.to_bytes(32, "big") + child.to_bytes(4, "big"), "sha512").digest()
            k, c, depth = (int.from_bytes(i[:32], "big") + k) % NN, i[32:], depth + 1
        v = bytes.fromhex("0488b21e" if network == "mainnet" else "043587cf")
        return fp.hex(), b58(v + bytes([depth]) + parent + child.to_bytes(4, "big") + c + pub(k))


# ---- descriptors and Core ------------------------------------------------------
CS = "0123456789()[],'/*abcdefgh@:$%{}IJKLMNOPQRSTUVWXYZ&+-.;<=>?!^_|~ijklmnopqrstuvwxyzABCDEFGH`#\"\\ "
CH = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
GEN = [0xF5DEE51989, 0xA9FDCA3312, 0x1BAB10E32D, 0x3706B1677A, 0x644D626FFD]


def checksum(s):
    c, cls, n = 1, 0, 0

    def pm(c, v):
        t = c >> 35
        c = (c & 0x7FFFFFFFF) << 5 ^ v
        for i in range(5):
            c ^= GEN[i] if t >> i & 1 else 0
        return c

    for ch in s:
        p = CS.index(ch)
        c = pm(c, p & 31)
        cls, n = cls * 3 + (p >> 5), n + 1
        if n == 3:
            c, cls, n = pm(c, cls), 0, 0
    if n:
        c = pm(c, cls)
    for _ in range(8):
        c = pm(c, 0)
    c ^= 1
    return s + "#" + "".join(CH[c >> 5 * (7 - i) & 31] for i in range(8))


def branch(desc, i):
    """One chain of `/<a;b>/*` or `/**`."""
    d = desc.split("#")[0].replace("/**", "/<0;1>/*")
    return re.sub(r"<(\d+);(\d+)>", lambda m: m.group(1 + i), d)


def rpc(network, calls):
    chain, port = NODE[network]
    cookie = open(f"{HERE}/{COOKIE[chain]}").read()
    con = http.client.HTTPConnection("127.0.0.1", port, timeout=120)
    body = json.dumps([{"id": i, "method": m, "params": p} for i, (m, p) in enumerate(calls)])
    con.request("POST", "/", body, {"Authorization": "Basic " + base64.b64encode(cookie.encode()).decode()})
    return sorted(json.loads(con.getresponse().read()), key=lambda r: r["id"])


def core(network, desc):
    """The first addresses of both chains, by Bitcoin Core."""
    out = []
    for r in rpc(network, [("deriveaddresses", [checksum(branch(desc, i)), [0, COUNT - 1]]) for i in (0, 1)]):
        if r["error"]:
            raise ValueError(f"Core: {r['error']['message']}: {desc}")
        out.append(r["result"])
    return out


# ---- the program ---------------------------------------------------------------
def run(args, env=None, stdin="", program=None):
    p = subprocess.run([program or M, *args], input=stdin, capture_output=True, text=True, env={"PATH": "/usr/bin", **(env or {})})
    return p.returncode, p.stdout, p.stderr


def xpubs(desc):
    """The extended keys that a descriptor names, parent fingerprints and all."""
    return sorted(re.findall(r"[tx]pub[1-9A-HJ-NP-Za-km-z]+", desc))


def read_by_md(md, network, cards, want, judge, refused):
    code, out, err = run(["descriptor", "--network", network, *cards], program=md)
    if code != 0:
        return refused("md descriptor", code, err)
    keys = xpubs(out)
    got = [run(["address", "--network", network, "--chain", str(i), "--count", str(COUNT), *cards], program=md) for i in (0, 1)]
    if any(code != 0 for code, _, _ in got):
        return refused("md address", got[0][0], got[0][2])
    judge("md's addresses", [o.split() for _, o, _ in got], out)
    return keys


def reason(err):
    e = [l for l in err.splitlines() if l.startswith("error")] or err.splitlines()[-1:] or ["(no reason)"]
    e = re.sub(r"[tx]pub\w+|\b[0-9a-f]{8}\b|\d+", "#", e[0])
    return e[:150]


# ---- each file, read as its program reads it ------------------------------------
SLIP = {"045f1cf6": "wpkh", "04b24746": "wpkh", "044a5262": "sh(wpkh", "049d7cb2": "sh(wpkh", "043587cf": "pkh", "0488b21e": "pkh",
        "02575483": "wsh", "02aa7ed3": "wsh", "024289ef": "sh(wsh", "0295b43f": "sh(wsh"}


def plain(x, network):
    b = unb58(x)
    return b58(bytes.fromhex("0488b21e" if network == "mainnet" else "043587cf") + b[4:])


def origin(fp, path, x):
    return f"[{fp.lower()}{path.lstrip('m')}]{x}/<0;1>/*"


def close(s):
    return s + ")" * (s.count("(") - s.count(")"))


def r_core(t, n):
    a = json.loads(t)
    assert [e["internal"] for e in a] == [False, True] and all(e["active"] for e in a)
    r = rpc(n, [("deriveaddresses", [e["desc"], [0, COUNT - 1]]) for e in a])
    return [x["result"] for x in r]


def r_core_addresses(t, n):
    a = json.loads(t)
    out = [[e["desc"][5:].split(")")[0] for e in a if e["internal"] == i] for i in (False, True)]
    return [o[:COUNT] for o in out]


def r_descriptor(t, n):
    return t.strip().splitlines()[-1]


def r_bip388(t, n):
    j = json.loads(t)
    assert j["desc_template"] == j["description_template"]
    return re.sub(r"@(\d+)", lambda m: j["keys_info"][int(m.group(1))], j["desc_template"])


def r_bsms(t, n):
    v, d, paths, first = t.split("\n")[:4]
    assert v == "BSMS 1.0" and paths == "/0/*,/1/*"
    assert checksum(d.split("#")[0]) == d
    assert core(n, d)[0][0] == first, "BSMS line 4"
    return d


def r_text(t, n):
    """Coldcard's multisig text."""
    k, fmt, sort, path, keys = None, None, True, None, []
    for line in t.splitlines():
        a, _, b = line.partition(": ")
        if a == "Policy":
            k = int(b.split(" of ")[0])
        elif a == "Derivation":
            path = b
        elif a == "Format":
            fmt = {"P2WSH": "wsh(", "P2SH-P2WSH": "sh(wsh(", "P2WSH-P2SH": "sh(wsh("}[b]
        elif a == "Sorted":
            sort = b != "False"
        elif re.fullmatch("[0-9A-F]{8}", a):
            keys.append(origin(a, path, b))
    return close(f"{fmt}{'sortedmulti' if sort else 'multi'}({k},{','.join(keys)}")


def r_coldcard(t, n):
    if not t.startswith("{"):
        return r_text(t, n)
    j = json.loads(t)
    assert j["chain"] == {"mainnet": "BTC", "regtest": "XRT"}.get(n, "XTN"), j["chain"]
    (name, w), = [(a, b) for a, b in j.items() if a.startswith("bip")]
    d = close({"bip44": "pkh(", "bip49": "sh(wpkh(", "bip84": "wpkh("}[name] + origin(j["xfp"], w["deriv"], w["xpub"]))
    if "first" in w:
        assert core(n, d)[0][0] == w["first"], "Coldcard's first address"
    if "_pub" in w:
        assert SLIP[unb58(w["_pub"])[:4].hex()] == d.split("([")[0] and plain(w["_pub"], n) == w["xpub"]
    return d


def r_electrum(t, n):
    j = json.loads(t)
    if j["wallet_type"] == "standard":
        ks, k = [j["keystore"]], 0
    else:
        k, c = map(int, j["wallet_type"].split("of"))
        ks = [j[f"x{i + 1}/"] for i in range(c)]
    keys = [origin(x["root_fingerprint"], x["derivation"], plain(x["xpub"], n)) for x in ks]
    kind, = {SLIP[unb58(x["xpub"])[:4].hex()] for x in ks}
    # Electrum sorts the keys of every multisig wallet (BIP-67).
    return close(f"{kind}(sortedmulti({k},{','.join(keys)}" if k else f"{kind}({keys[0]}")


def r_sparrow(t, n):
    j = json.loads(t)
    keys = [origin(x["keyDerivation"]["masterFingerprint"], x["keyDerivation"]["derivationPath"], x["extendedPublicKey"]) for x in j["keystores"]]
    s = j["defaultPolicy"]["miniscript"]["script"]
    kind = {"P2WPKH": "wpkh(", "P2PKH": "pkh(", "P2SH_P2WPKH": "sh(wpkh(", "P2TR": "tr(", "P2WSH": "wsh(", "P2SH_P2WSH": "sh(wsh("}[j["scriptType"]]
    assert s.startswith(kind), (s, j["scriptType"])
    assert j["policyType"] == ("SINGLE" if len(keys) == 1 and "multi" not in s else "MULTI"), j["policyType"]
    return re.sub(r"@(\d+)/\*\*", lambda m: keys[int(m.group(1))], s)


def r_specter(t, n):
    # Specter adds the change chain to the /0/* of the file.
    d = json.loads(t)["descriptor"]
    return re.sub(r"/0/\*", "/<0;1>/*", d.split("#")[0])


def r_edge(t, n):
    t = t.strip()
    return json.loads(t)["desc"] if t.startswith("{") else t.splitlines()[-1]


READ = {"bitcoin-core": r_core, "bitcoin-core-addresses": r_core_addresses, "bip388": r_bip388, "coldcard": r_coldcard,
        "coldcard-multisig": r_text, "jade": r_text, "sparrow": r_sparrow, "specter": r_specter, "electrum": r_electrum,
        "green": r_descriptor, "bsms": r_bsms, "descriptor": r_descriptor, "coldcard-edge": r_edge}
IMPORT = {"bitcoin-core": "bitcoin-core", "bsms": "bsms", "coldcard-multisig": "coldcard-multisig", "jade": "jade",
          "sparrow": "sparrow", "specter": "specter", "electrum": "electrum", "green": "descriptor", "descriptor": "descriptor"}

# ---- wallets --------------------------------------------------------------------
SINGLE = {"bip44": (44, "pkh({})"), "bip49": (49, "sh(wpkh({}))"), "bip84": (84, "wpkh({})"), "bip86": (86, "tr({})")}
MULTI = {"wsh-multi": "wsh(multi({}))", "wsh-sortedmulti": "wsh(sortedmulti({}))", "sh-wsh-multi": "sh(wsh(multi({})))",
         "sh-wsh-sortedmulti": "sh(wsh(sortedmulti({})))", "tr-multi-a": "tr({},multi_a({}))", "tr-sortedmulti-a": "tr({},sortedmulti_a({}))"}
PUBLISHED = [bytes(16), b"\x7f" * 16, b"\x80" * 16, bytes(32), b"\x7f" * 32, b"\x80" * 32]


def policy(rng, k):
    """A wallet given by its descriptor: shapes that Core 25 can derive."""
    old, date = rng.choice([1, 144, 4032, 52560, 65535]), rng.choice([900_000_000, 2_000_000_000, 4_000_000])
    h = hashlib.sha256(bytes([rng.randrange(256)])).hexdigest()
    n = len(k)
    shapes = [(1, lambda: f"wsh(and_v(v:pk({k[0]}),older({old})))"),
              (1, lambda: f"wsh(pk({k[0]}))"),
              (1, lambda: f"sh(wsh(pkh({k[0]})))"),
              (2, lambda: f"wsh(or_d(pk({k[0]}),and_v(v:pkh({k[1]}),older({old}))))"),
              (2, lambda: f"wsh(andor(pk({k[0]}),after({date}),and_v(v:pkh({k[1]}),older({old}))))"),
              (2, lambda: f"wsh(and_v(v:pk({k[0]}),or_d(pk({k[1]}),older({old}))))"),
              (2, lambda: f"wsh(and_v(and_v(v:pk({k[0]}),v:sha256({h})),pk({k[1]})))"),
              (2, lambda: f"tr({k[0]},pk({k[1]}))"),
              (3, lambda: f"tr({k[0]},{{pk({k[1]}),pk({k[2]})}})"),
              (3, lambda: f"wsh(thresh(2,pk({k[0]}),s:pk({k[1]}),s:pk({k[2]})))"),
              (3, lambda: f"wsh(or_i(and_v(v:pkh({k[0]}),older({old})),multi(2,{k[1]},{k[2]})))"),
              (3, lambda: f"wsh(sortedmulti({rng.randint(1, n)},{','.join(k)}))"),
              (3, lambda: f"sh(wsh(multi({rng.randint(1, n)},{','.join(k)})))"),
              (3, lambda: f"tr({NUMS},sortedmulti_a({rng.randint(1, n)},{','.join(k)}))")]
    return rng.choice([s for need, s in shapes if need == n or (need == 3 and n > 3 and s in [x[1] for x in shapes[-3:]])])()


class Wallet:
    def __init__(self, seed, i):
        rng = self.rng = random.Random(f"tk-batch {seed} {i}")
        self.id = i
        nets = ["signet", "signet", "signet", "testnet", "regtest", "mainnet"]
        self.network = rng.choice(nets[:-1] if os.environ.get("NO_MAINNET") else nets)
        # Keys of mainnet come from the published test phrases only.
        main = self.network == "mainnet" or seed == "frozen"
        r = rng.random()
        self.kind = "descriptor" if r < 0.25 else rng.choice(list(SINGLE)) if r < 0.5 else rng.choice(list(MULTI))
        single = self.kind in SINGLE
        n = 1 if single else rng.choice([1, 2, 3, 3, 4, 5]) if self.kind == "descriptor" else rng.choice([1, 2, 2, 3, 3, 4, 5, 7])
        n = min(n, 6) if seed == "frozen" else n
        self.published = rng.sample(range(6), n) if main and n <= 6 else None
        self.seeds = [Seed(rng, PUBLISHED[e]) for e in self.published] if self.published else None
        if self.seeds is None:
            if main:
                self.network = "signet"
            self.seeds = [Seed(rng) for _ in range(n)]
        self.passphrase = rng.choice(["", "", "", "TREZOR", "a b", "~!"])
        self.account = rng.choice([0, 0, 0, 0, 1, 2, 17, 2**29 - 1, 2**29 - 1, 2**31 - 1])
        self.family = rng.choice(["bip48", "bip87"])
        coin = 0 if self.network == "mainnet" else 1
        if single:
            path = [SINGLE[self.kind][0], coin, self.account]
        elif self.kind == "descriptor":
            path = rng.choice([[48, coin, self.account, 2], [87, coin, self.account], [84, coin, self.account]])
        elif self.family == "bip87":
            path = [87, coin, self.account]
        else:
            path = [48, coin, self.account, {"w": 2, "s": 1, "t": 3}[self.kind[0]]]
        self.account = path[2]
        self.path = "m" + "".join(f"/{p}'" for p in path)
        keys = [s.key(path, self.network, self.passphrase) for s in self.seeds]
        self.fps, self.xpubs = [k[0] for k in keys], [k[1] for k in keys]
        self.keys = [origin(f, self.path, x) for f, x in keys]
        self.k = rng.randint(1, n)
        self.internal = None
        if self.kind == "descriptor":
            self.desc = policy(rng, self.keys)
        elif single:
            self.desc = SINGLE[self.kind][1].format(self.keys[0])
        elif self.kind.startswith("tr"):
            self.internal = rng.choice(["nums", *range(n)]) if n > 1 else "nums"
            leaf, trunk = self.keys, NUMS
            if self.internal != "nums":
                trunk = self.keys[self.internal]
                leaf = [x for i, x in enumerate(self.keys) if i != self.internal]
                self.k = rng.randint(1, len(leaf))
            self.desc = MULTI[self.kind].format(trunk, f"{self.k},{','.join(leaf)}")
        else:
            self.desc = MULTI[self.kind].format(f"{self.k},{','.join(self.keys)}")
        self.scheme = None if self.kind == "descriptor" else self.scheme_args()
        self.tr_internal = self.internal not in (None, "nums")
        self.env = {f"S{i}": s.phrase for i, s in enumerate(self.seeds)}
        self.env["PP"] = self.passphrase

    def scheme_args(self):
        a = ["--scheme", self.kind, "--account", str(self.account)]
        if self.kind in MULTI:
            a += ["--threshold", str(self.k), "--multisig-path-family", self.family]
        if self.internal is not None:
            a += ["--taproot-internal-key", self.internal if self.internal == "nums" else f"@{self.internal}"]
        return a

    def export_args(self, fmt):
        a = ["export-wallet", "--network", self.network, "--format", fmt, "--wallet-name", f"w{self.id}"]
        if self.kind == "descriptor":
            return a + ["--descriptor", self.desc]
        a += self.scheme_args()
        for i, x in enumerate(self.xpubs):
            a += ["--slot", f"@{i}.xpub={x}", "--slot", f"@{i}.fingerprint={self.fps[i]}", "--slot", f"@{i}.path={self.path}"]
        return a

    def bundle_args(self):
        a = ["bundle", "--network", self.network, "--json", "--no-engraving-card"]
        if self.kind == "descriptor":
            return a + ["--descriptor", self.desc]
        a += [x for x in self.scheme_args() if x not in ("--taproot-internal-key", "nums")]
        for i in range(len(self.seeds)):
            a += ["--slot", f"@{i}.phrase=@env:S{i}"]
        return a + (["--passphrase", "@env:PP"] if self.passphrase else [])


def addresses(network, read):
    return read if isinstance(read, list) else core(network, read)


def trial(seed, i):
    w = Wallet(seed, i)
    want = core(w.network, w.desc)
    rows, bad = collections.Counter(), []

    def judge(what, got, detail):
        ok = got == want
        rows[(what, w.kind, "agrees" if ok else "WRONG")] += 1
        if not ok:
            bad.append({"wallet": i, "what": what, "kind": w.kind, "want": want, "got": got, "detail": detail})

    def refused(what, code, err):
        rows[(what, w.kind, f"refused {code}: {reason(err)}")] += 1

    for fmt in READ:
        code, out, err = run(w.export_args(fmt))
        if code not in (0, 4):
            refused(f"export {fmt}", code, err)
            continue
        try:
            judge(f"export {fmt}", addresses(w.network, READ[fmt](out, w.network)), out)
        except Exception as e:
            judge(f"export {fmt}", repr(e), out)
        imp = IMPORT.get(fmt) or (fmt == "coldcard" and ("coldcard" if out.startswith("{") else "coldcard-multisig"))
        if not imp:
            continue
        code, o2, err = run(["import-wallet", "--network", w.network, "--format", imp, "--json", "--blob", "-"], stdin=out)
        if code not in (0, 4):
            refused(f"import {fmt}", code, err)
            continue
        got = json.loads(o2)
        try:
            assert len(got) == 1, f"{len(got)} wallets"
            judge(f"import {fmt}", core(w.network, got[0]["bundle"]["descriptor"]), out)
        except Exception as e:
            judge(f"import {fmt}", repr(e), out)

    if w.internal not in (None, "nums"):
        # `bundle --scheme` has no such option: the wallet goes in by its descriptor.
        w.kind, w.internal = "descriptor", None
        code, out, err = run(w.bundle_args(), w.env)
        w.kind = "tr-internal"
    else:
        code, out, err = run(w.bundle_args(), w.env)
    if code not in (0, 4):
        refused("bundle", code, err)
    else:
        b = json.loads(out)
        for m in b["ms1"]:
            if m:
                c, o, e = run(["convert", "--from", "ms1=@env:C", "--to", "phrase"], {"C": m})
                if o.strip().replace("phrase: ", "") not in w.env.values():
                    bad.append({"wallet": i, "what": "ms1", "detail": e})
        a = [x for m in b["md1"] for x in ("--md1", m)]
        code, out, err = run(["restore", "--network", w.network, "--json", *a])
        if code not in (0, 4):
            refused("restore", code, err)
        else:
            r = json.loads(out)["wallets"][0]
            judge("bundle + restore", core(w.network, r["descriptor"]), out)
            f = r.get("first_addresses") or [r.get("first_address")]
            judge("restore's own address", want if f[0] == want[0][0] else f, out)
            mine = xpubs(r["descriptor"])
            judge("restore's keys and parents", want if mine == xpubs(w.desc) else mine, out)
            if os.environ.get("MD"):
                theirs = read_by_md(os.environ["MD"], w.network, b["md1"], want, judge, refused)
                if theirs is not None:
                    judge("md's keys and parents", want if theirs == mine else theirs, out)
    w.good = sorted(a for (a, k, r) in rows if r == "agrees")
    return i, rows, bad, w, want


def row(w, want):
    """One wallet of the frozen part: what was asked, Core's addresses, and who agreed."""
    r = {"network": w.network, "descriptor": w.desc, "addresses": want, "good": w.good}
    if w.scheme:
        r["scheme"] = w.scheme
        r["slots"] = [t for i, x in enumerate(w.xpubs) for t in (f"@{i}.xpub={x}", f"@{i}.fingerprint={w.fps[i]}", f"@{i}.path={w.path}")]
        if not w.tr_internal:
            r["phrases"], r["passphrase"] = w.published, w.passphrase
    return r


def main():
    seed, n = sys.argv[3], int(sys.argv[4])
    total, wrong, frozen = collections.Counter(), [], []
    with cf.ProcessPoolExecutor(14) as ex:
        for i, rows, bad, w, want in ex.map(trial, [seed] * n, range(n), chunksize=4):
            total += rows
            wrong += bad
            frozen.append(row(w, want))
    json.dump(wrong, open(f"{HERE}/wrong-{seed}.json", "w"), indent=1)
    if len(sys.argv) > 5:
        open(sys.argv[5], "w").write("[\n" + ",\n".join(json.dumps(f, separators=(",", ":")) for f in frozen) + "\n]\n")
    by = collections.defaultdict(collections.Counter)
    for (what, kind, res), c in total.items():
        by[what][res] += c
    print(f"{n} wallets, seed {seed}; comparisons that agree: {sum(c for (a, b, r), c in total.items() if r == 'agrees')}, wrong: {len(wrong)}")
    for what in sorted(by):
        print(f"\n{what}")
        for res, c in by[what].most_common():
            kinds = sorted({k for (a, k, r) in total if a == what and r == res})
            print(f"  {c:5}  {res}   [{' '.join(kinds)}]")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
