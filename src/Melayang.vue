<script setup>
// Jendela utama: avatar kecil yang melayang di atas jendela lain, dengan gelembung teks saat AI bicara.
// Klik avatar = menu beranimasi (Pengaturan, Ganti bahasa, pemakaian token). Tekan lalu geser = pindahkan jendela.
// Klik kanan = menu Windows (termasuk Keluar).
import { computed, onMounted, onUnmounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import { Menu } from "@tauri-apps/api/menu";
import { LogicalSize, PhysicalPosition } from "@tauri-apps/api/dpi";
import { availableMonitors, getCurrentWindow, primaryMonitor } from "@tauri-apps/api/window";
import {
  BAHASA,
  BAHASA_TERJEMAHAN,
  EVENT_AVATAR,
  EVENT_PENGATURAN,
  labelBahasa,
  labelTerjemahan,
  muat,
  muatAvatar,
  simpan,
  sudahDimulai,
  terapkan,
} from "./pengaturan.js";
import { EVENT_PEMAKAIAN, muatPemakaian, ringkas, simpanPemakaian, totalToken } from "./pemakaian.js";
import { pakaiPosisiAi } from "./posisiAi.js";
import TeksAi from "./TeksAi.vue";
import Ikon from "./Ikon.vue";
import KartuKoreksi from "./KartuKoreksi.vue";
import Pengaturan from "./Pengaturan.vue";

const jendela = getCurrentWindow();
const KUNCI_POSISI = "tutor-bahasa:posisi";

// ---- Keadaan ----
const status = ref({ keadaan: "berhenti", mode: "siaga", pesan: "", kata: [] });
const level = ref({ db: -96, lantai: -96, ai: false });
const sesi = ref(""); // "" | "menyambung" | "tersambung"
const avatar = ref(muatAvatar());

const aktif = computed(() => ["memuat", "mendengarkan"].includes(status.value.keadaan));
const obrolan = computed(() => status.value.keadaan === "mendengarkan" && status.value.mode === "obrolan");
const keadaanAvatar = computed(() => {
  if (["error", "bisu", "game"].includes(status.value.keadaan)) return status.value.keadaan;
  if (!aktif.value) return "berhenti";
  if (!obrolan.value) return "siaga";
  if (sesi.value === "menyambung") return "menyambung";
  return level.value.ai ? "ai" : "obrolan";
});
const judul = computed(
  () =>
    ({
      error: "Error",
      berhenti: "Tidak mendengarkan",
      bisu: "Mikrofon dibisukan",
      game: "Dijeda: ada aplikasi layar penuh",
      siaga: `Siaga: ucapkan ${status.value.kata.filter((k) => k.jenis === "wake").map((k) => k.teks).join(" / ")}`,
      menyambung: "Menyambung ke Gemini…",
      ai: "AI berbicara",
      obrolan: "Mendengarkan Anda",
    })[keadaanAvatar.value],
);
// Seberapa keras suara mic di atas derau (0..1), untuk cincin di sekeliling avatar.
const kerasMic = computed(() => Math.min(1, Math.max(0, (level.value.db - level.value.lantai - 6) / 24)));

// ---- Pemakaian token ----
const pemakaian = ref(muatPemakaian());
const batas = ref(muat().batas_token_harian);
const persenToken = computed(() => (batas.value > 0 ? Math.min(100, (totalToken(pemakaian.value) / batas.value) * 100) : 0));
let kuotaHabis = null; // null = belum pernah dikirim ke Rust
let sudahDiperingatkan = false;

/** Hitung ulang apakah batas harian tercapai dan kabari Rust (Rust lalu menolak membuka sesi baru). */
function cekKuota() {
  pemakaian.value = muatPemakaian(); // ganti hari = mulai dari nol
  batas.value = muat().batas_token_harian;
  const habis = batas.value > 0 && totalToken(pemakaian.value) >= batas.value;
  if (habis !== kuotaHabis) {
    kuotaHabis = habis;
    invoke("atur_kuota_habis", { habis });
  }
  return habis;
}

function tambahPemakaian({ masuk, keluar }) {
  const p = muatPemakaian();
  p.masuk += masuk;
  p.keluar += keluar;
  simpanPemakaian(p);
  emit(EVENT_PEMAKAIAN);
  if (cekKuota()) {
    if (obrolan.value) invoke("akhiri_obrolan");
    tampilkanPesan("Batas token harian tercapai. Obrolan dihentikan.", "error", 10000);
  } else if (persenToken.value >= 80 && !sudahDiperingatkan) {
    sudahDiperingatkan = true;
    tampilkanPesan(`Token hari ini sudah ${Math.round(persenToken.value)}% dari batas.`, "info", 6000);
  }
}

// ---- Menu (klik avatar) ----
const menuBuka = ref(false);
const halamanMenu = ref("utama"); // "utama" | "bahasa" | "terjemahan"
const bahasa = ref(muat().bahasa);
let terapkanNanti = false;

function bukaTutupMenu() {
  halamanMenu.value = "utama";
  menuBuka.value = !menuBuka.value;
  if (menuBuka.value) cekKuota();
}
const tutupMenu = () => (menuBuka.value = false);

/** Simpan perubahan pengaturan dari menu, lalu mulai ulang pendengar supaya sesi berikutnya memakainya. */
function ubahPengaturan(perubahan, pesanTeks) {
  const p = { ...muat(), ...perubahan };
  simpan(p);
  bahasa.value = p.bahasa;
  tampilTerjemahan.value = p.terjemahan;
  bahasaTerjemahan.value = p.bahasa_terjemahan;
  emit(EVENT_PENGATURAN);
  tutupMenu();
  // Kalau sedang mengobrol, tunggu obrolannya selesai.
  if (obrolan.value) {
    terapkanNanti = true;
    tampilkanPesan(`${pesanTeks} Berlaku di obrolan berikutnya.`, "info", 5000);
  } else {
    if (sudahDimulai(status.value.keadaan)) terapkan(p);
    tampilkanPesan(pesanTeks, "info", 4000);
  }
}
const gantiBahasa = (b) => ubahPengaturan({ bahasa: b.nama }, `Bahasa latihan diganti ke ${b.label}.`);
const gantiTerjemahan = (b) =>
  b
    ? ubahPengaturan({ terjemahan: true, bahasa_terjemahan: b.nama }, `Terjemahan ke bahasa ${b.label}.`)
    : ubahPengaturan({ terjemahan: false }, "Terjemahan dimatikan.");

const dibisukan = computed(() => status.value.keadaan === "bisu");
function gantiBisu() {
  tutupMenu();
  invoke("atur_bisu", { bisu: !dibisukan.value });
}

// Tekan lalu lepas tanpa bergerak = klik (buka menu); bergerak lebih dari 4 px = geser jendela.
let tekan = null;
function avatarTekan(e) {
  if (e.button !== 0) return;
  tekan = { x: e.screenX, y: e.screenY };
  e.currentTarget.setPointerCapture(e.pointerId);
}
function avatarGerak(e) {
  if (tekan && Math.hypot(e.screenX - tekan.x, e.screenY - tekan.y) > 4) {
    tekan = null;
    tutupMenu();
    // Lepas tangkapan pointer dulu; selanjutnya Windows yang menggeser jendela.
    e.currentTarget.releasePointerCapture(e.pointerId);
    jendela.startDragging();
  }
}
function avatarLepas() {
  if (!tekan) return;
  tekan = null;
  bukaTutupMenu();
}

// ---- Gelembung teks ----
// AI bicara sepotong-sepotong: potongan transkrip (dengan posisi audionya) dan terjemahan dikumpulkan per giliran,
// lalu disembunyikan beberapa detik setelah audionya selesai diputar.
const giliran = ref(null); // { potongan: [{ teks, mulai }], akhir, terjemahan }
let giliranSelesai = true;
const { posisi, perbarui: perbaruiPosisi } = pakaiPosisiAi();
const tampilTerjemahan = ref(muat().terjemahan);
const bahasaTerjemahan = ref(muat().bahasa_terjemahan);
// Terjemahan disorot sejajar dengan ucapan AI: dianggap mulai bersama potongan transkrip pertama.
const potonganTerjemahan = (g) => (g.potongan.length ? [{ teks: g.terjemahan, mulai: g.potongan[0].mulai }] : []);

// Koreksi untuk ucapan pengguna yang terakhir. Disimpan terpisah dari giliran AI, karena bisa datang sebelum AI
// bicara, di tengah, atau sesudah gilirannya selesai.
const koreksi = ref([]);
let koreksiGiliranIni = false;
function terimaKoreksi(daftar) {
  koreksi.value = koreksiGiliranIni ? [...koreksi.value, ...daftar] : daftar;
  koreksiGiliranIni = true;
  // AI belum/tidak bicara: tetap disembunyikan sendiri. Kalau AI bicara, giliran yang mengatur waktunya.
  if (giliranSelesai) sembunyikanNanti(15000);
}

/** Giliran AI yang sedang berjalan (dibuat baru kalau giliran sebelumnya sudah selesai). */
function giliranAktif() {
  if (giliranSelesai || !giliran.value) {
    giliran.value = { potongan: [], akhir: null, terjemahan: "" };
    if (!koreksiGiliranIni) koreksi.value = []; // milik ucapan sebelumnya
  }
  giliranSelesai = false;
  pesan.value = null;
  clearTimeout(timerSembunyi);
  timerSembunyi = null;
  sisaTahan = 0;
  return giliran.value;
}
const adaTeksAi = computed(
  () => !!giliran.value && (giliran.value.potongan.length > 0 || (tampilTerjemahan.value && !!giliran.value.terjemahan)),
);
const pesan = ref(null); // { teks, jenis: "info" | "error" }
let timerSembunyi = null;

function sembunyikanNanti(ms) {
  clearTimeout(timerSembunyi);
  timerSembunyi = null;
  // Mouse di atas gelembung: tunda sampai mouse pergi.
  if (diAtasGelembung) {
    sisaTahan = Math.max(ms, 3000);
    return;
  }
  timerSembunyi = setTimeout(() => {
    timerSembunyi = null;
    giliran.value = null;
    pesan.value = null;
    koreksi.value = [];
    koreksiGiliranIni = false;
  }, ms);
}
// Selama mouse di atas gelembung, gelembung tidak disembunyikan (supaya sempat dibaca / digulir).
let diAtasGelembung = false;
let sisaTahan = 0;
function tahanGelembung() {
  diAtasGelembung = true;
  if (!timerSembunyi) return;
  clearTimeout(timerSembunyi);
  timerSembunyi = null;
  sisaTahan = 3000;
}
function lepasGelembung() {
  diAtasGelembung = false;
  if (sisaTahan) sembunyikanNanti(sisaTahan);
  sisaTahan = 0;
}
function tampilkanPesan(teks, jenis, ms) {
  giliran.value = null;
  pesan.value = { teks, jenis };
  sembunyikanNanti(ms);
}
// API key Gemini belum diisi: peringatan menetap dan item menu khusus di urutan pertama (menu lain bergeser satu).
const adaKunci = ref(true);
const geser = computed(() => (adaKunci.value ? 0 : 1));
const gelembung = computed(() => {
  if (status.value.keadaan === "error") return { teks: status.value.pesan, jenis: "error" };
  if (adaTeksAi.value) return { jenis: "ai" };
  if (pesan.value) return pesan.value;
  // Tanpa API key aplikasi tidak bisa dipakai: peringatan ini tidak hilang sampai kunci diisi.
  if (!adaKunci.value)
    return { teks: "Isi API key Gemini dulu sebelum aplikasi bisa dipakai. Klik di sini untuk membuka Pengaturan.", jenis: "peringatan" };
  if (keadaanAvatar.value === "menyambung") return { teks: "Menyambung…", jenis: "info" };
  return null;
});

// ---- Ukuran dan posisi jendela ----
// Jendela dibuat seukuran isinya, supaya area transparen tidak menghalangi klik ke jendela di belakangnya.
// Kalau avatar ada di separuh kanan layar, gelembung muncul di kirinya dan jendela melebar ke kiri.
const sisi = ref("kiri");
const elIsi = ref(null);
let lebar = 0;
let tinggi = 0;

// Perubahan ukuran bisa datang beruntun (gelembung hilang, menu muncul). Kalau tiap perubahan langsung mengatur
// jendela, perintah lama bisa selesai belakangan dan memasang ukuran usang (isi terpotong). Jadi dijalankan
// satu per satu, dan diukur ulang sampai tidak ada perubahan baru.
let sibuk = false;
let adaPerubahan = false;
async function sesuaikanUkuran() {
  if (sibuk) {
    adaPerubahan = true;
    return;
  }
  sibuk = true;
  try {
    do {
      adaPerubahan = false;
      await aturUkuran();
    } while (adaPerubahan);
  } finally {
    sibuk = false;
  }
}

async function aturUkuran() {
  const el = elIsi.value;
  if (!el) return;
  const w = Math.ceil(el.offsetWidth);
  const h = Math.ceil(el.offsetHeight);
  if (w === lebar && h === tinggi) return;
  if (sisi.value === "kanan" && lebar) {
    const f = await jendela.scaleFactor();
    const pos = await jendela.outerPosition();
    const kanan = pos.x + Math.round(lebar * f);
    await jendela.setPosition(new PhysicalPosition(kanan - Math.round(w * f), pos.y));
  }
  lebar = w;
  tinggi = h;
  await jendela.setSize(new LogicalSize(w, h));
  await jagaDalamLayar(h);
}

/** Isi yang tinggi (panel pengaturan) tidak boleh keluar dari bawah layar: geser jendela ke atas bila perlu. */
async function jagaDalamLayar(h) {
  const f = await jendela.scaleFactor();
  const pos = await jendela.outerPosition();
  const m = (await availableMonitors()).find((x) => dalam(pos, x)) ?? (await primaryMonitor());
  if (!m) return;
  const bawah = m.workArea.position.y + m.workArea.size.height;
  const batas = bawah - Math.round(h * f);
  if (pos.y > batas) await jendela.setPosition(new PhysicalPosition(pos.x, Math.max(m.workArea.position.y, batas)));
}

async function tentukanSisi(pos) {
  const monitor = (await availableMonitors()).find((m) => dalam(pos, m)) ?? (await primaryMonitor());
  if (!monitor) return;
  const f = await jendela.scaleFactor();
  // Titik tengah avatar (bukan seluruh jendela, karena lebar jendela berubah-ubah).
  const xAvatar = sisi.value === "kanan" ? pos.x + lebar * f - 60 * f : pos.x + 60 * f;
  sisi.value = xAvatar > monitor.position.x + monitor.size.width / 2 ? "kanan" : "kiri";
}
const dalam = (pos, m) =>
  pos.x >= m.position.x &&
  pos.x < m.position.x + m.size.width &&
  pos.y >= m.position.y &&
  pos.y < m.position.y + m.size.height;

/** Kembalikan posisi terakhir; kalau tidak ada atau monitornya sudah tidak ada, taruh di pojok kanan bawah. */
async function aturPosisiAwal() {
  const simpanan = JSON.parse(localStorage.getItem(KUNCI_POSISI) || "null");
  const monitors = await availableMonitors();
  if (simpanan && monitors.some((m) => dalam(simpanan, m))) {
    await jendela.setPosition(new PhysicalPosition(simpanan.x, simpanan.y));
    return tentukanSisi(simpanan);
  }
  const m = await primaryMonitor();
  if (!m) return;
  const f = m.scaleFactor;
  const area = m.workArea;
  const pos = { x: area.position.x + area.size.width - Math.round(150 * f), y: area.position.y + area.size.height - Math.round(150 * f) };
  await jendela.setPosition(new PhysicalPosition(pos.x, pos.y));
  return tentukanSisi(pos);
}

let timerSimpanPosisi = null;
function saatDigeser(pos) {
  clearTimeout(timerSimpanPosisi);
  timerSimpanPosisi = setTimeout(() => {
    localStorage.setItem(KUNCI_POSISI, JSON.stringify({ x: pos.x, y: pos.y }));
    if (!gelembung.value && !menuBuka.value && !koreksi.value.length) tentukanSisi(pos);
  }, 400);
}

// ---- Menu ----
// Pengaturan tampil sebagai panel di samping avatar (bukan jendela baru). Tetap terpasang (v-show) supaya transkrip
// dan riwayat tidak hilang saat panel ditutup.
const panelBuka = ref(false);
// Tingginya tetap, supaya jendela tidak melompat setiap ganti tab.
const tinggiPanel = Math.max(320, Math.min(600, window.screen.availHeight - 60));
const bukaPengaturan = () => (panelBuka.value = true);

async function bukaMenu() {
  const items = [{ text: panelBuka.value ? "Tutup pengaturan" : "Pengaturan…", action: () => (panelBuka.value = !panelBuka.value) }];
  if (obrolan.value) items.push({ text: "Akhiri obrolan", action: () => invoke("akhiri_obrolan") });
  items.push(
    sudahDimulai(status.value.keadaan)
      ? { text: dibisukan.value ? "Nyalakan mikrofon" : "Bisukan mikrofon", action: gantiBisu }
      : adaKunci.value
        ? { text: "Mulai mendengarkan", action: mulaiDenganSapaan }
        : { text: "Isi API key Gemini…", action: bukaPengaturan },
    { item: "Separator" },
    { text: "Keluar", action: () => invoke("keluar") },
  );
  const menu = await Menu.new({ items });
  await menu.popup();
}

// ---- Event dari backend ----
const lepas = [];
let pengamat = null;
let timerKuota = null;
onMounted(async () => {
  pengamat = new ResizeObserver(sesuaikanUkuran);
  pengamat.observe(elIsi.value);
  await aturPosisiAwal();

  status.value = await invoke("status_pendengar");
  adaKunci.value = (await invoke("status_api_key")).ada;
  lepas.push(
    await listen("wakeword:status", (e) => {
      const sebelumnya = status.value.keadaan;
      status.value = e.payload;
      // Bisa dibisukan dari tray, jadi pesannya mengikuti status, bukan tombol. Mode game sengaja tanpa pesan.
      if (dibisukan.value && sebelumnya !== "bisu") tampilkanPesan("Mikrofon dibisukan.", "info", 3000);
    }),
    await listen("tray:pengaturan", bukaPengaturan),
    await listen("wakeword:level", (e) => {
      level.value = e.payload;
      perbaruiPosisi(e.payload);
    }),
    await listen("wakeword:deteksi", () => {
      giliran.value = null;
      pesan.value = null;
      giliranSelesai = true;
      koreksi.value = [];
      koreksiGiliranIni = false;
    }),
    await listen("gemini:status", (e) => (sesi.value = e.payload.keadaan)),
    await listen("gemini:transkrip", (e) => {
      if (e.payload.peran !== "ai") return;
      giliranAktif().potongan.push({ teks: e.payload.teks, mulai: e.payload.mulai });
    }),
    // Terjemahan biasanya datang sebelum AI mulai bicara.
    await listen("gemini:terjemahan", (e) => {
      const g = giliranAktif();
      g.terjemahan = g.terjemahan ? `${g.terjemahan} ${e.payload.teks}` : e.payload.teks;
    }),
    await listen("gemini:koreksi", (e) => terimaKoreksi(e.payload)),
    await listen("gemini:giliran-selesai", (e) => {
      giliranSelesai = true;
      koreksiGiliranIni = false;
      if (giliran.value) giliran.value.akhir = e.payload.akhir;
      // Audio biasanya masih diputar saat giliran selesai: sembunyikan 7 detik setelah audionya habis.
      const sisa = Math.max(0, e.payload.akhir - posisi.value);
      sembunyikanNanti(sisa * 1000 + (koreksi.value.length ? 12000 : 7000)); // koreksi butuh waktu baca
    }),
    await listen("gemini:disela", () => {
      giliranSelesai = true;
      koreksiGiliranIni = false;
      sembunyikanNanti(koreksi.value.length ? 8000 : 2500);
    }),
    await listen("obrolan:selesai", (e) => {
      sesi.value = "";
      giliranSelesai = true;
      if (["error", "kuota"].includes(e.payload.alasan)) tampilkanPesan(e.payload.pesan, "error", 10000);
      // Pamitan AI dibiarkan terbaca sebentar.
      else sembunyikanNanti(koreksi.value.length ? 12000 : giliran.value ? 4000 : 0);
      if (terapkanNanti) {
        terapkanNanti = false;
        terapkan(muat());
      }
    }),
    await listen("gemini:pemakaian", (e) => tambahPemakaian(e.payload)),
    await listen("api-key:berubah", (e) => {
      const sebelumnya = adaKunci.value;
      adaKunci.value = e.payload.ada;
      if (adaKunci.value && !sebelumnya) mulaiDenganSapaan();
    }),
    await listen("gemini:status", (e) => {
      if (e.payload.keadaan !== "tersambung") return;
      const p = muatPemakaian();
      p.sesi += 1;
      simpanPemakaian(p);
      emit(EVENT_PEMAKAIAN);
    }),
    await listen(EVENT_PENGATURAN, () => {
      bahasa.value = muat().bahasa;
      tampilTerjemahan.value = muat().terjemahan;
      bahasaTerjemahan.value = muat().bahasa_terjemahan;
      cekKuota();
    }),
    await listen(EVENT_AVATAR, () => (avatar.value = muatAvatar())),
    await jendela.onMoved((e) => saatDigeser(e.payload)),
  );

  cekKuota();
  // Menu tertutup kalau pengguna mengklik di luar avatar atau menekan Esc.
  window.addEventListener("blur", tutupMenu);
  window.addEventListener("keydown", (e) => e.key === "Escape" && tutupMenu());
  // Cek pergantian hari (kuota direset) tiap menit.
  timerKuota = setInterval(cekKuota, 60_000);

  // Tanpa API key: jangan mendengarkan (mic tidak dibuka), langsung buka Pengaturan supaya kunci diisi.
  if (!adaKunci.value) bukaPengaturan();
  else if (!sudahDimulai(status.value.keadaan)) await mulaiDenganSapaan();
});

/** Mulai mendengarkan, lalu beri tahu cara memulai obrolan. */
async function mulaiDenganSapaan() {
  try {
    await terapkan(muat());
    const wake = muat().kata.join(" / ");
    tampilkanPesan(`Ucapkan "${wake}" untuk mulai mengobrol. Klik avatar untuk menu.`, "info", 6000);
  } catch (e) {
    tampilkanPesan(String(e), "error", 10000);
  }
}
onUnmounted(() => {
  lepas.forEach((f) => f());
  pengamat?.disconnect();
  clearInterval(timerKuota);
});
</script>

<template>
  <div ref="elIsi" class="isi" :class="sisi" @contextmenu.prevent="bukaMenu">
    <div
      class="avatar"
      :class="[keadaanAvatar, { terbuka: menuBuka }]"
      :style="{ '--keras': kerasMic }"
      :title="judul"
      @pointerdown="avatarTekan"
      @pointermove="avatarGerak"
      @pointerup="avatarLepas"
    >
      <img :src="avatar || '/logo.svg'" alt="" />
      <span v-if="keadaanAvatar === 'bisu'" class="lencana"><Ikon nama="mik-mati" /></span>
      <span v-else-if="keadaanAvatar === 'game'" class="lencana"><Ikon nama="jeda" /></span>
      <span v-else class="titik"></span>
    </div>
    <div class="kolom">
    <Transition name="menu" mode="out-in">
      <div v-if="menuBuka" :key="halamanMenu" class="menu">
        <template v-if="halamanMenu === 'utama'">
          <button v-if="!adaKunci" class="item penting" style="--i: 0" @click="bukaPengaturan(); tutupMenu()">
            <Ikon nama="kunci" /> Isi API key Gemini
          </button>
          <button class="item" :style="{ '--i': 0 + geser }" @click="bukaPengaturan(); tutupMenu()">
            <Ikon nama="pengaturan" /> Pengaturan
          </button>
          <button class="item" :style="{ '--i': 1 + geser }" @click="halamanMenu = 'bahasa'">
            <Ikon nama="bahasa" /> Ganti bahasa <small>{{ labelBahasa(bahasa) }}</small>
          </button>
          <button class="item" :style="{ '--i': 2 + geser }" @click="halamanMenu = 'terjemahan'">
            <Ikon nama="terjemahan" /> Terjemahan <small>{{ tampilTerjemahan ? labelTerjemahan(bahasaTerjemahan) : "Mati" }}</small>
          </button>
          <button v-if="sudahDimulai(status.keadaan)" class="item" :style="{ '--i': 3 + geser }" @click="gantiBisu">
            <Ikon :nama="dibisukan ? 'mik' : 'mik-mati'" /> {{ dibisukan ? "Nyalakan mikrofon" : "Bisukan mikrofon" }}
          </button>
          <div class="item token" :style="{ '--i': 4 + geser }" :title="`Masuk ${pemakaian.masuk.toLocaleString('id-ID')}, keluar ${pemakaian.keluar.toLocaleString('id-ID')}, ${pemakaian.sesi} sesi`">
            <span>
              Token hari ini <b>{{ ringkas(totalToken(pemakaian)) }}</b>
              <template v-if="batas > 0"> / {{ ringkas(batas) }}</template>
            </span>
            <div v-if="batas > 0" class="bar">
              <div :style="{ width: `${persenToken}%` }" :class="{ hampir: persenToken >= 80 }"></div>
            </div>
          </div>
        </template>
        <template v-else-if="halamanMenu === 'terjemahan'">
          <button class="item kembali" style="--i: 0" @click="halamanMenu = 'utama'">‹ Kembali</button>
          <div class="kisi">
            <button
              v-for="(b, i) in BAHASA_TERJEMAHAN"
              :key="b.nama"
              class="item"
              :class="{ dipilih: tampilTerjemahan && b.nama === bahasaTerjemahan }"
              :style="{ '--i': i + 1 }"
              @click="gantiTerjemahan(b)"
            >
              {{ b.label }}<span v-if="tampilTerjemahan && b.nama === bahasaTerjemahan"> ✓</span>
            </button>
            <button
              class="item"
              :class="{ dipilih: !tampilTerjemahan }"
              :style="{ '--i': BAHASA_TERJEMAHAN.length + 1 }"
              @click="gantiTerjemahan(null)"
            >
              Mati<span v-if="!tampilTerjemahan"> ✓</span>
            </button>
          </div>
        </template>
        <template v-else>
          <button class="item kembali" style="--i: 0" @click="halamanMenu = 'utama'">‹ Kembali</button>
          <div class="kisi">
            <button
              v-for="(b, i) in BAHASA"
              :key="b.nama"
              class="item"
              :class="{ dipilih: b.nama === bahasa }"
              :style="{ '--i': i + 1 }"
              @click="gantiBahasa(b)"
            >
              {{ b.label }}<span v-if="b.nama === bahasa"> ✓</span>
            </button>
          </div>
        </template>
      </div>
      <div
        v-else-if="gelembung && !panelBuka"
        class="gelembung"
        :class="gelembung.jenis"
        @click="gelembung.jenis === 'peringatan' && bukaPengaturan()"
        @mouseenter="tahanGelembung"
        @mouseleave="lepasGelembung"
      >
        <template v-if="gelembung.jenis === 'ai'">
          <TeksAi v-if="giliran.potongan.length" :potongan="giliran.potongan" :akhir="giliran.akhir" :posisi="posisi" gulir />
          <template v-if="tampilTerjemahan && giliran.terjemahan">
            <TeksAi
              v-if="giliran.potongan.length"
              class="terjemahan"
              :potongan="potonganTerjemahan(giliran)"
              :akhir="giliran.akhir"
              :posisi="posisi"
              gulir
            />
            <p v-else class="terjemahan">{{ giliran.terjemahan }}</p>
          </template>
        </template>
        <p v-else>{{ gelembung.teks }}</p>
      </div>
    </Transition>
    <Transition name="menu">
      <div
        v-if="koreksi.length && !menuBuka && !panelBuka"
        class="gelembung daftar-koreksi"
        @mouseenter="tahanGelembung"
        @mouseleave="lepasGelembung"
      >
        <b>Koreksi</b>
        <KartuKoreksi v-for="(k, i) in koreksi" :key="k.id ?? i" :koreksi="k" />
      </div>
    </Transition>
    </div>
    <div v-show="panelBuka" class="panel" :style="{ height: tinggiPanel + 'px' }">
      <button class="tutup-panel" title="Tutup" @click="panelBuka = false">✕</button>
      <Pengaturan />
    </div>
  </div>
</template>

<style>
html,
body {
  margin: 0;
  background: transparent;
  overflow: hidden;
  font-family: "Segoe UI", system-ui, sans-serif;
  font-size: 14px;
  line-height: 1.4;
  user-select: none;
}
/* Padding termasuk dalam lebar (tanpa ini <div> lebih lebar dari <button> dan meluber keluar jendela). */
*,
*::before,
*::after {
  box-sizing: border-box;
}
</style>

<style scoped>
/* Lebar isi tidak dibatasi lebar jendela; jendela yang menyesuaikan diri dengan isi. */
.isi {
  position: absolute;
  top: 0;
  left: 0;
  width: max-content;
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 12px;
}
.panel {
  position: relative;
  width: 440px;
  margin-top: 10px;
  overflow: hidden; /* yang bergulir hanya isi tab di Pengaturan.vue */
  border-radius: 12px;
  background: var(--latar);
  box-shadow: 0 4px 16px rgb(0 0 0 / 0.4);
  user-select: text;
  scrollbar-width: thin;
}
.tutup-panel {
  position: absolute;
  top: 10px;
  right: 10px;
  z-index: 5;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--garis);
  color: var(--teks);
  cursor: pointer;
}
/* Gelembung ucapan AI (atau menu) di atas, kartu koreksi di bawahnya. */
.kolom {
  display: flex;
  flex-direction: column;
}
.kolom:empty {
  display: none;
}
.daftar-koreksi {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 240px;
  overflow-y: auto;
  scrollbar-width: thin;
}
.daftar-koreksi b {
  font-size: 12px;
  opacity: 0.7;
}
.isi.kanan {
  flex-direction: row-reverse;
}

.avatar {
  position: relative;
  flex: none;
  width: 96px;
  height: 96px;
  border-radius: 50%;
  cursor: pointer;
  touch-action: none;
  box-shadow: 0 2px 8px rgb(0 0 0 / 0.35);
  transition:
    transform 0.12s,
    box-shadow 0.15s,
    filter 0.3s,
    opacity 0.3s;
}
/* Gambar tidak menerima klik, supaya klik selalu kena area geser milik .avatar. */
.avatar img {
  width: 100%;
  height: 100%;
  border-radius: 50%;
  object-fit: cover;
  pointer-events: none;
}
.avatar.berhenti,
.avatar.bisu,
.avatar.game {
  filter: grayscale(1);
  opacity: 0.6;
}
.avatar.siaga {
  opacity: 0.9;
}
.avatar.obrolan {
  box-shadow:
    0 0 0 3px #3ccf7a,
    0 0 calc(4px + var(--keras) * 16px) calc(var(--keras) * 6px) #3ccf7a;
}
.avatar.ai {
  animation: denyut 1s ease-in-out infinite;
}
.avatar.menyambung {
  box-shadow: 0 0 0 3px #5b8cff;
  animation: kedip 0.8s ease-in-out infinite alternate;
}
.avatar.error {
  box-shadow: 0 0 0 3px #ff6b6b;
}
@keyframes denyut {
  0%,
  100% {
    box-shadow: 0 0 0 3px #5b8cff, 0 0 6px 2px #5b8cff;
  }
  50% {
    box-shadow: 0 0 0 4px #5b8cff, 0 0 18px 6px #5b8cff;
  }
}
@keyframes kedip {
  to {
    box-shadow: 0 0 0 3px transparent;
  }
}

/* Avatar sedikit "memantul" saat menu dibuka. */
.avatar:active {
  transform: scale(0.94);
}
.avatar.terbuka {
  animation: pantul 0.35s ease-out;
}
@keyframes pantul {
  40% {
    transform: scale(1.08);
  }
}

/* Titik status di pojok bawah avatar. */
.titik {
  position: absolute;
  bottom: 4px;
  right: 6px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  border: 2px solid #fff;
  background: #98a0ad;
  pointer-events: none;
}
/* Pengganti titik saat mikrofon dibisukan atau dijeda. */
.lencana {
  position: absolute;
  bottom: 0;
  right: 0;
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  border: 2px solid #fff;
  background: #3a3a44;
  color: #fff;
  pointer-events: none;
}
.lencana svg {
  width: 15px;
  height: 15px;
}
.siaga .titik,
.obrolan .titik {
  background: #3ccf7a;
}
.ai .titik,
.menyambung .titik {
  background: #5b8cff;
}
.error .titik {
  background: #ff6b6b;
}

.gelembung {
  width: 280px;
  margin-top: 10px;
  padding: 8px 12px;
  border-radius: 12px;
  background: #ffffff;
  color: #1d2433;
  box-shadow: 0 2px 8px rgb(0 0 0 / 0.35);
}
/* Teks panjang bisa digulir dengan roda mouse; kata yang sedang diucapkan digulir otomatis. */
.gelembung p {
  margin: 0;
  max-height: calc(1.4em * 8);
  overflow-y: auto;
  scrollbar-width: thin;
  white-space: pre-wrap;
}
.gelembung p.terjemahan {
  max-height: calc(1.35em * 8);
  margin-top: 6px;
  padding-top: 6px;
  border-top: 1px solid rgb(127 127 127 / 0.3);
  font-size: 12.5px;
  line-height: 1.35;
  font-style: italic;
  opacity: 0.8;
}
.gelembung.info {
  color: #667085;
  font-style: italic;
}
.gelembung.error {
  background: #fff0f0;
  color: #b42318;
}
.gelembung.peringatan {
  background: #fff6db;
  color: #7a4b00;
  font-weight: 500;
  cursor: pointer;
}
/* ---- Menu ---- */
.menu {
  --latar-item: #ffffff;
  --teks-item: #1d2433;
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 220px;
  margin-top: 4px;
}
.kanan .menu {
  align-items: flex-end;
}
.item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 14px;
  border: none;
  border-radius: 999px;
  background: var(--latar-item);
  color: var(--teks-item);
  font: inherit;
  text-align: left;
  cursor: pointer;
  box-shadow: 0 2px 8px rgb(0 0 0 / 0.3);
  /* Muncul satu per satu dari arah avatar. */
  animation: muncul 0.28s cubic-bezier(0.2, 0.9, 0.3, 1.25) both;
  animation-delay: calc(var(--i) * 45ms);
  transition:
    transform 0.12s,
    background 0.12s;
}
.item:hover {
  transform: translateX(3px);
  background: color-mix(in srgb, #5b8cff 14%, var(--latar-item));
}
.kanan .item:hover {
  transform: translateX(-3px);
}
.item small {
  margin-left: auto;
  opacity: 0.65;
}
.item.token {
  flex-direction: column;
  align-items: stretch;
  gap: 4px;
  border-radius: 14px;
  font-size: 12px;
  cursor: default;
}
.item.token:hover {
  transform: none;
  background: var(--latar-item);
}
.bar {
  height: 5px;
  border-radius: 3px;
  background: rgb(127 127 127 / 0.25);
  overflow: hidden;
}
.bar div {
  height: 100%;
  background: #3ccf7a;
  transition: width 0.3s;
}
.bar div.hampir {
  background: #f0b44c;
}
.item.penting {
  background: #5b8cff;
  color: #fff;
}
.kisi {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
  width: 100%;
}
.kisi .item {
  justify-content: center;
  padding: 7px 8px;
}
.item.dipilih {
  background: #5b8cff;
  color: #fff;
}
.item.kembali {
  width: auto;
  padding: 5px 12px;
  font-size: 12px;
}
@keyframes muncul {
  from {
    opacity: 0;
    transform: translateX(-14px) scale(0.85);
  }
}
.kanan .item {
  animation-name: muncul-kanan;
}
@keyframes muncul-kanan {
  from {
    opacity: 0;
    transform: translateX(14px) scale(0.85);
  }
}
/* Menu menghilang dengan memudar (dan berganti ke daftar bahasa). */
.menu-leave-active {
  transition:
    opacity 0.15s,
    transform 0.15s;
}
.menu-leave-to {
  opacity: 0;
  transform: scale(0.95);
}

@media (prefers-color-scheme: dark) {
  .menu {
    --latar-item: #20232a;
    --teks-item: #e6e8ec;
  }
  .gelembung {
    background: #20232a;
    color: #e6e8ec;
  }
  .gelembung.info {
    color: #98a0ad;
  }
  .gelembung.error {
    background: #3a1f22;
    color: #ff9b9b;
  }
  .gelembung.peringatan {
    background: #3a2f14;
    color: #ffd27a;
  }
}
</style>
