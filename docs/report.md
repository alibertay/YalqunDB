# YQ-08 • İlk doğruluk ve performans raporu

22 Aralık 2026, Windows 11 x64 (26300), Rust 1.85.0 release, CPython 3.13.1, NumPy 2.2.6. [Ölçüm programı](../bench/run.py) ve [ham sonuçlar](../bench/results.json).

## Doğruluk

| Kontrol | Sonuç |
|---|---|
| Dört adet 0,5 genliği | RID 1, p00 tam 0,25 |
| Eşik 0,20 → 0,30 | selected_runs 1 → 0, by_probability(0,25) 1 |
| Eşik yazma ve iki okuma | Ek state bloğu okuması 0 |
| 16 qubit, 65.536 genlik, son genlik i | İlk hesapta 256 bloktan 1 okundu. Alt süreç normal kapatılmadan çıkınca RID ve olasılık geri geldi. Yeniden açma, eşik değişimi ve okumalar 0 blok okudu. |
| Tam tarama ve indeks | 1.024 kayıtta 101 eşik için sıralı sonuçlar aynı. Rust testinde vektör değişimi sonrası 64 kayıt ve 102 eşik açılıştan önce ve sonra eşleşti. |
| Hata yolları | Eksik WAL sonu yok sayıldı. Çakışan ALL yazmasında WAL büyümedi. Hatalı tanım etkin sürümü değiştirmedi. |

## Ölçüm

Her satır ayrı bir Python sürecinde aynı 1.024 kayıtlık dizinin kopyasını kullandı. Olasılıklar 128 değere dağılır. min=0,875 için 128 RID döner. İki okuma yolu aynı sıralı indeksi bellekte tutar. Tarama modunda indeks aday seçiminde kullanılmaz. Sıralı tek erişim, delta WAL ve her yazmada sync_all aynıdır. Güncelleme RID 1 eşiğini 0,30 ile 0,20 arasında değiştirir.

| Durum | İşlem | p50 µs | p99 µs | İşlem/sn | State blok | Ek WAL B | İndeks B | Tepe RAM B |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Soğuk | Tarama | 5.592,8 | 8.902,6 | 169,4 | 0 | 0 | 16.384 | 33.804.288 |
| Soğuk | İndeks | 5.184,3 | 7.304,8 | 184,7 | 0 | 0 | 16.384 | 33.648.640 |
| Soğuk | Eşik yazma | 14.329,0 | 20.719,0 | 68,6 | 0 | 11.200 | 16.384 | 33.538.048 |
| Sıcak | Tarama | 255,6 | 457,2 | 3.758,6 | 0 | 0 | 16.384 | 32.993.280 |
| Sıcak | İndeks | 64,8 | 180,0 | 12.737,6 | 0 | 0 | 16.384 | 33.525.760 |
| Sıcak | Eşik yazma | 251,5 | 636,5 | 3.605,9 | 0 | 56.000 | 16.384 | 33.107.968 |

- Soğuk ölçümde 200 kez motor yeniden açıldı. Zaman aralığı açılışı, WAL oynatmayı, indeks kurulumunu ve ilk işlemi içeriyor. Kapatma hariç. İşletim sistemi önbelleği temizlenmedi. Fiziksel diskten soğuk okuma süresi bu ölçümden çıkarılamaz.
- Sıcak ölçümde açık motor üzerinde 1.000 çağrı yapıldı. Okuma yolları önce 20 çağrı ile ısıtıldı. Sürelere Python dönüşümleri dahil. Yüzdelikler en yakın üst sıra ile hesaplandı. İşlem/sn örnek sayısının ölçülen süreler toplamına bölümüdür.
- State blokları mantıksal segment okumalarını sayar. WAL başlangıçta 134.545 bayt. Ek WAL ve blok sayısı tüm örneklerin toplamıdır. Eşik yazımı başına 56 bayt eklendi. İndeks boyutu ayrılan anahtar ve RID kapasitesidir. RAM, Python ve NumPy dahil süreç tepe çalışma kümesidir.
- Sıcak sorguda tarama 1.024, indeks 128 aday değerlendirdi. Soğuk sonuçlarda yeniden kurulum süresi de etkili. Tek makine, tek veri büyüklüğü ve tek seçicilik oranı genel bir hız iddiası için yeterli değildir.
