//! Mock çalma listesi. Adlar ve renkler projeye özgüdür; gerçek eserlere atıf yoktur.

#[derive(Debug, Clone, Copy)]
pub struct Track {
    pub title: &'static str,
    pub artist: &'static str,
    pub album: &'static str,
    pub source_app: &'static str,
    pub duration_ms: u64,
    pub primary: &'static str,
    pub secondary: &'static str,
}

pub const TRACKS: [Track; 6] = [
    Track {
        title: "Gece Yarısı Kodu",
        artist: "Cova Demo Ensemble",
        album: "Derleme Saatleri",
        source_app: "Spotify",
        duration_ms: 214_000,
        primary: "#7C5CFF",
        secondary: "#2DD4BF",
    },
    Track {
        title: "Boğaz Üstünde Sis",
        artist: "Kuzey Rüzgârı",
        album: "İstanbul Eskizleri",
        source_app: "YouTube Music",
        duration_ms: 187_000,
        primary: "#F97316",
        secondary: "#FACC15",
    },
    Track {
        title: "Odak Akışı",
        artist: "Lo-Fi Laboratuvarı",
        album: "Uzun Oturumlar",
        source_app: "Spotify",
        duration_ms: 241_000,
        primary: "#22C55E",
        secondary: "#0EA5E9",
    },
    Track {
        title: "Kırmızı Çizgi",
        artist: "Paralel Hat",
        album: "Sinyal",
        source_app: "Apple Music",
        duration_ms: 199_000,
        primary: "#EF4444",
        secondary: "#F472B6",
    },
    Track {
        title: "Mavi Saat",
        artist: "Deniz Feneri",
        album: "Kıyı",
        source_app: "VLC",
        duration_ms: 263_000,
        primary: "#3B82F6",
        secondary: "#A78BFA",
    },
    Track {
        title: "Son Commit",
        artist: "Cova Demo Ensemble",
        album: "Derleme Saatleri",
        source_app: "Microsoft Edge",
        duration_ms: 176_000,
        primary: "#EAB308",
        secondary: "#84CC16",
    },
];
