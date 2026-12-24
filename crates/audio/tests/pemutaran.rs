//! Uji mesin audio dengan berkas WAV buatan, tanpa perangkat suara.

use std::io::Cursor;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use sonara_audio::mixer::Mixer;
use sonara_audio::{Deck, Engine, Event, Input};

const RATE: u32 = 48_000;

fn wav(rate: u32, frames: usize, sample: impl Fn(usize) -> f32) -> Input {
    let data_len = (frames * 4) as u32;
    let mut b = Vec::with_capacity(44 + frames * 4);
    b.extend(b"RIFF");
    b.extend((36 + data_len).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 4).to_le_bytes());
    b.extend(4u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(data_len.to_le_bytes());
    for i in 0..frames {
        let s = ((sample(i) * 32767.0) as i16).to_le_bytes();
        b.extend(s);
        b.extend(s);
    }
    let len = b.len() as u64;
    Input {
        reader: Box::new(Cursor::new(b)),
        len: Some(len),
        extension: Some("wav".into()),
    }
}

fn deck(frames: usize, sample: impl Fn(usize) -> f32) -> Deck {
    Deck::open(wav(RATE, frames, sample), RATE, 0.0).unwrap()
}

/// Merender sampai `frames` bingkai terkumpul, sekitar sepuluh kali waktu nyata.
/// Tanpa jeda, dekoder bisa kalah cepat di mesin yang sibuk dan tesnya gagal palsu.
fn render(mixer: &mut Mixer, frames: usize) -> (Vec<f32>, Vec<Event>) {
    let (mut left, mut events) = (Vec::new(), Vec::new());
    let mut block = [0f32; 1024];
    std::thread::sleep(Duration::from_millis(60));
    while left.len() < frames {
        mixer.render(&mut block);
        left.extend(block.iter().step_by(2));
        events.extend(mixer.take_events());
        std::thread::sleep(Duration::from_millis(1));
    }
    left.truncate(frames);
    (left, events)
}

#[test]
fn gapless_tidak_menyisipkan_hening() {
    let n = 24_100; // sengaja bukan kelipatan blok
    let mut mixer = Mixer::new(RATE);
    mixer.play(1, deck(n, |_| 0.5));
    mixer.queue_next(2, deck(n, |_| -0.5));
    let (out, events) = render(&mut mixer, n * 2);

    assert!(out[2_000..n].iter().all(|s| (s - 0.5).abs() < 0.001));
    assert!(
        out[n..n * 2].iter().all(|s| (s + 0.5).abs() < 0.001),
        "sambungan tepat di bingkai {n}"
    );
    assert!(events.contains(&Event::Started { id: 2 }));
}

#[test]
fn crossfade_menjaga_daya_dan_mengganti_lagu() {
    let n = RATE as usize * 3;
    let mut mixer = Mixer::new(RATE);
    mixer.set_crossfade(1.0);
    mixer.play(1, deck(n, |_| 0.4));
    mixer.queue_next(2, deck(n, |_| 0.4));
    let (out, events) = render(&mut mixer, n);

    // Dua sinyal sama yang dijumlah dengan daya tetap memuncak di sqrt(2).
    let mid = out[n - RATE as usize / 2];
    assert!(
        (mid - 0.4 * std::f32::consts::SQRT_2).abs() < 0.01,
        "tengah crossfade: {mid}"
    );
    assert!(
        (out[n - RATE as usize - 600] - 0.4).abs() < 0.001,
        "belum berubah sebelum crossfade"
    );
    assert!(events.contains(&Event::Started { id: 2 }));
    assert!(
        (mixer.position() - 1.0).abs() < 0.03,
        "posisi milik lagu baru: {}",
        mixer.position()
    );
}

#[test]
fn seek_mendarat_tepat() {
    // Nilai cuplikan menandai waktunya sendiri: 0,1 per detik.
    let mut mixer = Mixer::new(RATE);
    mixer.play(
        1,
        deck(RATE as usize * 8, |i| (i as f32 / RATE as f32) * 0.1),
    );
    render(&mut mixer, 4_800);
    mixer.seek(5.0);
    let (out, _) = render(&mut mixer, 9_600);
    let at = out[4_800]; // 0,1 detik setelah lompat
    assert!((at - 0.51).abs() < 0.002, "didapat {at}, seharusnya 0,51");
    assert!((mixer.position() - 5.2).abs() < 0.03);
}

#[test]
fn jeda_membuat_hening_tanpa_kehilangan_posisi() {
    let mut mixer = Mixer::new(RATE);
    mixer.play(1, deck(RATE as usize * 4, |_| 0.5));
    render(&mut mixer, 9_600);
    mixer.set_paused(true);
    let (out, _) = render(&mut mixer, 4_800);
    assert!(out[1_500..].iter().all(|s| *s == 0.0));
    let held = mixer.position();
    render(&mut mixer, 9_600);
    assert_eq!(held, mixer.position());
}

#[test]
fn berkas_44100_diputar_pada_durasi_yang_benar() {
    let mut mixer = Mixer::new(RATE);
    let d = Deck::open(wav(44_100, 44_100, |_| 0.3), RATE, 0.0).unwrap();
    assert!((d.duration().unwrap() - 1.0).abs() < 0.001);
    mixer.play(1, d);
    let (out, events) = render(&mut mixer, RATE as usize + 2_048);
    let last = out.iter().rposition(|s| s.abs() > 0.1).unwrap();
    assert!(
        (last as i64 - i64::from(RATE)).abs() < 200,
        "berakhir di bingkai {last}"
    );
    assert!(events.contains(&Event::Finished { id: 1 }));
}

#[test]
fn mesin_mengirim_urutan_kejadian() {
    let (tx, rx) = channel();
    let engine = Engine::start_silent(move |e| {
        let _ = tx.send(e);
    })
    .unwrap();
    let rate = engine.output_rate();
    engine.play(
        7,
        Deck::open(wav(rate, rate as usize / 2, |_| 0.2), rate, 0.0).unwrap(),
    );
    let start = Instant::now();
    let mut seen = Vec::new();
    while !seen.contains(&Event::Finished { id: 7 }) {
        seen.push(
            rx.recv_timeout(Duration::from_secs(3))
                .expect("kejadian tidak datang"),
        );
    }
    let core: Vec<_> = seen
        .into_iter()
        .filter(|e| !matches!(e, Event::Buffering(_)))
        .collect();
    assert_eq!(
        core,
        [
            Event::Started { id: 7 },
            Event::NeedNext { id: 7 },
            Event::Finished { id: 7 }
        ]
    );
    assert!(
        start.elapsed() >= Duration::from_millis(350),
        "berjalan seiring waktu nyata"
    );
}
