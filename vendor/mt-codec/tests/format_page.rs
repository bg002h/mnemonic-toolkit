//! `design/FORMAT_mt1_v1.md` must be enough by itself. This test reads its numbers
//! out of the page, makes every published vector with nothing else, and reads them
//! back. No function of the crate is used, so a number that is wrong or missing in
//! the page cannot be hidden by the program.

fn page() -> String {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../design/FORMAT_mt1_v1.md");
    std::fs::read_to_string(p)
        .unwrap_or_else(|e| panic!("no published page holds the whole format ({p}): {e}"))
}

fn field(page: &str, name: &str) -> String {
    page.lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == name).then(|| v.trim().to_owned())
        })
        .unwrap_or_else(|| panic!("the page does not say `{name}`"))
}

fn hex(s: &str) -> u128 {
    u128::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
}

struct Format {
    prefix: String,
    alphabet: Vec<u8>,
    widths: Vec<u32>,
    ceiling: usize,
    start: u128,
    generator: Vec<u128>,
    end: u128,
}

impl Format {
    fn read() -> Self {
        let p = page();
        Self {
            prefix: field(&p, "prefix"),
            alphabet: field(&p, "alphabet").into_bytes(),
            widths: field(&p, "header bits")
                .split(' ')
                .map(|x| x.parse().unwrap())
                .collect(),
            ceiling: field(&p, "bytes a string").parse().unwrap(),
            start: hex(&field(&p, "start")),
            generator: field(&p, "generator").split(' ').map(hex).collect(),
            end: hex(&field(&p, "end")),
        }
    }

    fn residue(&self, symbols: &[u8]) -> u128 {
        let name = self.prefix.as_bytes();
        let mut list: Vec<u8> = name.iter().map(|c| c >> 5).collect();
        list.push(0);
        list.extend(name.iter().map(|c| c & 31));
        list.extend(symbols);
        let mut r = self.start;
        for v in list {
            let b = r >> 60;
            r = ((r & 0x0fff_ffff_ffff_ffff) << 5) ^ u128::from(v);
            for (i, g) in self.generator.iter().enumerate() {
                if (b >> i) & 1 == 1 {
                    r ^= g;
                }
            }
        }
        r
    }

    fn strings(&self, tx: &[u8], wtxid: &str) -> Vec<String> {
        let n = tx.len().div_ceil(self.ceiling);
        let size = tx.len().div_ceil(n);
        let set = u64::from_str_radix(&wtxid[..5], 16).unwrap();
        tx.chunks(size)
            .enumerate()
            .map(|(i, bytes)| {
                let mut head = 0u64;
                for (width, value) in self.widths.iter().zip([1, set, n as u64 - 1, i as u64]) {
                    head = (head << width) | value;
                }
                let bits: u32 = self.widths.iter().sum();
                let mut s: Vec<u8> = (1..=bits / 5)
                    .map(|k| ((head >> (bits - 5 * k)) & 31) as u8)
                    .collect();
                let all: Vec<u8> = bytes
                    .iter()
                    .flat_map(|b| (0..8).rev().map(move |k| (b >> k) & 1))
                    .collect();
                for five in all.chunks(5) {
                    s.push((0..5).fold(0, |a, k| (a << 1) | five.get(k).unwrap_or(&0)));
                }
                let mut zeros = s.clone();
                zeros.extend([0; 13]);
                let sum = self.residue(&zeros) ^ self.end;
                s.extend((0..13).rev().map(|k| ((sum >> (5 * k)) & 31) as u8));
                assert_eq!(self.residue(&s), self.end);
                let text: String = s
                    .iter()
                    .map(|v| char::from(self.alphabet[usize::from(*v)]))
                    .collect();
                format!("{}1{text}", self.prefix)
            })
            .collect()
    }
}

#[test]
fn the_published_page_alone_makes_every_vector() {
    let format = Format::read();
    let v: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    for vector in v["vectors"].as_array().unwrap() {
        let raw = vector["raw_hex"].as_str().unwrap();
        let tx: Vec<u8> = (0..raw.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&raw[i..i + 2], 16).unwrap())
            .collect();
        let want: Vec<String> = vector["strings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            format.strings(&tx, vector["wtxid"].as_str().unwrap()),
            want,
            "{}",
            vector["label"]
        );
    }
}

/// The example of the page is the first string of the first vector.
#[test]
fn the_page_shows_a_string_of_the_vectors() {
    let v: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    let first = v["vectors"][0]["strings"][0].as_str().unwrap();
    assert!(page().contains(first));
}
