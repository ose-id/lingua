<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

// Jendela pengaturan: dibuka dari menu avatar melayang. Menutup jendela ini tidak menghentikan pendengar.
import { emit } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";
import { BAHASA, BAHASA_TERJEMAHAN, BAWAAN as bawaan, EVENT_AVATAR, EVENT_PENGATURAN, labelBahasa, muat, muatAvatar, simpan, simpanAvatar, sudahDimulai, terapkan } from "./pengaturan.js";
import { EVENT_PEMAKAIAN, jamReset, muatPemakaian, ringkas, totalToken } from "./pemakaian.js";
import { pakaiPosisiAi } from "./posisiAi.js";
import Ikon from "./Ikon.vue";
import KartuKoreksi from "./KartuKoreksi.vue";
import TeksAi from "./TeksAi.vue";

const LEVEL = ["A1", "A2", "B1", "B2", "C1", "C2"];
// Sebagian nama suara bawaan Gemini (daftar resmi bisa berubah; nama lain boleh diketik).
const SUARA = ["Kore", "Puck", "Charon", "Fenrir", "Leda", "Orus", "Aoede", "Zephyr"];
const pengaturan = ref(muat());
const avatar = ref(muatAvatar());
const kataTeks = ref(pengaturan.value.kata.join("\n"));
const stopTeks = ref(pengaturan.value.kata_stop.join("\n"));
const daftarMic = ref([]);

// ---- Tab ----
const TAB = [
  { id: "obrolan", label: "Obrolan", ikon: "terjemahan" },
  { id: "koreksi", label: "Koreksi", ikon: "koreksi" },
  { id: "belajar", label: "Belajar", ikon: "bahasa" },
  { id: "suara", label: "Suara", ikon: "mik" },
  { id: "aplikasi", label: "Aplikasi", ikon: "pengaturan" },
];
const TAB_PENGATURAN = ["belajar", "suara", "aplikasi"];
const tab = ref("obrolan");
const elIsi = ref(null);
async function bukaTab(id) {
  tab.value = id;
  await nextTick();
  elIsi.value?.scrollTo(0, 0);
  if (id === "obrolan") gulirPercakapan(); // tidak bisa digulir selama tab-nya tersembunyi
}
function pindahTab(e) {
  const langkah = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (!langkah) return;
  const i = TAB.findIndex((t) => t.id === tab.value);
  bukaTab(TAB[(i + langkah + TAB.length) % TAB.length].id);
  document.getElementById(`tab-${tab.value}`)?.focus();
}

// ---- Perubahan yang belum diterapkan ----
// `tersimpan` = isi localStorage. Batas token tidak dihitung karena langsung disimpan sendiri.
const tersimpan = ref(muat());
const sama = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const berubah = computed(() => {
  const form = { ...pengaturan.value, kata: baris(kataTeks.value), kata_stop: baris(stopTeks.value) };
  return Object.keys(bawaan).some((k) => k !== "batas_token_harian" && !sama(form[k], tersimpan.value[k]));
});
/** Ambil nilai yang diubah dari tempat lain (menu avatar) tanpa menimpa isian yang belum diterapkan. */
function samakan() {
  const baru = muat();
  for (const k in baru) if (!sama(baru[k], tersimpan.value[k])) pengaturan.value[k] = baru[k];
  tersimpan.value = baru;
}

// ---- Pemakaian token (dicatat oleh jendela melayang) ----
const pemakaian = ref(muatPemakaian());
const tokenSesi = ref(0);
const persenToken = computed(() => {
  const b = pengaturan.value.batas_token_harian;
  return b > 0 ? Math.min(100, (totalToken(pemakaian.value) / b) * 100) : 0;
});
function simpanBatas() {
  const b = Math.max(0, Math.round(Number(pengaturan.value.batas_token_harian) || 0));
  pengaturan.value.batas_token_harian = b;
  simpan({ ...muat(), batas_token_harian: b });
  emit(EVENT_PENGATURAN);
}

// ---- Keadaan dari backend ----
const status = ref({ keadaan: "berhenti", mode: "siaga", pesan: "", mic: "", kata: [], diam_detik: 15 });
const level = ref({ db: -96, lantai: -96, diam: 0, ai: false, overrun: 0 });
const riwayat = ref([]);
// Percakapan obrolan terakhir: [{ peran: "pengguna" | "ai", teks, selesai, disela }]
const percakapan = ref([]);
const sesiGemini = ref(""); // "" | "menyambung" | "tersambung"
const elPercakapan = ref(null);

const aktif = computed(() => ["memuat", "mendengarkan"].includes(status.value.keadaan));
const obrolan = computed(() => status.value.keadaan === "mendengarkan" && status.value.mode === "obrolan");
const labelStatus = computed(() => {
  if (obrolan.value) return "Mode obrolan";
  return { berhenti: "Berhenti", memuat: "Memuat model…", mendengarkan: "Siaga", bisu: "Dibisukan", game: "Dijeda", error: "Error" }[status.value.keadaan];
});
const kataWake = computed(() => status.value.kata.filter((k) => k.jenis === "wake").map((k) => k.teks));
const kataStop = computed(() => status.value.kata.filter((k) => k.jenis === "stop").map((k) => k.teks));
const sisaDetik = computed(() => Math.max(0, status.value.diam_detik - level.value.diam));
// Meteran: -60 dBFS (hening) sampai 0 dBFS (maksimum).
const persen = (db) => `${Math.min(100, Math.max(0, ((db + 60) / 60) * 100))}%`;

// ---- Aksi ----
const baris = (teks) => teks.split("\n").map((k) => k.trim()).filter(Boolean);
async function mulai() {
  const kata = baris(kataTeks.value);
  pengaturan.value = {
    ...pengaturan.value,
    kata: kata.length ? kata : bawaan.kata,
    kata_stop: baris(stopTeks.value),
  };
  kataTeks.value = pengaturan.value.kata.join("\n");
  simpan(pengaturan.value);
  tersimpan.value = muat();
  emit(EVENT_PENGATURAN);
  await terapkan(pengaturan.value);
}
const aturBisu = (bisu) => invoke("atur_bisu", { bisu });
const akhiri = () => invoke("akhiri_obrolan");

function kembalikanBawaan() {
  // Batas token langsung tersimpan saat diubah, jadi tidak ikut dikembalikan di sini.
  pengaturan.value = { ...bawaan, batas_token_harian: pengaturan.value.batas_token_harian };
  kataTeks.value = bawaan.kata.join("\n");
  stopTeks.value = bawaan.kata_stop.join("\n");
}

// Gambar avatar sendiri: dibaca jadi data URL dan disimpan di localStorage (jadi sebaiknya kecil, < 1 MB).
function pilihAvatar(e) {
  const file = e.target.files[0];
  if (!file) return;
  const baca = new FileReader();
  baca.onload = () => gantiAvatar(baca.result);
  baca.readAsDataURL(file);
}
function gantiAvatar(dataUrl) {
  try {
    simpanAvatar(dataUrl);
  } catch {
    alert("Gambar terlalu besar. Pilih gambar yang lebih kecil.");
    return;
  }
  avatar.value = dataUrl;
  emit(EVENT_AVATAR);
}

function catat(jenis, teks, waktu) {
  riwayat.value.unshift({ jenis, teks, jam: new Date(waktu).toLocaleTimeString("id-ID") });
  riwayat.value = riwayat.value.slice(0, 50);
}
const ALASAN = { stop: "kata stop", ai: "Anda minta berhenti", diam: "diam", manual: "tombol Akhiri", error: "error", kuota: "batas token" };

// Transkrip datang sepotong-sepotong: sambung ke gelembung terakhir dengan peran yang sama.
// Gelembung AI juga menyimpan potongan transkrip beserta posisi audionya (untuk sorotan kata) dan terjemahan.
const { posisi, perbarui: perbaruiPosisi } = pakaiPosisiAi();
function gelembungTerbuka(peran) {
  let b = [...percakapan.value].reverse().find((b) => b.peran === peran && !b.selesai);
  if (!b) {
    percakapan.value.push({ peran, teks: "", potongan: [], akhir: null, terjemahan: "", selesai: false, disela: false });
    b = percakapan.value.at(-1);
  }
  return b;
}
function tambahTranskrip(peran, teks, mulai) {
  const b = gelembungTerbuka(peran);
  b.teks += teks;
  if (peran === "ai") b.potongan.push({ teks, mulai });
  gulirPercakapan();
}
function tambahTerjemahan(teks) {
  const b = gelembungTerbuka("ai");
  b.terjemahan = b.terjemahan ? `${b.terjemahan} ${teks}` : teks;
  gulirPercakapan();
}
// ---- Koreksi (tersimpan di SQLite) ----
const BATAS_KOREKSI = 100;
const daftarKoreksi = ref([]);
const errorKoreksi = ref("");
function terimaKoreksi(daftar) {
  daftarKoreksi.value = [...[...daftar].reverse(), ...daftarKoreksi.value].slice(0, BATAS_KOREKSI);
  // Tempel ke ucapan pengguna yang terakhir, walaupun gilirannya sudah ditutup.
  const b = [...percakapan.value].reverse().find((b) => b.peran === "pengguna");
  if (b) b.koreksi = [...(b.koreksi ?? []), ...daftar];
  gulirPercakapan();
}
async function hapusKoreksi(k) {
  try {
    if (k.id != null) await invoke("hapus_koreksi", { id: k.id });
    daftarKoreksi.value = daftarKoreksi.value.filter((x) => x !== k);
    errorKoreksi.value = "";
  } catch (e) {
    errorKoreksi.value = String(e);
  }
}
const tanggal = (ms) => new Date(ms).toLocaleString("id-ID", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

function gulirPercakapan() {
  // Gulir ke bawah setelah tampilan diperbarui.
  requestAnimationFrame(() => elPercakapan.value?.scrollTo(0, elPercakapan.value.scrollHeight));
}
const tutupGelembung = () => percakapan.value.forEach((b) => (b.selesai = true));
const keteranganSesi = computed(() => {
  if (sesiGemini.value === "menyambung") return "Menyambung ke Gemini…";
  if (level.value.ai) return "AI sedang berbicara…";
  return "AI mendengarkan. Silakan bicara.";
});

// ---- Sambungan ke event backend ----
const lepas = [];
// ---- Pembaruan aplikasi ----
// Pemeriksaan hanya saat tombol ditekan. Paket update ditandatangani; yang tidak cocok ditolak oleh plugin.
const versiAplikasi = ref("");
// Harus shallowRef: ref() membungkus objek Update dengan Proxy, dan data privatnya (rid) jadi tidak terbaca saat dipasang.
const pembaruan = shallowRef(null);
const statusPembaruan = ref("");
const sibukPembaruan = ref(false);
async function cekPembaruan() {
  sibukPembaruan.value = true;
  statusPembaruan.value = "Memeriksa…";
  try {
    pembaruan.value = await check();
    statusPembaruan.value = pembaruan.value
      ? `Versi ${pembaruan.value.version} tersedia.`
      : "Aplikasi sudah versi terbaru.";
  } catch (e) {
    statusPembaruan.value = `Gagal memeriksa pembaruan: ${e}`;
  } finally {
    sibukPembaruan.value = false;
  }
}
async function pasangPembaruan() {
  sibukPembaruan.value = true;
  statusPembaruan.value = "Mengunduh dan memasang…";
  try {
    await pembaruan.value.downloadAndInstall();
    statusPembaruan.value = "Terpasang. Aplikasi dimulai ulang…";
    await relaunch();
  } catch (e) {
    statusPembaruan.value = `Gagal memasang pembaruan: ${e}`;
    sibukPembaruan.value = false;
  }
}

// ---- API key Gemini ----
// Kunci dikirim ke Rust saat disimpan, tapi tidak pernah dibaca kembali: tampilan hanya tahu ada/tidaknya.
const LINK_API_KEY = "https://aistudio.google.com/apikey";
const statusKunci = ref({ ada: true, sumber: "" });
const kunciBaru = ref("");
const lihatKunci = ref(false);
const pesanKunci = ref(null); // { teks, error }
async function simpanKunci() {
  try {
    statusKunci.value = await invoke("simpan_api_key", { kunci: kunciBaru.value });
    kunciBaru.value = "";
    lihatKunci.value = false;
    pesanKunci.value = { teks: "API key tersimpan. Ucapkan wake word untuk mencoba.", error: false };
  } catch (e) {
    pesanKunci.value = { teks: String(e), error: true };
  }
}
async function hapusKunci() {
  if (!confirm("Hapus API key dari komputer ini?")) return;
  try {
    statusKunci.value = await invoke("hapus_api_key");
    pesanKunci.value = { teks: "API key dihapus.", error: false };
  } catch (e) {
    pesanKunci.value = { teks: String(e), error: true };
  }
}

onMounted(async () => {
  versiAplikasi.value = await getVersion().catch(() => "");
  // Status dulu, baru dengarkan event (event sebelum tampilan siap bisa terlewat).
  status.value = await invoke("status_pendengar");
  statusKunci.value = await invoke("status_api_key");
  if (!statusKunci.value.ada) bukaTab("aplikasi"); // langsung ke kartu API key
  lepas.push(
    await listen("api-key:berubah", (e) => {
      statusKunci.value = e.payload;
      if (!e.payload.ada) bukaTab("aplikasi");
    }),
    await listen("wakeword:status", (e) => (status.value = e.payload)),
    await listen("wakeword:level", (e) => {
      level.value = e.payload;
      perbaruiPosisi(e.payload);
    }),
    await listen("wakeword:deteksi", (e) => {
      catat("mulai", `Obrolan dimulai: "${e.payload.kata}"`, e.payload.waktu);
      percakapan.value = [];
    }),
    await listen("obrolan:selesai", (e) => {
      const { alasan, kata, pesan, waktu, durasi_detik } = e.payload;
      const oleh = alasan === "stop" ? `"${kata}"` : ALASAN[alasan] ?? alasan;
      catat(alasan === "error" ? "error" : "selesai", `Obrolan selesai (${oleh}), ${Math.round(durasi_detik)} detik${pesan ? `: ${pesan}` : ""}`, waktu);
      sesiGemini.value = "";
      tutupGelembung();
    }),
    await listen("gemini:status", (e) => {
      sesiGemini.value = e.payload.keadaan;
      if (e.payload.keadaan === "menyambung") tokenSesi.value = 0;
    }),
    await listen("gemini:pemakaian", (e) => (tokenSesi.value += e.payload.masuk + e.payload.keluar)),
    await listen(EVENT_PEMAKAIAN, () => (pemakaian.value = muatPemakaian())),
    // Bahasa dan terjemahan bisa diganti dari menu avatar.
    await listen(EVENT_PENGATURAN, samakan),
    await listen("gemini:transkrip", (e) => tambahTranskrip(e.payload.peran, e.payload.teks, e.payload.mulai)),
    await listen("gemini:terjemahan", (e) => tambahTerjemahan(e.payload.teks)),
    await listen("gemini:koreksi", (e) => terimaKoreksi(e.payload)),
    await listen("gemini:giliran-selesai", (e) => {
      const ai = [...percakapan.value].reverse().find((b) => b.peran === "ai" && !b.selesai);
      if (ai) ai.akhir = e.payload.akhir;
      tutupGelembung();
    }),
    await listen("gemini:disela", () => {
      const ai = [...percakapan.value].reverse().find((b) => b.peran === "ai" && !b.selesai);
      if (ai) ai.disela = true;
      tutupGelembung();
    }),
  );
  daftarKoreksi.value = await invoke("daftar_koreksi", { batas: BATAS_KOREKSI }).catch((e) => ((errorKoreksi.value = String(e)), []));
  daftarMic.value = await invoke("daftar_mikrofon").catch(() => []);
});
onUnmounted(() => lepas.forEach((f) => f()));
</script>

<template>
  <main>
    <header>
      <h1>Lingua</h1>
      <span class="pill" :class="obrolan ? 'obrolan' : status.keadaan">{{ labelStatus }}</span>
    </header>

    <div class="tab-bar" role="tablist" aria-label="Bagian pengaturan" @keydown="pindahTab">
      <button
        v-for="t in TAB"
        :id="`tab-${t.id}`"
        :key="t.id"
        role="tab"
        :aria-selected="tab === t.id"
        aria-controls="isi-tab"
        :tabindex="tab === t.id ? 0 : -1"
        :class="{ dipilih: tab === t.id }"
        @click="bukaTab(t.id)"
      >
        <Ikon :nama="t.ikon" />
        {{ t.label }}
        <span v-if="t.id === 'aplikasi' && !statusKunci.ada" class="titik" title="API key belum diisi"></span>
      </button>
    </div>

    <div id="isi-tab" ref="elIsi" class="isi-tab" role="tabpanel" :aria-labelledby="`tab-${tab}`">
      <!-- ==== Obrolan ==== -->
      <div v-show="tab === 'obrolan'" class="halaman">
        <section class="kartu utama" :class="{ obrolan }">
          <template v-if="obrolan">
            <p class="kecil">Mode obrolan · {{ tersimpan.bahasa }} {{ tersimpan.level }}</p>
            <p class="besar">{{ keteranganSesi }}</p>
            <p class="kecil">
              Bilang <b>{{ kataStop.join(" / ") || "(tidak ada kata stop)" }}</b> atau diam
              {{ status.diam_detik }} detik untuk selesai
            </p>
            <div class="meter hitung" title="Sisa waktu sebelum obrolan selesai karena diam">
              <div class="isi" :style="{ width: `${(sisaDetik / status.diam_detik) * 100}%` }"></div>
            </div>
            <p class="info"><span>Selesai otomatis dalam {{ Math.ceil(sisaDetik) }} detik kalau tetap diam</span></p>
          </template>
          <template v-else-if="status.keadaan === 'mendengarkan'">
            <p class="kecil">Ucapkan</p>
            <p class="besar">{{ kataWake.join(" / ") }}</p>
          </template>
          <template v-else-if="status.keadaan === 'memuat'">
            <p class="besar">Memuat model…</p>
          </template>
          <template v-else-if="status.keadaan === 'error'">
            <p class="besar">Tidak bisa mendengarkan</p>
          </template>
          <template v-else-if="status.keadaan === 'bisu'">
            <p class="besar">Mikrofon dibisukan</p>
            <p class="kecil">Bisa juga dinyalakan dari menu avatar atau ikon di dekat jam.</p>
          </template>
          <template v-else-if="status.keadaan === 'game'">
            <p class="besar">Dijeda</p>
            <p class="kecil">Ada aplikasi layar penuh. Mendengarkan lagi otomatis setelah ditutup.</p>
          </template>
          <template v-else>
            <p class="besar">Tidak mendengarkan</p>
          </template>

          <div class="meter" title="Tingkat suara mikrofon. Garis tipis = perkiraan derau latar + 10 dB">
            <div class="isi" :style="{ width: aktif ? persen(level.db) : '0%' }"></div>
            <div v-if="aktif" class="batas" :style="{ left: persen(level.lantai + 10) }"></div>
          </div>
          <p class="info">
            <span>{{ aktif ? `${level.db.toFixed(1)} dBFS` : "—" }}</span>
            <span v-if="status.mic">{{ status.mic }}</span>
            <span v-if="level.overrun" class="peringatan" title="Audio mic sempat terputus karena CPU sibuk">overrun: {{ level.overrun }}</span>
          </p>
          <div class="tombol tengah">
            <button v-if="obrolan" class="primer" @click="akhiri">Akhiri obrolan</button>
            <button v-if="sudahDimulai(status.keadaan)" @click="aturBisu(status.keadaan !== 'bisu')">
              {{ status.keadaan === "bisu" ? "Nyalakan mikrofon" : "Bisukan mikrofon" }}
            </button>
            <button v-else-if="statusKunci.ada" class="primer" @click="mulai">Mulai mendengarkan</button>
            <button v-else class="primer" @click="bukaTab('aplikasi')">Isi API key dulu</button>
          </div>
        </section>

        <section v-if="status.keadaan === 'error'" class="kartu error">{{ status.pesan }}</section>

        <section v-if="percakapan.length || obrolan" class="kartu">
          <h2>Percakapan</h2>
          <p v-if="!percakapan.length" class="info">Transkrip akan muncul di sini.</p>
          <div ref="elPercakapan" class="percakapan">
            <div v-for="(b, i) in percakapan" :key="i" class="gelembung" :class="b.peran">
              <TeksAi v-if="b.peran === 'ai' && b.potongan.length" :potongan="b.potongan" :akhir="b.akhir" :posisi="posisi" />
              <template v-else-if="b.peran !== 'ai'">{{ b.teks.trim() }}</template>
              <small v-if="b.disela"> (disela)</small>
              <KartuKoreksi v-for="(k, j) in b.koreksi" :key="j" :koreksi="k" class="koreksi-ucapan" />
              <template v-if="b.terjemahan && tersimpan.terjemahan">
                <TeksAi
                  v-if="b.potongan.length"
                  class="terjemahan"
                  :potongan="[{ teks: b.terjemahan, mulai: b.potongan[0].mulai }]"
                  :akhir="b.akhir"
                  :posisi="posisi"
                />
                <p v-else class="terjemahan">{{ b.terjemahan }}</p>
              </template>
            </div>
          </div>
        </section>

        <section class="kartu">
          <h2>Riwayat <small>({{ riwayat.length }})</small></h2>
          <p v-if="!riwayat.length" class="info">Belum ada obrolan.</p>
          <ul class="riwayat">
            <li v-for="(r, i) in riwayat" :key="i" :class="r.jenis">
              <span class="jam">{{ r.jam }}</span> {{ r.teks }}
            </li>
          </ul>
        </section>
      </div>

      <!-- ==== Koreksi ==== -->
      <div v-show="tab === 'koreksi'" class="halaman">
        <section class="kartu">
          <h2>Koreksi <small>({{ daftarKoreksi.length }}{{ daftarKoreksi.length >= BATAS_KOREKSI ? " terbaru" : "" }})</small></h2>
          <p v-if="errorKoreksi" class="info salah">{{ errorKoreksi }}</p>
          <p v-else-if="!daftarKoreksi.length" class="info">Belum ada. Kesalahan tata bahasa atau pilihan kata saat mengobrol akan dicatat di sini.</p>
          <ul v-if="daftarKoreksi.length" class="daftar-koreksi">
            <li v-for="(k, i) in daftarKoreksi" :key="k.id ?? `baru-${i}`">
              <KartuKoreksi :koreksi="k">
                <button class="hapus" title="Hapus koreksi ini" aria-label="Hapus koreksi ini" @click="hapusKoreksi(k)">
                  <svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8" /></svg>
                </button>
              </KartuKoreksi>
              <small>{{ tanggal(k.waktu) }} · {{ labelBahasa(k.bahasa) }} {{ k.level }}</small>
            </li>
          </ul>
        </section>
      </div>

      <!-- ==== Belajar ==== -->
      <div v-show="tab === 'belajar'" class="halaman">
        <section class="kartu">
          <h2>Bahasa yang dilatih</h2>
          <div class="baris">
            <label>
              Bahasa
              <input v-model="pengaturan.bahasa" list="daftar-bahasa" spellcheck="false" />
              <datalist id="daftar-bahasa"><option v-for="b in BAHASA" :key="b.nama" :value="b.nama">{{ b.label }}</option></datalist>
            </label>
            <label>
              Level
              <select v-model="pengaturan.level">
                <option v-for="l in LEVEL" :key="l">{{ l }}</option>
              </select>
            </label>
          </div>
        </section>

        <section class="kartu">
          <h2>Bantuan saat mengobrol</h2>
          <label class="centang">
            <input type="checkbox" v-model="pengaturan.terjemahan" />
            Tampilkan terjemahan ucapan AI
          </label>
          <label class="centang">
            <input type="checkbox" v-model="pengaturan.koreksi" />
            Catat dan tampilkan koreksi
            <small>(tata bahasa dan pilihan kata)</small>
          </label>
          <label>
            Bahasa terjemahan dan penjelasan koreksi
            <input
              v-model="pengaturan.bahasa_terjemahan"
              list="daftar-bahasa-terjemahan"
              spellcheck="false"
              :disabled="!pengaturan.terjemahan && !pengaturan.koreksi"
            />
            <datalist id="daftar-bahasa-terjemahan">
              <option v-for="b in BAHASA_TERJEMAHAN" :key="b.nama" :value="b.nama">{{ b.label }}</option>
            </datalist>
          </label>
        </section>
      </div>

      <!-- ==== Suara ==== -->
      <div v-show="tab === 'suara'" class="halaman">
        <section class="kartu">
          <h2>Perangkat</h2>
          <label>
            Mikrofon
            <select v-model="pengaturan.mic">
              <option value="">Default Windows</option>
              <option v-for="m in daftarMic" :key="m" :value="m">{{ m }}</option>
            </select>
          </label>
          <label>
            Suara AI keluar lewat
            <select v-model="pengaturan.keluaran">
              <option value="otomatis">Otomatis{{ pengaturan.keluaran === "otomatis" && status.keluaran ? ` (terdeteksi: ${status.keluaran})` : "" }}</option>
              <option value="speaker">Speaker</option>
              <option value="headphone">Headphone</option>
            </select>
            <small>
              Lewat speaker, Anda tidak bisa menyela AI: mikrofon ditahan supaya ucapannya tidak terpotong. Kalau headphone
              terdeteksi sebagai speaker, pilih Headphone.
            </small>
          </label>
          <label>
            Suara AI
            <input v-model="pengaturan.suara" list="daftar-suara" spellcheck="false" />
            <datalist id="daftar-suara"><option v-for="v in SUARA" :key="v" :value="v" /></datalist>
          </label>
        </section>

        <section class="kartu">
          <h2>Memulai dan mengakhiri</h2>
          <label>
            Wake word <small>(bahasa Inggris, huruf A–Z, satu per baris)</small>
            <textarea v-model="kataTeks" rows="2" spellcheck="false"></textarea>
          </label>
          <label>
            Selesai kalau diam: <b>{{ pengaturan.diam_detik }} detik</b>
            <input type="range" min="5" max="60" step="1" v-model.number="pengaturan.diam_detik" />
          </label>
          <details>
            <summary>Lanjutan</summary>
            <label>
              Ambang wake word: <b>{{ pengaturan.ambang.toFixed(2) }}</b>
              <small>(naikkan kalau sering salah deteksi)</small>
              <input type="range" min="0.05" max="0.9" step="0.05" v-model.number="pengaturan.ambang" />
            </label>
            <label>
              Skor wake word: <b>{{ pengaturan.skor.toFixed(1) }}</b>
              <small>(naikkan kalau sering terlewat)</small>
              <input type="range" min="0.5" max="3" step="0.1" v-model.number="pengaturan.skor" />
            </label>
            <label>
              Kata stop cadangan
              <small>(satu per baris. Cara utama: bilang saja ke AI, misalnya "stop", "goodbye", atau "udah dulu ya")</small>
              <textarea v-model="stopTeks" rows="1" spellcheck="false"></textarea>
            </label>
            <ul v-if="status.kata.length" class="token">
              <li v-for="k in status.kata" :key="k.teks">
                <small>{{ k.jenis === "stop" ? "stop" : "wake" }}</small> <b>{{ k.teks }}</b> → {{ k.token }}
              </li>
            </ul>
          </details>
        </section>
      </div>

      <!-- ==== Aplikasi ==== -->
      <div v-show="tab === 'aplikasi'" class="halaman">
        <section class="kartu kunci" :class="{ kosong: !statusKunci.ada }">
          <h2>API key Gemini</h2>
          <p v-if="!statusKunci.ada" class="wajib">Wajib diisi dulu. Sebelum ada API key, aplikasi tidak mendengarkan dan tidak bisa dipakai.</p>
          <p class="info">
            <template v-if="statusKunci.sumber === 'pengaturan'">Tersimpan di komputer ini. Isi di bawah untuk menggantinya.</template>
            <template v-else-if="statusKunci.sumber === 'env'">Memakai <code>GEMINI_API_KEY</code> dari file <code>.env</code> (mode pengembangan).</template>
            <template v-else>Belum diisi. Tutor butuh API key Gemini milik Anda sendiri untuk bisa mengobrol.</template>
          </p>
          <ol v-if="!statusKunci.ada" class="langkah">
            <li>Buka <a href="#" @click.prevent="openUrl(LINK_API_KEY)">Google AI Studio</a> dan masuk dengan akun Google.</li>
            <li>Klik <b>Create API key</b>, lalu salin kuncinya.</li>
            <li>Tempel di kolom bawah ini, lalu klik <b>Simpan</b>.</li>
          </ol>
          <div class="baris-kunci">
            <input
              v-model="kunciBaru"
              :type="lihatKunci ? 'text' : 'password'"
              placeholder="Tempel API key di sini"
              aria-label="API key Gemini"
              autocomplete="off"
              spellcheck="false"
              @keydown.enter="simpanKunci"
            />
            <button
              type="button"
              class="mata"
              :title="lihatKunci ? 'Sembunyikan' : 'Tampilkan'"
              :aria-label="lihatKunci ? 'Sembunyikan API key' : 'Tampilkan API key'"
              @click="lihatKunci = !lihatKunci"
            >
              <Ikon :nama="lihatKunci ? 'mata-tutup' : 'mata'" />
            </button>
            <button class="primer" :disabled="!kunciBaru.trim()" @click="simpanKunci">Simpan</button>
          </div>
          <p v-if="pesanKunci" class="info" :class="{ salah: pesanKunci.error }">{{ pesanKunci.teks }}</p>
          <p class="info kecil">
            <a href="#" @click.prevent="openUrl(LINK_API_KEY)">Buat atau lihat API key di Google AI Studio</a>
            <template v-if="statusKunci.sumber === 'pengaturan'">
              · <a href="#" @click.prevent="hapusKunci">Hapus dari komputer ini</a>
            </template>
            <br />
            Disimpan di folder data aplikasi (<code>%APPDATA%\com.tutorbahasa.desktop</code>) dan tidak pernah ditampilkan lagi.
            Pemakaian dihitung ke kuota akun Google pemilik kunci.
          </p>
        </section>

        <section class="kartu">
          <h2>Pembaruan <small>(versi {{ versiAplikasi || "?" }})</small></h2>
          <p class="info kiri">{{ statusPembaruan || "Periksa apakah ada versi baru di GitHub." }}</p>
          <div class="tombol">
            <button v-if="!pembaruan" :disabled="sibukPembaruan" @click="cekPembaruan">Periksa pembaruan</button>
            <button v-else class="primer" :disabled="sibukPembaruan" @click="pasangPembaruan">Pasang versi {{ pembaruan.version }}</button>
          </div>
        </section>

        <section class="kartu">
          <h2>Pemakaian token <small>(hari ini, reset pukul {{ jamReset() }})</small></h2>
          <p class="angka-token">
            <b>{{ totalToken(pemakaian).toLocaleString("id-ID") }}</b>
            <template v-if="pengaturan.batas_token_harian > 0"> / {{ pengaturan.batas_token_harian.toLocaleString("id-ID") }}</template>
            token
          </p>
          <div v-if="pengaturan.batas_token_harian > 0" class="meter">
            <div class="isi" :class="{ hampir: persenToken >= 80 }" :style="{ width: `${persenToken}%` }"></div>
          </div>
          <p class="info">
            <span>Masuk {{ ringkas(pemakaian.masuk) }}</span>
            <span>Keluar {{ ringkas(pemakaian.keluar) }}</span>
            <span>{{ pemakaian.sesi }} sesi</span>
            <span v-if="obrolan || tokenSesi">Sesi ini {{ ringkas(tokenSesi) }}</span>
          </p>
          <label>
            Batas token harian <small>(0 = tanpa batas; langsung tersimpan)</small>
            <input type="number" min="0" step="100000" v-model.number="pengaturan.batas_token_harian" @change="simpanBatas" />
            <small>
              Kalau tercapai, obrolan dihentikan dan wake word ditolak. Obrolan panjang makin boros karena seluruh riwayatnya dihitung
              ulang tiap giliran. Limit akun Anda ada di AI Studio → Rate Limit.
            </small>
          </label>
        </section>

        <section class="kartu">
          <h2>Lainnya</h2>
          <div class="avatar-atur">
            <img :src="avatar || '/logo.svg'" alt="Avatar" class="pratinjau" />
            <div class="avatar-isi">
              <span class="judul-kecil">Gambar avatar <small>(PNG/JPG, dipotong bulat)</small></span>
              <div class="baris-file">
                <input type="file" accept="image/*" aria-label="Pilih gambar avatar" @change="pilihAvatar" />
                <button type="button" class="bawaan-avatar" :disabled="!avatar" @click="gantiAvatar('')">Pakai bawaan</button>
              </div>
              <small class="kecil">{{ avatar ? "Memakai gambar sendiri." : "Memakai logo aplikasi." }}</small>
            </div>
          </div>
          <label class="centang">
            <input type="checkbox" v-model="pengaturan.mode_game" />
            Mode game: berhenti mendengarkan saat ada aplikasi layar penuh
            <small>(termasuk video; obrolan yang sedang berjalan tidak diputus)</small>
          </label>
          <label>
            Model Gemini
            <input v-model="pengaturan.model" spellcheck="false" />
          </label>
        </section>
      </div>
    </div>

    <!-- Tetap terlihat di semua tab yang punya pengaturan, dan di tab lain selama ada perubahan yang belum diterapkan. -->
    <footer v-if="TAB_PENGATURAN.includes(tab) || berubah" class="kaki">
      <small :class="{ peringatan: berubah }" role="status">{{ berubah ? "Ada perubahan yang belum diterapkan" : "Semua perubahan sudah diterapkan" }}</small>
      <button title="Mengisi semua tab dengan nilai bawaan. Baru berlaku setelah Terapkan." @click="kembalikanBawaan">Bawaan</button>
      <button :class="{ primer: berubah || !sudahDimulai(status.keadaan) }" :disabled="!statusKunci.ada" :title="statusKunci.ada ? '' : 'Isi API key Gemini dulu'" @click="mulai">
        {{ sudahDimulai(status.keadaan) ? "Terapkan" : "Mulai" }}
      </button>
    </footer>
  </main>
</template>

<style>
:root {
  font-family: "Segoe UI", system-ui, sans-serif;
  font-size: 15px;
  line-height: 1.45;
  color-scheme: light dark;
  --latar: #f4f5f7;
  --kartu: #ffffff;
  --teks: #1d2433;
  --redup: #667085;
  --garis: #dde1e8;
  --aksen: #2f6fed;
  --hijau: #1f9d55;
  --merah: #d14343;
  --kuning: #b7791f;
  /* Latar halaman diatur di main.js (jendela pengaturan mandiri) atau .panel di Melayang.vue. Tidak boleh di :root:
     stylesheet ini ikut dimuat jendela melayang yang harus tetap transparan. */
  color: var(--teks);
}
@media (prefers-color-scheme: dark) {
  :root {
    --latar: #16181d;
    --kartu: #20232a;
    --teks: #e6e8ec;
    --redup: #98a0ad;
    --garis: #343842;
    --aksen: #5b8cff;
    --hijau: #3ccf7a;
    --merah: #ff6b6b;
    --kuning: #f0b44c;
  }
}
* {
  box-sizing: border-box;
}
body {
  margin: 0;
}
</style>

<style scoped>
/* Judul, tab, dan kaki diam di tempat; hanya .isi-tab yang bergulir. */
main {
  max-width: 640px;
  height: 100%;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
}
header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px 48px 8px 16px; /* kanan: tempat tombol tutup panel */
}
.tab-bar {
  display: flex;
  padding: 0 8px;
  border-bottom: 1px solid var(--garis);
}
.tab-bar button {
  position: relative;
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  padding: 7px 2px 8px;
  border: 0;
  border-bottom: 2px solid transparent;
  border-radius: 6px 6px 0 0;
  background: none;
  color: var(--redup);
  font-size: 12.5px;
}
.tab-bar button:hover {
  color: var(--teks);
}
.tab-bar button.dipilih {
  color: var(--aksen);
  border-bottom-color: var(--aksen);
  font-weight: 600;
}
button:focus-visible,
summary:focus-visible {
  outline: 2px solid var(--aksen);
  outline-offset: -2px;
}
.titik {
  position: absolute;
  top: 5px;
  left: calc(50% + 9px);
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--merah);
}
.isi-tab {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 12px;
  scrollbar-width: thin;
}
.halaman {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.kaki {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  border-top: 1px solid var(--garis);
  background: var(--kartu);
}
.kaki small {
  flex: 1;
}
.kaki small.peringatan {
  color: var(--kuning);
}
.tombol.tengah {
  justify-content: center;
  margin-top: 12px;
}
.info.kiri {
  display: block;
  margin: 0 0 8px;
}
details summary {
  cursor: pointer;
  color: var(--redup);
}
details[open] summary {
  margin-bottom: 10px;
}
label b + small {
  margin-left: 4px;
}
.kartu > label:last-child {
  margin-bottom: 0;
}
.mata {
  display: flex;
  padding: 8px 10px;
}
h1 {
  font-size: 1.3rem;
  margin: 0;
}
h2 {
  font-size: 1rem;
  margin: 0 0 8px;
}
small {
  color: var(--redup);
  font-weight: normal;
}
.pill {
  padding: 2px 10px;
  border-radius: 999px;
  font-size: 0.85rem;
  border: 1px solid var(--garis);
  color: var(--redup);
}
.pill.mendengarkan {
  color: var(--hijau);
  border-color: var(--hijau);
}
.pill.memuat {
  color: var(--kuning);
  border-color: var(--kuning);
}
.pill.error {
  color: var(--merah);
  border-color: var(--merah);
}
.kunci .info {
  display: block;
  text-align: left;
}
.kartu.kunci.kosong {
  border-color: var(--aksen);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--aksen) 25%, transparent);
}
.wajib {
  margin: 4px 0 8px;
  padding: 8px 10px;
  border-radius: 6px;
  background: #fff6db;
  color: #7a4b00;
  font-weight: 500;
}
@media (prefers-color-scheme: dark) {
  .wajib {
    background: #3a2f14;
    color: #ffd27a;
  }
}
.langkah {
  margin: 6px 0 10px;
  padding-left: 20px;
  line-height: 1.6;
}
.baris-kunci {
  display: flex;
  gap: 6px;
  align-items: center;
}
.baris-kunci input {
  flex: 1;
  margin-top: 0;
  font: inherit;
  padding: 6px 8px;
  border-radius: 6px;
  border: 1px solid var(--garis);
  background: var(--latar);
  color: var(--teks);
}
.baris-kunci button {
  flex: none;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
.info.salah {
  color: #d92d20;
}
.info.kecil {
  font-size: 12.5px;
  margin-top: 8px;
}
a {
  color: var(--aksen);
}
.kartu {
  background: var(--kartu);
  border: 1px solid var(--garis);
  border-radius: 10px;
  padding: 14px;
}
.utama {
  text-align: center;
  transition: border-color 0.2s, box-shadow 0.2s;
}
.utama.obrolan {
  border-color: var(--hijau);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--hijau) 30%, transparent);
}
.besar {
  font-size: 1.6rem;
  font-weight: 600;
  margin: 4px 0;
}
.obrolan .besar {
  color: var(--hijau);
}
.pill.obrolan {
  color: #fff;
  background: var(--hijau);
  border-color: var(--hijau);
}
.meter {
  position: relative;
}
.meter .batas {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 2px;
  background: var(--kuning);
}
.meter.hitung .isi {
  background: var(--hijau);
}
.riwayat li.mulai {
  color: var(--hijau);
}
.riwayat li.error {
  color: var(--merah);
}
.percakapan {
  max-height: 260px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.gelembung {
  margin: 0;
  padding: 6px 10px;
  border-radius: 10px;
  max-width: 85%;
  white-space: pre-wrap;
}
.gelembung.pengguna {
  align-self: flex-end;
  background: color-mix(in srgb, var(--aksen) 18%, var(--kartu));
}
.gelembung.ai {
  align-self: flex-start;
  background: var(--latar);
  border: 1px solid var(--garis);
}
.gelembung .terjemahan {
  margin: 4px 0 0;
  padding-top: 4px;
  border-top: 1px solid var(--garis);
  font-size: 13px;
  font-style: italic;
  color: var(--redup);
}
.koreksi-ucapan {
  margin-top: 6px;
  padding-top: 6px;
  border-top: 1px solid var(--garis);
  font-size: 13.5px;
}
.daftar-koreksi {
  list-style: none;
  margin: 0;
  padding: 0;
}
.daftar-koreksi li {
  padding: 8px 0;
  border-bottom: 1px solid var(--garis);
}
.daftar-koreksi li:last-child {
  border-bottom: 0;
}
.hapus {
  flex: none;
  padding: 4px;
  border: 0;
  background: none;
  color: var(--redup);
  line-height: 0;
}
.hapus:hover {
  color: var(--merah);
}
.hapus svg {
  width: 14px;
  height: 14px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
}
.angka-token {
  margin: 0 0 6px;
  font-size: 18px;
}
.meter .isi.hampir {
  background: var(--kuning);
}
input[type="number"] {
  display: block;
  width: 100%;
  margin-top: 4px;
  font: inherit;
  padding: 6px 8px;
  border-radius: 6px;
  border: 1px solid var(--garis);
  background: var(--latar);
  color: var(--teks);
}
.avatar-atur {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 14px;
}
.avatar-atur .pratinjau {
  flex: none;
  width: 56px;
  height: 56px;
  border-radius: 50%;
  object-fit: cover;
  box-shadow: 0 1px 4px rgb(0 0 0 / 0.3);
}
.avatar-isi {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.judul-kecil {
  font-weight: 500;
}
.baris-file {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.baris-file input[type="file"] {
  min-width: 0;
  flex: 1;
  font-size: 13px;
}
.bawaan-avatar {
  flex: none;
  white-space: nowrap;
  padding: 6px 12px;
}
.baris {
  display: grid;
  grid-template-columns: 2fr 1fr;
  gap: 8px;
}
input:not([type]),
input[type="text"] {
  display: block;
  width: 100%;
  margin-top: 4px;
  font: inherit;
  padding: 6px 8px;
  border-radius: 6px;
  border: 1px solid var(--garis);
  background: var(--latar);
  color: var(--teks);
}
label.centang {
  position: relative;
  padding-left: 24px;
}
.kecil {
  color: var(--redup);
  margin: 0;
}
.meter {
  height: 10px;
  border-radius: 5px;
  background: var(--garis);
  overflow: hidden;
  margin-top: 12px;
}
.meter .isi {
  height: 100%;
  background: var(--aksen);
  transition: width 0.1s linear;
}
.info {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  justify-content: center;
  font-size: 0.82rem;
  color: var(--redup);
  margin: 6px 0 0;
}
.peringatan {
  color: var(--kuning);
}
.error {
  color: var(--merah);
  white-space: pre-wrap;
  font-size: 0.9rem;
}
.riwayat {
  list-style: none;
  padding: 0;
  margin: 0;
  max-height: 150px;
  overflow-y: auto;
}
.riwayat li {
  padding: 3px 0;
  border-bottom: 1px solid var(--garis);
}
.jam {
  color: var(--redup);
  font-variant-numeric: tabular-nums;
  margin-right: 8px;
}
label {
  display: block;
  margin-bottom: 10px;
}
textarea,
select,
input[type="range"] {
  display: block;
  width: 100%;
  margin-top: 4px;
}
textarea,
select {
  font: inherit;
  padding: 6px 8px;
  border-radius: 6px;
  border: 1px solid var(--garis);
  background: var(--latar);
  color: var(--teks);
  text-transform: uppercase;
}
select {
  text-transform: none;
}
.token {
  font-size: 0.82rem;
  color: var(--redup);
  margin: -4px 0 10px;
  padding-left: 18px;
}
.tombol {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
button {
  font: inherit;
  padding: 6px 14px;
  border-radius: 6px;
  border: 1px solid var(--garis);
  background: var(--latar);
  color: var(--teks);
  cursor: pointer;
}
button.primer {
  background: var(--aksen);
  border-color: var(--aksen);
  color: #fff;
}
label.centang input[type="checkbox"] {
  position: absolute;
  left: 0;
  top: 4px;
  width: auto;
  margin: 0;
}
</style>
