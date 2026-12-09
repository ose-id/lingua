//! Deteksi wake word secara lokal dengan keyword spotting sherpa-onnx (open source, tanpa akun).
//!
//! Wake word ditulis sebagai teks biasa (misalnya "HEY TUTOR"), lalu diubah ke token
//! oleh [`crate::sentencepiece`]. Tidak perlu training ulang saat mengganti wake word.
//!
//! Model: `sherpa-onnx-kws-zipformer-gigaspeech-3.3M` (bahasa Inggris, versi int8),
//! disimpan di `resources/kws/` (lihat README di folder itu).

use std::path::PathBuf;

use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, OnlineStream};

use crate::sentencepiece::SentencePiece;

pub const SAMPLE_RATE: u32 = 16_000;
pub const ENCODER: &str = "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx";
pub const DECODER: &str = "decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx";
pub const JOINER: &str = "joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx";
pub const TOKENS: &str = "tokens.txt";
pub const BPE_MODEL: &str = "bpe.model";

pub struct Config {
    /// Folder berisi file model (`resources/kws`).
    pub model_dir: PathBuf,
    /// Wake word dalam teks biasa, misalnya `["HEY TUTOR"]`. Boleh lebih dari satu.
    pub keywords: Vec<String>,
    /// Ambang deteksi 0..1. Makin tinggi, makin jarang salah deteksi tapi makin sering terlewat.
    pub threshold: f32,
    /// Bonus skor untuk token wake word. Makin tinggi, makin mudah terdeteksi.
    pub score: f32,
    /// Thread CPU. Satu thread sudah cukup untuk model sekecil ini.
    pub num_threads: i32,
}

/// Hasil tokenisasi satu wake word, berguna untuk ditampilkan di log/pengaturan.
pub struct Keyword {
    pub text: String,
    pub tokens: Vec<String>,
}

pub struct WakeWord {
    // Urutan field = urutan drop: stream dilepas sebelum spotter yang membuatnya.
    stream: OnlineStream,
    spotter: KeywordSpotter,
    pub keywords: Vec<Keyword>,
}

impl WakeWord {
    pub fn new(cfg: &Config) -> Result<Self, String> {
        let file = |name: &str| -> Result<String, String> {
            let p = cfg.model_dir.join(name);
            if !p.is_file() {
                return Err(format!("File model tidak ditemukan: {}", p.display()));
            }
            p.to_str().map(String::from).ok_or_else(|| format!("Path bukan UTF-8: {}", p.display()))
        };

        let sp = SentencePiece::from_file(cfg.model_dir.join(BPE_MODEL).as_path())?;
        let mut keywords = Vec::new();
        let mut lines = Vec::new();
        for text in &cfg.keywords {
            let tokens = sp.encode(text).map_err(|e| format!("Wake word \"{text}\": {e}"))?;
            // Format baris sherpa-onnx: token... :skor #ambang @nama_tampilan
            let display = text.split_whitespace().collect::<Vec<_>>().join("_").to_uppercase();
            lines.push(format!("{} :{} #{} @{display}", tokens.join(" "), cfg.score, cfg.threshold));
            keywords.push(Keyword { text: display.replace('_', " "), tokens });
        }
        if lines.is_empty() {
            return Err("Minimal satu wake word".into());
        }

        let mut config = KeywordSpotterConfig::default();
        config.model_config.transducer.encoder = Some(file(ENCODER)?);
        config.model_config.transducer.decoder = Some(file(DECODER)?);
        config.model_config.transducer.joiner = Some(file(JOINER)?);
        config.model_config.tokens = Some(file(TOKENS)?);
        config.model_config.provider = Some("cpu".into());
        config.model_config.num_threads = cfg.num_threads;
        config.keywords_threshold = cfg.threshold;
        config.keywords_score = cfg.score;
        config.keywords_buf = Some(lines.join("\n") + "\n");

        let spotter = KeywordSpotter::create(&config).ok_or(
            "sherpa-onnx gagal memuat model. Pastikan file di resources/kws utuh (lihat README di sana)",
        )?;
        let stream = spotter.create_stream();
        Ok(Self { stream, spotter, keywords })
    }

    /// Masukkan audio 16 kHz mono i16 (panjang bebas). Mengembalikan wake word yang terdeteksi.
    pub fn process(&mut self, pcm: &[i16]) -> Option<String> {
        let samples: Vec<f32> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
        self.process_f32(&samples)
    }

    /// Sama dengan [`process`](Self::process), untuk sampel f32 (-1..1).
    pub fn process_f32(&mut self, samples: &[f32]) -> Option<String> {
        self.stream.accept_waveform(SAMPLE_RATE as i32, samples);
        let mut found = None;
        while self.spotter.is_ready(&self.stream) {
            self.spotter.decode(&self.stream);
            if let Some(result) = self.spotter.get_result(&self.stream) {
                if !result.keyword.is_empty() {
                    // Mulai ulang supaya satu ucapan tidak terdeteksi dua kali.
                    self.spotter.reset(&self.stream);
                    found = Some(result.keyword.replace('_', " "));
                }
            }
        }
        found
    }
}
