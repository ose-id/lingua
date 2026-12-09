# Model wake word (sherpa-onnx keyword spotting)

File model di folder ini tidak masuk git. Sumbernya rilis resmi sherpa-onnx:
https://github.com/k2-fsa/sherpa-onnx/releases/tag/kws-models

Arsip: `sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2` (17,6 MB, diunduh 2026-12-09,
SHA-256 `f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a`). Lisensi Apache 2.0.

Dari arsip itu hanya 5 file yang dipakai:

| File | SHA-256 |
|---|---|
| `encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx` | `1e721676515bcd42a186979733981213c66c80db680e1cc582dfedf3be76e678` |
| `decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx` | `e40ff43297abe815e8898494c17e71bba2152d9d40fa3eb803f75d0f7533329a` |
| `joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx` | `eae9da0c7e1e6c6a3f4cc42d167899c388f6c6701b94cb96320e4f55df79624c` |
| `tokens.txt` | `fd2ded4050a55d2b1578870ba8697d02371980217806b7558bd0a5cc60f3ba53` |
| `bpe.model` | `c8a2a0129c4ab8e463164c142f82d25649661b122c8cd0b7aab5c9e80b90ad24` |

Cara memasang ulang (PowerShell, dari folder `src-tauri`):

```powershell
$url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2"
Invoke-WebRequest $url -OutFile $env:TEMP\kws.tar.bz2
tar -xjf $env:TEMP\kws.tar.bz2 -C $env:TEMP
$m = "$env:TEMP\sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01"
Copy-Item "$m\*.int8.onnx", "$m\tokens.txt", "$m\bpe.model" resources\kws\
```

Catatan: meski bernama `bpe.model`, tokenizer model ini berjenis SentencePiece **Unigram**.
Wake word ditulis sebagai teks biasa dan diubah ke token oleh `src/sentencepiece.rs`.
