//! Ubah teks wake word (misalnya "HEY TUTOR") menjadi token yang dipahami model sherpa-onnx.
//!
//! Model keyword spotting sherpa-onnx tidak menerima teks biasa, tapi urutan token
//! seperti `▁HE Y ▁TU TOR`. Alat resminya (`sherpa-onnx-cli text2token`) butuh Python,
//! padahal komputer pemakai tidak punya Python. Jadi tokenizer SentencePiece ditulis ulang
//! di sini, membaca langsung file `bpe.model` dari folder model.
//!
//! Meski namanya `bpe.model`, model GigaSpeech ini memakai algoritma **Unigram**
//! (`model_type = 1`). Setiap potongan (piece) punya skor log-probabilitas. Tiap kata
//! (diawali `▁`) dipecah dengan cara yang total skornya paling tinggi. Pencariannya
//! memakai dynamic programming (Viterbi), mirip mencari rute termurah.

use std::collections::HashMap;
use std::path::Path;

/// Penanda awal kata di SentencePiece (U+2581), bukan garis bawah biasa.
pub const WORD_START: char = '▁';

// Jenis piece di protobuf SentencePiece.
const TYPE_NORMAL: u64 = 1;
const TYPE_USER_DEFINED: u64 = 4;
// Jenis model di TrainerSpec.
const MODEL_UNIGRAM: u64 = 1;

pub struct SentencePiece {
    /// Semua piece sesuai urutan id (sama dengan `tokens.txt`).
    pieces: Vec<String>,
    /// Piece yang boleh dipakai untuk memecah kata, beserta skornya.
    scores: HashMap<String, f32>,
    /// Panjang piece terpanjang (dalam karakter), untuk membatasi pencarian.
    max_len: usize,
}

impl SentencePiece {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Gagal membaca {}: {e}", path.display()))?;
        Self::from_bytes(&bytes)
    }

    /// Baca `ModelProto` SentencePiece (format protobuf):
    /// field 1 = daftar piece (teks, skor, jenis), field 2 = TrainerSpec (berisi jenis model).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut pieces = Vec::new();
        let mut scores = HashMap::new();
        let mut model_type = MODEL_UNIGRAM; // nilai default di protobuf
        let mut r = Reader { buf: bytes, pos: 0 };
        while !r.done() {
            match r.key()? {
                (1, 2) => {
                    let mut p = Reader { buf: r.bytes()?, pos: 0 };
                    let (mut text, mut score, mut kind) = (String::new(), 0.0f32, TYPE_NORMAL);
                    while !p.done() {
                        match p.key()? {
                            (1, 2) => {
                                text = String::from_utf8(p.bytes()?.to_vec()).map_err(|_| "Piece bukan UTF-8")?
                            }
                            (2, 5) => score = f32::from_le_bytes(p.fixed::<4>()?),
                            (3, 0) => kind = p.varint()?,
                            (_, w) => p.skip(w)?,
                        }
                    }
                    if kind == TYPE_NORMAL || kind == TYPE_USER_DEFINED {
                        scores.insert(text.clone(), score);
                    }
                    pieces.push(text);
                }
                (2, 2) => {
                    let mut t = Reader { buf: r.bytes()?, pos: 0 };
                    while !t.done() {
                        match t.key()? {
                            (3, 0) => model_type = t.varint()?,
                            (_, w) => t.skip(w)?,
                        }
                    }
                }
                (_, w) => r.skip(w)?,
            }
        }
        if model_type != MODEL_UNIGRAM {
            return Err(format!("Jenis model SentencePiece {model_type} belum didukung (hanya Unigram)"));
        }
        if scores.is_empty() {
            return Err("bpe.model tidak berisi piece".into());
        }
        let max_len = scores.keys().map(|p| p.chars().count()).max().unwrap_or(1);
        Ok(Self { pieces, scores, max_len })
    }

    pub fn pieces(&self) -> &[String] {
        &self.pieces
    }

    /// Teks bebas -> token, misalnya "hey siri" -> ["▁HE", "Y", "▁S", "I", "RI"].
    /// Model dilatih dengan huruf besar, jadi teks diubah ke huruf besar dulu.
    pub fn encode(&self, text: &str) -> Result<Vec<String>, String> {
        let upper = text.to_uppercase();
        let words: Vec<&str> = upper.split_whitespace().collect();
        if words.is_empty() {
            return Err("Wake word kosong".into());
        }
        let mut out = Vec::new();
        for word in words {
            out.extend(self.encode_word(word)?);
        }
        Ok(out)
    }

    /// Viterbi: `best[i]` = skor tertinggi untuk memecah `i` karakter pertama.
    fn encode_word(&self, word: &str) -> Result<Vec<String>, String> {
        let chars: Vec<char> = std::iter::once(WORD_START).chain(word.chars()).collect();
        let n = chars.len();
        let mut best = vec![f32::NEG_INFINITY; n + 1];
        let mut from = vec![0usize; n + 1];
        best[0] = 0.0;
        for end in 1..=n {
            for start in end.saturating_sub(self.max_len)..end {
                if best[start] == f32::NEG_INFINITY {
                    continue;
                }
                let piece: String = chars[start..end].iter().collect();
                if let Some(&score) = self.scores.get(&piece) {
                    let total = best[start] + score;
                    if total > best[end] {
                        best[end] = total;
                        from[end] = start;
                    }
                }
            }
            if best[end] == f32::NEG_INFINITY && end > 1 {
                return Err(format!("Karakter \"{}\" tidak dikenal model (pakai huruf A–Z saja)", chars[end - 1]));
            }
        }
        if best[n] == f32::NEG_INFINITY {
            return Err(format!("Kata \"{word}\" tidak bisa dipecah oleh model"));
        }
        // Telusuri balik dari akhir kata.
        let mut out = Vec::new();
        let mut end = n;
        while end > 0 {
            let start = from[end];
            out.push(chars[start..end].iter().collect());
            end = start;
        }
        out.reverse();
        Ok(out)
    }
}

/// Pembaca protobuf minimal (cukup untuk `bpe.model`).
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn done(&self) -> bool {
        self.pos >= self.buf.len()
    }

    fn varint(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *self.buf.get(self.pos).ok_or("bpe.model terpotong")?;
            self.pos += 1;
            v |= ((b & 0x7f) as u64) << shift;
            if b < 0x80 {
                return Ok(v);
            }
        }
        Err("varint terlalu panjang".into())
    }

    fn key(&mut self) -> Result<(u64, u64), String> {
        let k = self.varint()?;
        Ok((k >> 3, k & 7))
    }

    fn bytes(&mut self) -> Result<&'a [u8], String> {
        let len = self.varint()? as usize;
        let end = self.pos.checked_add(len).filter(|&e| e <= self.buf.len()).ok_or("bpe.model terpotong")?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let s = self.buf.get(self.pos..self.pos + N).ok_or("bpe.model terpotong")?;
        self.pos += N;
        Ok(s.try_into().unwrap())
    }

    fn skip(&mut self, wire: u64) -> Result<(), String> {
        match wire {
            0 => self.varint().map(|_| ()),
            1 => self.fixed::<8>().map(|_| ()),
            2 => self.bytes().map(|_| ()),
            5 => self.fixed::<4>().map(|_| ()),
            w => Err(format!("Format protobuf tidak didukung (wire type {w})")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn model_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/kws")
    }

    fn tokenizer() -> Option<SentencePiece> {
        let path = model_dir().join("bpe.model");
        if !path.is_file() {
            eprintln!("Lewati tes: {} belum ada", path.display());
            return None;
        }
        Some(SentencePiece::from_file(&path).unwrap())
    }

    #[test]
    fn urutan_piece_sama_dengan_tokens_txt() {
        let Some(t) = tokenizer() else { return };
        let tokens = std::fs::read_to_string(model_dir().join("tokens.txt")).unwrap();
        for line in tokens.lines() {
            let (piece, id) = line.rsplit_once(' ').unwrap();
            let id: usize = id.parse().unwrap();
            assert_eq!(t.pieces()[id], piece, "id {id}");
        }
    }

    /// Contoh resmi dari folder model (keywords_raw.txt -> keywords.txt dan test_keywords.txt).
    #[test]
    fn hasil_sama_dengan_contoh_resmi() {
        let Some(t) = tokenizer() else { return };
        let contoh = [
            ("HELLO WORLD", "▁HE LL O ▁WORLD"),
            ("HI GOOGLE", "▁HI ▁GO O G LE"),
            ("HEY SIRI", "▁HE Y ▁S I RI"),
            ("ALEXA", "▁A LE X A"),
            ("LOVE AND PEACE", "▁LOVE ▁AND ▁P E A CE"),
            ("PLAY MUSIC", "▁PLAY ▁MU S IC"),
            ("GO HOME", "▁GO ▁HOME"),
            ("HAPPY NEW YEAR", "▁HA PP Y ▁NEW ▁YEAR"),
            ("MERRY CHRISTMAS", "▁ME R RY ▁ CH R IST MA S"),
            ("LIGHT UP", "▁ L IGHT ▁UP"),
            ("LOVELY CHILD", "▁LOVE LY ▁CHI L D"),
            ("FOREVER", "▁FOR E VER"),
        ];
        for (teks, harapan) in contoh {
            assert_eq!(t.encode(teks).unwrap().join(" "), harapan, "{teks}");
        }
        assert_eq!(t.encode("  hey   siri ").unwrap().join(" "), "▁HE Y ▁S I RI");
        assert!(t.encode("halo!").is_err());
    }
}
