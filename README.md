# DVoice v1.1 (Rust + Tauri 2 Android + 646 Bahasa)

Aplikasi Android ringan berbahasa **Rust** untuk menjalankan fitur studio *open-source* VoiceStudio dengan engine 646 bahasa **`FerrisMind/omnivoice-rs`**:
- **TTS 646 Bahasa** + tag ekspresi (`[laughter]`, `[sigh]`, `[gasp]`)
- **Zero-Shot Voice Cloning** (rekam mic langsung di HP + pembersihan Rust DSP otomatis)
- **Voice Design + Galeri Preset**
- **Dikte & Transkripsi Mandiri** (Dikte Live offline di HP + Whisper GPU server di Colab `/v1/audio/transcriptions`)
- **Audiobook Batch Renderer** (pecah naskah + gabung 1 WAV otomatis di Rust)
- **Video Dubbing SRT Timeline Sync** (time-stretch & sinkronisasi track audio WAV)
- **Audio DSP Studio 100% Offline** (trim, high-pass, noise gate, compressor, time-stretch, normalize)
- **Ikon Aplikasi & Patch Izin Android Otomatis** (`RECORD_AUDIO` + cleartext HTTP untuk Termux)

## Cara Build & Pakai
1. Upload isi folder ini ke GitHub → jalankan workflow **Build DVoice Android APK** di tab **Actions** → unduh & pasang `.apk` di HP.
2. Buka `colab/DVoice_Colab.ipynb` di Google Colab (T4 GPU), jalankan semua sel, lalu tempel URL `trycloudflare.com` ke aplikasi HP. *(Atau jalankan lokal lewat `bash termux/install_dvoice_termux.sh` di Termux).*
