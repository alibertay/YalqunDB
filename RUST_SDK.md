# Rust SDK • yalqun

```rust
use yalqun::{Database, Input, Scope, Result, Context, dense::Complex128};

fn run() -> Result<()> {
    let mut db = Database::open("bell.ydb")?;
    db.register_file("examples/bell.yql")?;
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let v = [Complex128::from(a), 0.0.into(), 0.0.into(), a.into()];
    db.execute_in(Scope::Global, "add", &[("v", Input::State(&v))])?;
    let view = Scope::At(Context::basis("11")?);
    let rows = db.execute_in(view, "read", &[])?;
    println!("{rows:?}");
    Ok(())
}
```

Input::State yalnız çağrı süresince ödünç alınır. `observation` değişmez başvuru, `state` bağımsız vektör döndürür. Büyük durumlar için `amplitude` tek blok okur. `configure_cache(entries,Eviction::Lru)`, `stats`, `explain` ve `memory_budget` ile maliyeti gözlemleyin.

[Geçmiş ve geçişler](tests/history.rs), [ortak işlem oturumu](tests/transactions.rs), [ölçüm matematiği](tests/quantum.rs), [gözlemler](tests/representations.rs) derlenen örneklerdir. `cargo doc --no-deps -p yalqun` ile yerel API dizini üretilebilir.

## Yeni API örnekleri

- `Input::Observation(&obs)` ile tipli gözlem ekleyin. `observation_field(id, field, scope)` görünür sütunu ödünç verir. [Örnekler](tests/payload.rs).
- `transaction_in(scope, f)` ve `sampled_transaction(id, field, seed, f)` tüm çağrılara sabit bir Session verir. `profile(scope, name, params)` sonuçla birlikte süre ve sayaç farklarını verir. [Örnekler](tests/diagnostics.rs).
- `register_backfill(src, &rows)` RID anahtarlı BTreeMap ve skaler Row değerleri alır. `SharedDatabase::migrate_background(batch)` sonucundaki JoinHandle ile tamamlanma ve hata denetlenebilir. [Örnekler](tests/extension.rs).

Birincil gözlemde `kind()`, `metadata()`, `estimates()` ve `Representation::supports` kullanılabilir. `with_estimates` Z sonuç indeksiyle anahtarlanmış BTreeMap alır. Doğrulama için [SDK arası örneğe](examples/parity.rs) bakın.

## Okuyucular, sınırlar ve profil

`Database::reader()?` ve `SharedDatabase::reader()?` ayrı iş parçacığına taşınabilen bir okuma tanıtıcısı döndürür. `db.compact_into(path)?` yeni bağımsız bir dizin üretir. `Database::open_with_observation_limit(path, bytes)?` gözlem bütçesini seçer. Vektör çalışma alanı için `db.memory_budget(bytes)` kullanılır. [Örnekler](tests/compact.rs).

Çağrı sırasında Rust tarafından istenen bellek miktarını ölçmek için son yürütülebilir dosyada şu tanımı kullanın.

```rust
#[global_allocator]
static ALLOCATOR: yalqun::telemetry::TrackingAllocator = yalqun::telemetry::TrackingAllocator;
```

`Profile.allocations` izleyici yoksa None döndürür. Başarılı ayırma ve yeniden boyutlandırma çağrılarının sayısı ile istenen yeni boyutlar toplanır. Serbest bırakmalar düşülmez. Ölçüm sorguyu çalıştıran iş parçacığına aittir. `Profile.device_io` Windows'ta erişilebilen PhysicalDrive0–31, Linux'ta /proc/diskstats girdilerinin bayt farklarını verir. Aynı trafiği temsil edebilen aygıt ve bölümleri toplamayın. Kullanılamayan veya sıfırlanan sayaçlar atlanır. [Profil testi](tests/telemetry.rs).

## Phase 3

`db.insert_stream(Scope::Global, "add", values)` tek statevector parametreli kayıtlı bir ekleme sorgusu alır. `values`, `Complex128` üreten bir IntoIterator olmalıdır. Uzunluk, sonlu değerler ve norm doğrulanmadan satır görünür olmaz. Hatalı akışın erişilemeyen bloklarını `compact_into` yeni kopyaya taşımaz. [Ölçek örneği](examples/scale.rs) blok ve tampon boyutlarını gösterir.

`db.configure_adaptive(AdaptivePolicy::Cost, 65536)` sonrasında `db.profile` sonucundaki `adaptive` bilgisi saklama kararlarını verir. `AdaptivePolicy::Fixed` varsayılandır. [Bağımlılık ve sayaçlar](DEPENDENCY_CACHE.md). Paketlenmiş istemci [pilot.rs](benchmarks/pilot.rs) içindedir.

`db.expectation_hermitian_stream(rid, field, dimension, entries)` yoğun bir durum üzerinde dışarıdan gelen Hermit operatörünü tam matrisi oluşturmadan değerlendirir. `entries` öğeleri `Result<(u64, u64, Complex128)>` biçiminde satır, sütun ve katsayıdır. Alt üçgeni satır ve ardından sütun numarasına göre kesin artan sırada verin. Eksik elemanlar sıfırdır, üst üçgen eşlenik simetriden gelir. Köşegen gerçek olmalıdır. Yalnız gereken genlik blokları istenir. Birden çok bloğa yayılan elemanlar iki tampon gerektirir. Kaynak hatası tüm hesaplamayı sonlandırır. Operatör kalıcı olarak kaydedilmez. [Doğrulama](tests/stream.rs).

## Bloklu matematik

`db.hermitian_row_major(rid, field, dimension, &coefficients, variance)` satır sıralı complex128 katsayıları ödünç alır. Kare boyutu, sonluluk ve Hermit koşulu doğrulanır. Büyük seyrek girdiler için `expectation_hermitian_stream` kullanın. `inspect` içinde X, Y ve özel bazda çok eksenli tek sonuç marjinalleri, yoğun Hermit beklenti ve varyansı ile Pauli toplamı varyansı bir veri ve bir çalışma bloğuna sığar. `B` bloktaki genlik sayısıysa bunların asgari tamponu `32B + 4` bayttır. İki ayrı CRC'li blok isteyen tek eksenli projeksiyon ve harici alt üçgen akışında `32B + 8` bayt ayırın. Bütçeye çağıranın matris belleği dahil değildir. Varyansta önce ortalama sonra kalanın norm karesi hesaplanır. Bu yol ek okuma gerektirir.
