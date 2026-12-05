//! 動画編集(2026-12-04新設): クリップの切り出し・並べ替え・速度・回転・色調整・つなぎ効果・
//! テロップ・BGMを、ffmpegの`filter_complex`1本にまとめてMP4/MKV/MOVへ書き出す。
//!
//! テロップは画面側(WebView、同梱の日本語フォント)で書き出し解像度の透明PNGにしてから渡し、
//! ここでは重ねるだけ(ffmpegのdrawtextはフォントの場所と文字のエスケープがOSごとに違うため使わない)。
//! 元のファイルは読むだけで、書き換えない。

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::engine::probe;
use crate::engine::sidecar::resolve_tool;
use crate::progress;

pub const MAX_CLIPS: usize = 60;
pub const MAX_TITLES: usize = 30;
const CANCELLED: &str = "書き出しを中止しました / Export cancelled";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub path: String,
    pub start_secs: f64,
    pub end_secs: f64,
    /// 再生速度(0.25〜4.0)。
    pub speed: f64,
    /// 音量(0=消音、1=そのまま、2=2倍)。
    pub volume: f64,
    /// 時計回りの回転角(0/90/180/270)。
    #[serde(default)]
    pub rotate: u32,
    #[serde(default)]
    pub flip_h: bool,
    /// 明るさ(-0.5〜0.5)・コントラスト(0.5〜2)・彩度(0〜3)。
    #[serde(default)]
    pub brightness: f64,
    #[serde(default = "one")]
    pub contrast: f64,
    #[serde(default = "one")]
    pub saturation: f64,
}

fn one() -> f64 {
    1.0
}

/// テロップ。`png_base64`は書き出し解像度と同じ大きさの透明PNG。時刻は完成動画の上の秒。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Title {
    pub png_base64: String,
    pub start_secs: f64,
    pub end_secs: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub clips: Vec<Clip>,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// クリップ間のクロスフェード秒(0=そのまま切り替え)。
    #[serde(default)]
    pub transition_secs: f64,
    #[serde(default)]
    pub fade_in_secs: f64,
    #[serde(default)]
    pub fade_out_secs: f64,
    #[serde(default)]
    pub titles: Vec<Title>,
    #[serde(default)]
    pub bgm_path: Option<String>,
    #[serde(default = "one")]
    pub bgm_volume: f64,
    /// 画質(libx264のCRF、14〜32。小さいほど高画質)。
    pub crf: u32,
    pub output_path: String,
}

/// 音声だけを抜き出すときの形式。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOut {
    /// "mp3" / "wav" / "flac" / "alac" / "aac" / "opus"
    pub format: String,
    /// 出力サンプルレート(Hz)。0なら、元の素材の最も高いレートを形式の上限に収めて使う。
    #[serde(default)]
    pub sample_rate: u32,
    /// ビット深度(16/24/32、WAVの32は32bit整数、33は32bit浮動小数点)。非可逆形式では使わない。
    #[serde(default)]
    pub bit_depth: u32,
    /// 非可逆形式のビットレート(kbps)。
    #[serde(default)]
    pub bitrate_kbps: u32,
}

/// 形式ごとに使えるサンプルレート(昇順)。
fn allowed_rates(format: &str) -> &'static [u32] {
    match format {
        "mp3" => &[44100, 48000],
        "aac" => &[44100, 48000, 88200, 96000],
        "opus" => &[48000],
        "alac" => &[44100, 48000, 88200, 96000, 176400, 192000],
        "wav" | "flac" => &[44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000],
        _ => &[],
    }
}

/// 出力のサンプルレート・拡張子・サンプル形式(ディザの指定を含む)・エンコーダの引数。
fn audio_plan(a: &AudioOut, source_max_rate: u32) -> Result<(u32, &'static str, &'static str, Vec<String>), String> {
    let rates = allowed_rates(&a.format);
    let top = *rates.last().ok_or_else(|| format!("対応していない形式です / Unsupported format: {}", a.format))?;
    let rate = if a.sample_rate == 0 {
        let src = if source_max_rate == 0 { 48000 } else { source_max_rate };
        rates.iter().copied().find(|r| *r >= src).unwrap_or(top)
    } else if rates.contains(&a.sample_rate) {
        a.sample_rate
    } else {
        return Err(format!("{}では{}Hzを使えません / {} does not support {} Hz", a.format, a.sample_rate, a.format, a.sample_rate));
    };
    let lossy = |lo: u32, hi: u32| -> Result<String, String> {
        let k = if a.bitrate_kbps == 0 { hi.min(320) } else { a.bitrate_kbps };
        if (lo..=hi).contains(&k) {
            Ok(format!("{k}k"))
        } else {
            Err(format!("ビットレートは{lo}〜{hi}kbpsです / Bitrate must be {lo}..{hi} kbps"))
        }
    };
    let bad_depth = || format!("{}では{}bitを使えません / {} does not support {}-bit", a.format, a.bit_depth, a.format, a.bit_depth);
    let depth = if a.bit_depth == 0 { 24 } else { a.bit_depth };
    // 16bitへ落とすときだけ三角ディザを掛ける。
    const D16: &str = ":osf=s16:dither_method=triangular";
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let (ext, dither, codec) = match a.format.as_str() {
        "mp3" => ("mp3", "", s(&["-c:a", "libmp3lame", "-b:a", &lossy(96, 320)?])),
        "aac" => ("m4a", "", s(&["-c:a", "aac", "-b:a", &lossy(96, 512)?])),
        "opus" => ("opus", "", s(&["-c:a", "libopus", "-b:a", &lossy(64, 510)?])),
        "wav" => {
            let (codec, d) = match depth {
                16 => ("pcm_s16le", D16),
                24 => ("pcm_s24le", ""),
                32 => ("pcm_s32le", ""),
                33 => ("pcm_f32le", ""),
                _ => return Err(bad_depth()),
            };
            ("wav", d, s(&["-c:a", codec, "-rf64", "auto"]))
        }
        "flac" => match depth {
            16 => ("flac", D16, s(&["-c:a", "flac", "-sample_fmt", "s16"])),
            24 => ("flac", "", s(&["-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24"])),
            _ => return Err(bad_depth()),
        },
        _ => match depth {
            16 => ("m4a", D16, s(&["-c:a", "alac", "-sample_fmt", "s16p"])),
            24 => ("m4a", "", s(&["-c:a", "alac", "-sample_fmt", "s32p", "-bits_per_raw_sample", "24"])),
            _ => return Err(bad_depth()),
        },
    };
    Ok((rate, ext, dither, codec))
}

/// 入力ファイルについて、組み立てに必要な情報。
#[derive(Debug, Clone, Copy)]
pub struct SourceInfo {
    pub duration_secs: f64,
    pub has_video: bool,
    pub has_audio: bool,
    pub sample_rate: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub output_path: String,
    pub duration_secs: f64,
}

fn in_range(v: f64, lo: f64, hi: f64, name: &str) -> Result<(), String> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(())
    } else {
        Err(format!("{name}が範囲外です({lo}〜{hi}) / {name} out of range ({lo}..{hi}): {v}"))
    }
}

/// 完成動画の上での、クリップ1本の長さ(コマの整数倍)。
fn clip_out_secs(c: &Clip, src: &SourceInfo, fps: f64) -> f64 {
    let end = if src.duration_secs > 0.0 { c.end_secs.min(src.duration_secs) } else { c.end_secs };
    (((end - c.start_secs) / c.speed) * fps).round() / fps
}

fn validate(p: &Project, sources: &[SourceInfo], need_video: bool) -> Result<Vec<f64>, String> {
    if p.clips.is_empty() {
        return Err("クリップがありません / No clips".into());
    }
    if p.clips.len() > MAX_CLIPS {
        return Err(format!("クリップは{MAX_CLIPS}本までです / At most {MAX_CLIPS} clips"));
    }
    if p.titles.len() > MAX_TITLES {
        return Err(format!("テロップは{MAX_TITLES}件までです / At most {MAX_TITLES} titles"));
    }
    if p.width < 16 || p.height < 16 || p.width > 7680 || p.height > 4320 || p.width % 2 != 0 || p.height % 2 != 0 {
        return Err(format!("解像度が不正です(偶数、16〜7680x4320) / Bad resolution: {}x{}", p.width, p.height));
    }
    in_range(p.fps, 1.0, 120.0, "fps")?;
    in_range(p.transition_secs, 0.0, 5.0, "つなぎ効果の秒 / transition")?;
    in_range(p.fade_in_secs, 0.0, 10.0, "フェードイン / fade in")?;
    in_range(p.fade_out_secs, 0.0, 10.0, "フェードアウト / fade out")?;
    in_range(p.bgm_volume, 0.0, 2.0, "BGM音量 / BGM volume")?;
    if !(14..=32).contains(&p.crf) {
        return Err("画質(CRF)は14〜32です / CRF must be 14..32".into());
    }
    let mut lens = Vec::with_capacity(p.clips.len());
    for (i, (c, s)) in p.clips.iter().zip(sources).enumerate() {
        let n = i + 1;
        if need_video && !s.has_video {
            return Err(format!("クリップ{n}に映像がありません / Clip {n} has no video stream"));
        }
        in_range(c.speed, 0.25, 4.0, "速度 / speed")?;
        in_range(c.volume, 0.0, 2.0, "音量 / volume")?;
        in_range(c.brightness, -0.5, 0.5, "明るさ / brightness")?;
        in_range(c.contrast, 0.5, 2.0, "コントラスト / contrast")?;
        in_range(c.saturation, 0.0, 3.0, "彩度 / saturation")?;
        if ![0, 90, 180, 270].contains(&c.rotate) {
            return Err(format!("回転は0/90/180/270です / Bad rotation: {}", c.rotate));
        }
        if !c.start_secs.is_finite() || !c.end_secs.is_finite() || c.start_secs < 0.0 {
            return Err(format!("クリップ{n}の時刻が不正です / Clip {n}: bad time"));
        }
        let len = clip_out_secs(c, s, p.fps);
        if len < 0.1 {
            return Err(format!("クリップ{n}が短すぎるか、終了が開始より前です / Clip {n} is too short or ends before it starts"));
        }
        if p.clips.len() > 1 && p.transition_secs > 0.0 && len <= p.transition_secs * 2.0 {
            return Err(format!(
                "クリップ{n}({len:.2}秒)が、つなぎ効果{}秒の2倍以下です / Clip {n} must be longer than twice the transition",
                p.transition_secs
            ));
        }
        lens.push(len);
    }
    Ok(lens)
}

fn total_secs(lens: &[f64], transition: f64) -> f64 {
    lens.iter().sum::<f64>() - transition * lens.len().saturating_sub(1) as f64
}

/// atempoは1段で0.5未満にできないので、分けて掛ける。
fn atempo_chain(speed: f64) -> String {
    let mut s = speed;
    let mut parts = Vec::new();
    while s < 0.5 {
        parts.push("atempo=0.5".to_string());
        s /= 0.5;
    }
    if (s - 1.0).abs() > 1e-9 {
        parts.push(format!("atempo={s:.6}"));
    }
    parts.iter().map(|p| format!("{p},")).collect()
}

fn video_chain(i: usize, c: &Clip, p: &Project, len: f64) -> String {
    let mut f = format!("[{i}:v:0]setpts=(PTS-STARTPTS)/{:.6}", c.speed);
    match c.rotate {
        90 => f.push_str(",transpose=1"),
        180 => f.push_str(",hflip,vflip"),
        270 => f.push_str(",transpose=2"),
        _ => {}
    }
    if c.flip_h {
        f.push_str(",hflip");
    }
    let (w, h) = (p.width, p.height);
    // 縦横比は保ち、余りは黒帯。非正方画素(DVD等)は先に正方画素へ直す。
    f.push_str(&format!(
        ",scale=w='trunc(iw*sar/2)*2':h=ih,setsar=1,scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1"
    ));
    if c.brightness != 0.0 || c.contrast != 1.0 || c.saturation != 1.0 {
        f.push_str(&format!(",eq=brightness={:.3}:contrast={:.3}:saturation={:.3}", c.brightness, c.contrast, c.saturation));
    }
    // 長さをコマ単位でそろえる(足りなければ最後のコマを伸ばす)。音声とのずれと、つなぎ位置の狂いを防ぐ。
    f.push_str(&format!(
        ",fps={},format=yuv420p,tpad=stop_mode=clone:stop_duration=2,trim=duration={len:.6},setpts=PTS-STARTPTS,settb=AVTB[v{i}]",
        p.fps
    ));
    f
}

/// 音声を処理する間のレートとサンプル形式。映像の書き出しは48kHz、音声の抜き出しは出力レートのまま64bit浮動小数点で処理する。
#[derive(Clone, Copy)]
struct Mix {
    rate: u32,
    fmt: &'static str,
    resample: &'static str,
}

const VIDEO_MIX: Mix = Mix { rate: 48000, fmt: "fltp", resample: "" };

impl Mix {
    fn convert(&self) -> String {
        format!("aresample={}{},aformat=sample_fmts={}:channel_layouts=stereo", self.rate, self.resample, self.fmt)
    }
    fn silence(&self) -> String {
        format!("anullsrc=r={}:cl=stereo,aformat=sample_fmts={}", self.rate, self.fmt)
    }
}

fn audio_chain(i: usize, c: &Clip, s: &SourceInfo, len: f64, m: Mix) -> String {
    if s.has_audio && c.volume > 0.0 {
        format!(
            "[{i}:a:0]asetpts=PTS-STARTPTS,{}volume={:.3},{},apad,atrim=duration={len:.6},asetpts=PTS-STARTPTS[a{i}]",
            atempo_chain(c.speed),
            c.volume,
            m.convert()
        )
    } else {
        format!("{},atrim=duration={len:.6},asetpts=PTS-STARTPTS[a{i}]", m.silence())
    }
}

/// ffmpegの引数と完成動画の長さを組み立てる(`title_files`は`p.titles`と同じ順)。
pub fn build_args(p: &Project, sources: &[SourceInfo], title_files: &[PathBuf], out: &Path) -> Result<(Vec<String>, f64), String> {
    build(p, sources, title_files, out, None)
}

/// `audio`があれば映像を作らず、音声だけを組み立てる(テロップは使わない)。
fn build(p: &Project, sources: &[SourceInfo], title_files: &[PathBuf], out: &Path, audio: Option<&AudioOut>) -> Result<(Vec<String>, f64), String> {
    let video = audio.is_none();
    let lens = validate(p, sources, video)?;
    let bgm = p.bgm_path.as_deref().filter(|s| !s.is_empty() && p.bgm_volume > 0.0);
    let (mix, codec) = match audio {
        None => (VIDEO_MIX, Vec::new()),
        Some(a) => {
            if bgm.is_none() && !p.clips.iter().zip(sources).any(|(c, s)| s.has_audio && c.volume > 0.0) {
                return Err("抜き出せる音声がありません(全クリップが無音) / There is no audio to extract".into());
            }
            let max_rate = sources.iter().map(|s| s.sample_rate).max().unwrap_or(0);
            let (rate, _, dither, codec) = audio_plan(a, max_rate)?;
            (Mix { rate, fmt: "dblp", resample: soxr_option() }, [codec, vec!["-ar".into(), rate.to_string()], vec![dither.to_string()]].concat())
        }
    };
    let n = p.clips.len();
    let t = if n > 1 { p.transition_secs } else { 0.0 };
    let total = total_secs(&lens, t);

    let mut args: Vec<String> = ["-y", "-hide_banner", "-v", "error", "-nostats", "-progress", "pipe:1"].map(String::from).to_vec();
    for (c, len) in p.clips.iter().zip(&lens) {
        if !video {
            args.push("-vn".into()); // 映像は復号しない
        }
        args.extend(["-ss".into(), format!("{:.6}", c.start_secs), "-t".into(), format!("{:.6}", len * c.speed), "-i".into(), c.path.clone()]);
    }
    let title_files = if video { title_files } else { &[] };
    for f in title_files {
        args.extend(["-i".into(), f.to_string_lossy().to_string()]);
    }
    if let Some(b) = bgm {
        args.extend(["-stream_loop".into(), "-1".into(), "-i".into(), b.to_string()]);
    }

    let mut graph = Vec::new();
    for (i, ((c, s), len)) in p.clips.iter().zip(sources).zip(&lens).enumerate() {
        if video {
            graph.push(video_chain(i, c, p, *len));
        }
        graph.push(audio_chain(i, c, s, *len, mix));
    }
    let (mut v, mut a) = ("v0".to_string(), "a0".to_string());
    if n > 1 && t > 0.0 {
        let mut acc = lens[0];
        for i in 1..n {
            if video {
                graph.push(format!("[{v}][v{i}]xfade=transition=fade:duration={t:.6}:offset={:.6}[x{i}]", acc - t));
            }
            graph.push(format!("[{a}][a{i}]acrossfade=d={t:.6}[y{i}]"));
            v = format!("x{i}");
            a = format!("y{i}");
            acc += lens[i] - t;
        }
    } else if n > 1 {
        if video {
            let pads: String = (0..n).map(|i| format!("[v{i}][a{i}]")).collect();
            graph.push(format!("{pads}concat=n={n}:v=1:a=1[vc][ac]"));
        } else {
            let pads: String = (0..n).map(|i| format!("[a{i}]")).collect();
            graph.push(format!("{pads}concat=n={n}:v=0:a=1[ac]"));
        }
        v = "vc".into();
        a = "ac".into();
    }
    for (k, title) in p.titles.iter().enumerate().take(title_files.len()) {
        if !(title.start_secs.is_finite() && title.end_secs.is_finite() && title.end_secs > title.start_secs) {
            return Err(format!("テロップ{}の時刻が不正です / Title {}: bad time", k + 1, k + 1));
        }
        graph.push(format!(
            "[{v}][{}:v]overlay=0:0:enable='between(t,{:.3},{:.3})'[t{k}]",
            n + k,
            title.start_secs.max(0.0),
            title.end_secs
        ));
        v = format!("t{k}");
    }
    if let Some(_) = bgm {
        let idx = n + title_files.len();
        graph.push(format!(
            "[{idx}:a:0]{},volume={:.3},atrim=duration={total:.6},afade=t=out:st={:.6}:d={:.6}[bgm]",
            mix.convert(),
            p.bgm_volume,
            (total - 2.0).max(0.0),
            total.min(2.0)
        ));
        // ffmpeg 6.1では、つなぎ効果の後の音声を`amix=duration=first`に入れると途中で終わる。
        // 時刻を振り直し、BGMは全体の長さに切ってあるので長い方に合わせる。
        graph.push(format!("[{a}]asetpts=N/SR/TB[main];[main][bgm]amix=inputs=2:duration=longest:normalize=0,alimiter=limit=0.97:level=false,aresample={}[mix]", mix.rate));
        a = "mix".into();
    }
    let mut vf = Vec::new();
    let mut af = Vec::new();
    if p.fade_in_secs > 0.0 {
        let d = p.fade_in_secs.min(total);
        vf.push(format!("fade=t=in:st=0:d={d:.3}"));
        af.push(format!("afade=t=in:st=0:d={d:.3}"));
    }
    if p.fade_out_secs > 0.0 {
        let d = p.fade_out_secs.min(total);
        vf.push(format!("fade=t=out:st={:.3}:d={d:.3}", total - d));
        af.push(format!("afade=t=out:st={:.3}:d={d:.3}", total - d));
    }
    vf.push("format=yuv420p".into());
    if video {
        af.push("anull".into());
    } else {
        // 最後に出力レートへそろえる(16bitならここでディザを掛ける)。
        let dither = codec.last().cloned().unwrap_or_default();
        af.push(format!("aresample={}{dither}", mix.rate));
    }
    if video {
        graph.push(format!("[{v}]{}[vout]", vf.join(",")));
    }
    graph.push(format!("[{a}]{}[aout]", af.join(",")));

    args.extend(["-filter_complex".into(), graph.join(";")]);
    if video {
        args.extend(["-map", "[vout]", "-map", "[aout]", "-c:v", "libx264", "-preset", "medium", "-crf"].map(String::from));
        args.push(p.crf.to_string());
        args.extend(["-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart"].map(String::from));
    } else {
        args.extend(["-map", "[aout]"].map(String::from));
        args.extend(codec[..codec.len() - 1].iter().cloned());
    }
    args.extend(["-t".into(), format!("{total:.6}")]);
    args.push(out.to_string_lossy().to_string());
    Ok((args, total))
}

pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

fn source_info(path: &str) -> Result<SourceInfo, String> {
    let m = probe::probe(path).map_err(|e| format!("読み込めません / Cannot read: {path}: {e}"))?;
    Ok(SourceInfo { duration_secs: m.duration_secs, has_video: m.width.is_some(), has_audio: m.audio_codec.is_some(), sample_rate: m.audio_sample_rate.unwrap_or(0) })
}

fn decode_base64(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\r' | b'\n' => continue,
            _ => return Err("テロップ画像の形式が不正です / Bad title image".into()),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// 書き出しを実行する。進捗は`edit-progress`で通知し、中止は`progress::request_cancel`。
/// 一時ファイルへ書いて、成功したときだけ出力先の名前にする(失敗・中止で既存のファイルを壊さない)。
pub fn export(p: &Project) -> Result<ExportResult, String> {
    export_any(p, None)
}

/// 編集結果(切り出し・速度・音量・つなぎ・フェード・BGM)の音声だけを書き出す。
pub fn export_audio(p: &Project, audio: &AudioOut) -> Result<ExportResult, String> {
    export_any(p, Some(audio))
}

fn export_any(p: &Project, audio: Option<&AudioOut>) -> Result<ExportResult, String> {
    let out = PathBuf::from(&p.output_path);
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match audio {
        None if !["mp4", "mkv", "mov"].contains(&ext.as_str()) => {
            return Err("出力は .mp4 / .mkv / .mov にしてください / Output must be .mp4, .mkv or .mov".into());
        }
        Some(a) => {
            let want = audio_plan(a, 48000).map(|x| x.1).or_else(|_| audio_plan(&AudioOut { sample_rate: 0, ..a.clone() }, 48000).map(|x| x.1))?;
            if ext != want {
                return Err(format!("出力の拡張子は .{want} にしてください / Output must be .{want}"));
            }
        }
        None => {}
    }
    for input in p.clips.iter().map(|c| c.path.as_str()).chain(p.bgm_path.as_deref()) {
        if !input.is_empty() && same_file(Path::new(input), &out) {
            return Err("出力先が元のファイルと同じです。別の名前にしてください / Output must differ from the input files".into());
        }
    }
    if p.clips.len() > MAX_CLIPS || p.titles.len() > MAX_TITLES {
        return Err("クリップかテロップが多すぎます / Too many clips or titles".into());
    }
    let sources = p.clips.iter().map(|c| source_info(&c.path)).collect::<Result<Vec<_>, _>>()?;
    if let Some(b) = p.bgm_path.as_deref().filter(|s| !s.is_empty()) {
        if !source_info(b)?.has_audio {
            return Err("BGMのファイルに音声がありません / The BGM file has no audio".into());
        }
    }

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let work = std::env::temp_dir().join(format!("open-media-edit-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let part = out.with_file_name(format!(".open-media-edit-{stamp}.part.{ext}"));
    let result = run(p, &sources, &work, &part, audio).and_then(|total| {
        std::fs::rename(&part, &out).map_err(|e| format!("出力先へ保存できません / Cannot save: {e}"))?;
        Ok(ExportResult { output_path: out.to_string_lossy().to_string(), duration_secs: total })
    });
    let _ = std::fs::remove_file(&part);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn run(p: &Project, sources: &[SourceInfo], work: &Path, part: &Path, audio: Option<&AudioOut>) -> Result<f64, String> {
    let mut titles = Vec::new();
    for (k, t) in p.titles.iter().enumerate().filter(|_| audio.is_none()) {
        let f = work.join(format!("title{k}.png"));
        std::fs::File::create(&f).and_then(|mut h| h.write_all(&decode_base64(&t.png_base64).map_err(std::io::Error::other)?)).map_err(|e| e.to_string())?;
        titles.push(f);
    }
    let (args, total) = build(p, sources, &titles, part, audio)?;
    let mut child = resolve_tool("ffmpeg")
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpegを起動できません / Cannot start ffmpeg: {e}"))?;
    // stderrは別スレッドで読み続ける(読まないとパイプが詰まってffmpegが止まる)。
    let mut err = child.stderr.take().ok_or("stderr")?;
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err.read_to_end(&mut buf);
        let s = String::from_utf8_lossy(&buf).to_string();
        let skip = s.chars().count().saturating_sub(800);
        s.chars().skip(skip).collect::<String>()
    });
    let stdout = child.stdout.take().ok_or("stdout")?;
    let started = std::time::Instant::now();
    for line in BufReader::new(stdout).lines() {
        if progress::is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        let Ok(line) = line else { break };
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<f64>().ok()) {
            let done = (us / 1e6).clamp(0.0, total);
            let elapsed = started.elapsed().as_secs_f64();
            let eta = if done > 0.0 { elapsed * (total - done) / done } else { 0.0 };
            progress::emit("edit-progress", serde_json::json!({ "done": done, "total": total, "elapsed_secs": elapsed, "eta_secs": eta }));
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let tail = err_thread.join().unwrap_or_default();
    if progress::is_cancelled() {
        return Err(CANCELLED.into());
    }
    if !status.success() {
        return Err(format!("書き出しに失敗しました / Export failed: {tail}"));
    }
    Ok(total)
}

/// このffmpegでsoxr(高精度リサンプラ)が使えればその指定、無ければ空(標準のリサンプラ)。
fn soxr_option() -> &'static str {
    static OPT: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    OPT.get_or_init(|| {
        let ok = resolve_tool("ffmpeg")
            .args(["-hide_banner", "-v", "error", "-f", "lavfi", "-i", "sine=d=0.05", "-af", "aresample=96000:resampler=soxr", "-f", "null", "-"])
            .output()
            .is_ok_and(|o| o.status.success());
        if ok {
            ":resampler=soxr:precision=28"
        } else {
            ""
        }
    })
}

fn preview_dir() -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join("open-media-edit-preview");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

/// 元ファイル(場所・大きさ・更新時刻)と条件から、使い回せる一時ファイル名を作る。
fn cache_path(input: &str, what: &str, ext: &str) -> Result<PathBuf, String> {
    let m = std::fs::metadata(input).map_err(|e| format!("読み込めません / Cannot read: {input}: {e}"))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&(input, what, m.len(), m.modified().ok()), &mut h);
    Ok(preview_dir()?.join(format!("{:x}.{ext}", std::hash::Hasher::finish(&h))))
}

fn make_image(out: &Path, args: &[&str]) -> Result<(), String> {
    if out.metadata().is_ok_and(|m| m.len() > 0) {
        return Ok(());
    }
    let tmp = out.with_extension(format!("part.{}", out.extension().and_then(|e| e.to_str()).unwrap_or("jpg")));
    let r = resolve_tool("ffmpeg")
        .args(["-y", "-hide_banner", "-v", "error"])
        .args(args)
        .arg(&tmp)
        .output()
        .map_err(|e| format!("ffmpegを起動できません / Cannot start ffmpeg: {e}"))?;
    if !r.status.success() || !tmp.metadata().is_ok_and(|m| m.len() > 0) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("画像を作れません / Cannot make an image: {}", String::from_utf8_lossy(&r.stderr).chars().take(300).collect::<String>()));
    }
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())
}

/// 色の規格が書かれていないHDの映像か。再生側は709とみなすが、ffmpegは601とみなすので、
/// 確認用の画像や縮小した映像を作るときに指定してそろえる。
fn untagged_hd(path: &str) -> bool {
    resolve_tool("ffprobe")
        .args(["-v", "error", "-select_streams", "V:0", "-show_entries", "stream=height,color_space", "-of", "csv=p=0", path])
        .output()
        .is_ok_and(|o| {
            let line = String::from_utf8_lossy(&o.stdout);
            let mut f = line.lines().next().unwrap_or("").trim().split(',');
            let height: u32 = f.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            height >= 720 && matches!(f.next(), None | Some("" | "unknown"))
        })
}

/// 指定した時刻の静止画(JPEG)を作る。その位置へ直接移動して1コマだけ復号するので、全体を再生・変換しない。
pub fn frames(path: &str, times: &[f64], width: u32) -> Result<Vec<String>, String> {
    if times.len() > 40 || !(32..=1920).contains(&width) || times.iter().any(|t| !t.is_finite() || *t < 0.0) {
        return Err("コマの指定が不正です / Bad frame request".into());
    }
    // JPEGは601として表示されるので、709の映像は変換してから保存する。
    let matrix = if untagged_hd(path) { ":in_color_matrix=bt709:out_color_matrix=bt601" } else { "" };
    times
        .iter()
        .map(|t| {
            let out = cache_path(path, &format!("frame {t:.3} {width}{matrix}"), "jpg")?;
            let at = format!("{t:.3}");
            let vf = format!("scale={width}:-2{matrix}");
            make_image(&out, &["-ss", &at, "-i", path, "-frames:v", "1", "-vf", &vf, "-q:v", "4"])?;
            Ok(out.to_string_lossy().to_string())
        })
        .collect()
}

/// 指定した時刻の1コマを、元の解像度の画像(PNG / JPEG)として保存する。
pub fn save_still(path: &str, time: f64, output: &str) -> Result<(), String> {
    let out = Path::new(output);
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !["png", "jpg", "jpeg"].contains(&ext.as_str()) {
        return Err("保存形式は .png か .jpg です / Save as .png or .jpg".into());
    }
    if !(time.is_finite() && time >= 0.0) || same_file(Path::new(path), out) {
        return Err("指定が不正です / Bad request".into());
    }
    let tmp = out.with_file_name(format!(".open-media-still-{}.{ext}", std::process::id()));
    let r = resolve_tool("ffmpeg")
        .args(["-y", "-hide_banner", "-v", "error", "-ss", &format!("{:.6}", (time - 0.001).max(0.0)), "-i", path, "-map", "0:V:0", "-frames:v", "1", "-vf", "scale=w='trunc(iw*sar/2)*2':h=ih,setsar=1", "-q:v", "2"])
        .arg(&tmp)
        .output()
        .map_err(|e| format!("ffmpegを起動できません / Cannot start ffmpeg: {e}"))?;
    if !r.status.success() || !tmp.metadata().is_ok_and(|m| m.len() > 0) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("静止画を保存できません / Cannot save the frame: {}", String::from_utf8_lossy(&r.stderr).chars().take(300).collect::<String>()));
    }
    std::fs::rename(&tmp, out).map_err(|e| format!("保存できません / Cannot save: {e}"))
}

/// 音の波形の画像(PNG)。映像は復号しない。
pub fn waveform(path: &str) -> Result<String, String> {
    let out = cache_path(path, "wave", "png")?;
    make_image(&out, &["-vn", "-i", path, "-filter_complex", "[0:a:0]aformat=channel_layouts=mono,showwavespic=s=1200x90:colors=0x4a8cff:scale=sqrt", "-frames:v", "1"])?;
    Ok(out.to_string_lossy().to_string())
}

/// 確認用の短い動画(カット位置やつなぎ目の前後だけ)を一時フォルダへ書き出す。
pub fn preview(p: &Project) -> Result<ExportResult, String> {
    let length: f64 = p.clips.iter().map(|c| (c.end_secs - c.start_secs) / c.speed.max(0.25)).sum();
    if !(length <= 30.0) {
        return Err("確認用の動画は30秒までです / Previews are limited to 30 seconds".into());
    }
    let dir = preview_dir()?;
    // 前回の確認用動画は消す。
    for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        if e.file_name().to_string_lossy().starts_with("preview-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut q = p.clone();
    q.output_path = dir.join(format!("preview-{stamp}.mp4")).to_string_lossy().to_string();
    export(&q)
}

/// 停止中の映像を「書き出しと同じ色・形」に置き換えるための、ごく短い動画。
/// 書き出しと同じ組み立て(`build`)を通すので、画面側の近似に頼らない。
pub fn exact_frame(p: &Project) -> Result<String, String> {
    let [clip] = p.clips.as_slice() else { return Err("クリップを1本指定してください / Give exactly one clip".into()) };
    let key = format!("exact {clip:?} {} {} {} {}", p.width, p.height, p.fps, p.crf);
    let out = cache_path(&clip.path, &key, "mp4")?;
    if !out.metadata().is_ok_and(|m| m.len() > 0) {
        let source = source_info(&clip.path)?;
        let mut q = p.clone();
        let c = &mut q.clips[0];
        c.speed = 1.0;
        c.volume = 0.0;
        c.start_secs = c.start_secs.min(source.duration_secs - 0.12).max(0.0);
        c.end_secs = c.start_secs + 0.12;
        (q.titles, q.bgm_path, q.transition_secs, q.fade_in_secs, q.fade_out_secs) = (Vec::new(), None, 0.0, 0.0, 0.0);
        let part = out.with_extension("part.mp4");
        let (args, _) = build_args(&q, &[source], &[], &part)?;
        run_tool(&args, &part, &out)?;
    }
    Ok(out.to_string_lossy().to_string())
}

/// 画面で直接再生できない形式(AVIなど)を通して見るための、一区間だけの軽い代わりの動画。
/// 向きや色は変えない(効果は画面側で掛ける)。書き出しには使わない。
pub fn proxy(path: &str, from: f64, secs: f64) -> Result<String, String> {
    if !(from.is_finite() && from >= 0.0 && secs.is_finite() && secs > 0.0 && secs <= 30.0) {
        return Err("区間の指定が不正です / Bad range".into());
    }
    let (at, len) = (format!("{from:.3}"), format!("{secs:.3}"));
    // 縮小するとSDの大きさになり601とみなされるので、HDの映像には709と書いておく。
    let tag = if untagged_hd(path) { ",setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709" } else { "" };
    let vf = format!("scale=w='trunc(iw*sar/2)*2':h=ih,setsar=1,scale=w='min(960,iw)':h=-2,format=yuv420p{tag}");
    let out = cache_path(path, &format!("proxy {at} {len}{tag}"), "mp4")?;
    if !out.metadata().is_ok_and(|m| m.len() > 0) {
        let part = out.with_extension("part.mp4");
        let mut args: Vec<String> = ["-y", "-hide_banner", "-v", "error", "-ss", &at, "-i", path, "-t", &len, "-map", "0:V:0", "-map", "0:a:0?", "-vf",
            &vf,
            "-c:v", "libx264", "-preset", "ultrafast", "-crf", "23", "-g", "15", "-c:a", "aac", "-ac", "2", "-ar", "48000", "-b:a", "128k", "-movflags", "+faststart"]
            .map(String::from).to_vec();
        args.push(part.to_string_lossy().to_string());
        run_tool(&args, &part, &out)?;
    }
    Ok(out.to_string_lossy().to_string())
}

fn run_tool(args: &[String], part: &Path, out: &Path) -> Result<(), String> {
    let r = resolve_tool("ffmpeg").args(args).output().map_err(|e| format!("ffmpegを起動できません / Cannot start ffmpeg: {e}"))?;
    if !r.status.success() || !part.metadata().is_ok_and(|m| m.len() > 0) {
        let _ = std::fs::remove_file(part);
        return Err(format!("確認用の映像を作れません / Cannot make the preview: {}", String::from_utf8_lossy(&r.stderr).chars().take(300).collect::<String>()));
    }
    std::fs::rename(part, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(path: &str, s: f64, e: f64) -> Clip {
        Clip { path: path.into(), start_secs: s, end_secs: e, speed: 1.0, volume: 1.0, rotate: 0, flip_h: false, brightness: 0.0, contrast: 1.0, saturation: 1.0 }
    }

    fn project(clips: Vec<Clip>, out: &str) -> Project {
        Project { clips, width: 320, height: 240, fps: 30.0, transition_secs: 0.0, fade_in_secs: 0.0, fade_out_secs: 0.0, titles: vec![], bgm_path: None, bgm_volume: 1.0, crf: 23, output_path: out.into() }
    }

    const AV: SourceInfo = SourceInfo { duration_secs: 10.0, has_video: true, has_audio: true, sample_rate: 48000 };

    #[test]
    fn length_accounts_for_speed_and_transition() {
        let mut b = clip("b", 0.0, 4.0);
        b.speed = 2.0;
        let mut p = project(vec![clip("a", 1.0, 4.0), b], "o.mp4");
        p.transition_secs = 0.5;
        let (_, total) = build_args(&p, &[AV, AV], &[], Path::new("o.mp4")).unwrap();
        assert!((total - 4.5).abs() < 1e-6, "{total}");
    }

    #[test]
    fn rejects_bad_projects() {
        let p = project(vec![clip("a", 5.0, 4.0)], "o.mp4");
        assert!(build_args(&p, &[AV], &[], Path::new("o.mp4")).is_err());
        let mut p = project(vec![clip("a", 0.0, 1.0), clip("b", 0.0, 5.0)], "o.mp4");
        p.transition_secs = 1.0;
        assert!(build_args(&p, &[AV, AV], &[], Path::new("o.mp4")).is_err());
        let p = project(vec![clip("in.mp4", 0.0, 1.0)], "in.mp4");
        assert!(export(&p).unwrap_err().contains("differ"));
    }

    #[test]
    fn slow_speed_chains_atempo_and_base64_decodes() {
        assert_eq!(atempo_chain(0.25), "atempo=0.5,atempo=0.500000,");
        assert_eq!(atempo_chain(1.0), "");
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
    }

    fn audio(format: &str, rate: u32, depth: u32) -> AudioOut {
        AudioOut { format: format.into(), sample_rate: rate, bit_depth: depth, bitrate_kbps: 0 }
    }

    #[test]
    fn audio_rates_follow_the_format_limits() {
        assert_eq!(audio_plan(&audio("mp3", 0, 0), 192000).unwrap().0, 48000);
        assert_eq!(audio_plan(&audio("flac", 0, 24), 96000).unwrap().0, 96000);
        assert_eq!(audio_plan(&audio("wav", 0, 24), 32000).unwrap().0, 44100);
        assert!(audio_plan(&audio("mp3", 96000, 0), 0).is_err());
        assert!(audio_plan(&audio("flac", 96000, 32), 0).is_err());
        assert!(audio_plan(&audio("exe", 0, 0), 0).is_err());
    }

    /// 本物のffmpegで、全形式の音声抜き出し・静止画・波形・確認用動画を確かめる。
    #[test]
    #[ignore = "ffmpeg/ffprobe が必要"]
    fn real_audio_and_preview() {
        let d = std::env::temp_dir().join(format!("om-edit-audio-{} 日本語", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let s = |n: &str| d.join(n).to_string_lossy().to_string();
        let ff = |a: &[&str]| assert!(resolve_tool("ffmpeg").args(["-y", "-v", "error"]).args(a).status().unwrap().success());
        ff(&["-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=4", "-f", "lavfi", "-i", "sine=f=1000:r=96000:d=4", "-c:v", "libx264", "-c:a", "flac", "-shortest", &s("hi.mkv")]);
        ff(&["-f", "lavfi", "-i", "sine=f=220:r=44100:d=1", &s("bgm.wav")]);
        let mut p = project(vec![clip(&s("hi.mkv"), 0.0, 2.0), clip(&s("hi.mkv"), 2.0, 4.0)], "");
        p.transition_secs = 0.5;
        p.fade_in_secs = 0.5;
        p.bgm_path = Some(s("bgm.wav"));
        p.bgm_volume = 0.3;
        for (format, ext, rate, depth, want_rate, codec) in [
            ("mp3", "mp3", 0u32, 0u32, 48000u32, "mp3"),
            ("wav", "wav", 384000, 32, 384000, "pcm_s32le"),
            ("wav", "wav", 352800, 33, 352800, "pcm_f32le"),
            ("wav", "wav", 44100, 16, 44100, "pcm_s16le"),
            ("flac", "flac", 0, 24, 96000, "flac"),
            ("flac", "flac", 192000, 24, 192000, "flac"),
            ("flac", "flac", 48000, 16, 48000, "flac"),
            ("alac", "m4a", 192000, 24, 192000, "alac"),
            ("aac", "m4a", 96000, 0, 96000, "aac"),
            ("opus", "opus", 0, 0, 48000, "opus"),
        ] {
            p.output_path = s(&format!("{format}-{rate}-{depth}.{ext}"));
            progress::clear_cancel();
            let r = export_audio(&p, &audio(format, rate, depth)).unwrap_or_else(|e| panic!("{format} {rate} {depth}: {e}"));
            let o = resolve_tool("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type,codec_name,sample_rate,bits_per_raw_sample,sample_fmt:format=duration", "-of", "compact", &r.output_path]).output().unwrap();
            let info = String::from_utf8_lossy(&o.stdout).to_string();
            println!("{format} {rate} {depth}: {}", info.replace('\n', " ").replace('\r', ""));
            assert!(info.contains(&format!("codec_name={codec}")), "{info}");
            assert!(info.contains(&format!("sample_rate={want_rate}")), "{info}");
            assert!(!info.contains("codec_type=video"), "{info}");
            if depth == 24 {
                assert!(info.contains("bits_per_raw_sample=24"), "{info}");
            }
            let dur = probe::probe(&r.output_path).unwrap().duration_secs;
            assert!((dur - 3.5).abs() < 0.1, "{dur}");
        }
        p.output_path = s("wrong.mp3");
        assert!(export_audio(&p, &audio("flac", 0, 24)).is_err());

        let f = frames(&s("hi.mkv"), &[0.0, 1.5, 3.9], 160).unwrap();
        assert_eq!(f.len(), 3);
        assert!(f.iter().all(|x| std::fs::metadata(x).unwrap().len() > 0));
        assert!(std::fs::metadata(waveform(&s("hi.mkv")).unwrap()).unwrap().len() > 0);
        p.output_path = String::new();
        let r = preview(&p).unwrap();
        assert!((probe::probe(&r.output_path).unwrap().duration_secs - 3.5).abs() < 0.15);
        println!("work dir: {}", d.display());
    }

    /// 本物のffmpeg(PATHか実行ファイルの隣)で、素材を作って全機能を通しで書き出し、結果をffprobeで確かめる。
    /// `cargo test --lib editor::tests::real_export -- --ignored --nocapture`
    #[test]
    #[ignore = "ffmpeg/ffprobe が必要"]
    fn real_export() {
        let d = std::env::temp_dir().join(format!("om-edit-test-{} 日本語", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let s = |n: &str| d.join(n).to_string_lossy().to_string();
        let ff = |a: &[&str]| assert!(resolve_tool("ffmpeg").args(["-y", "-v", "error"]).args(a).status().unwrap().success());
        ff(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=25:d=4", "-f", "lavfi", "-i", "sine=f=440:d=4", "-shortest", &s("a.mp4")]);
        ff(&["-f", "lavfi", "-i", "testsrc=s=360x640:r=30:d=4", &s("b.mp4")]); // 縦長・音声なし
        ff(&["-f", "lavfi", "-i", "sine=f=220:d=1", &s("bgm.wav")]); // 短いBGM(繰り返される)
        ff(&["-f", "lavfi", "-i", "color=c=red@0.5:s=320x240,format=rgba", "-frames:v", "1", &s("t.png")]);
        let png = std::fs::read(s("t.png")).unwrap();
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let b64: String = png
            .chunks(3)
            .flat_map(|c| {
                let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
                (0..4).map(move |i| if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
            })
            .collect();
        assert_eq!(decode_base64(&b64).unwrap(), png);

        for transition in [0.0, 0.5] {
            let mut a = clip(&s("a.mp4"), 0.5, 3.5);
            a.brightness = 0.1;
            a.flip_h = true;
            let mut b = clip(&s("b.mp4"), 0.0, 4.0);
            b.speed = 2.0;
            b.rotate = 90;
            let mut c = clip(&s("a.mp4"), 0.0, 1.0);
            c.speed = 0.25;
            let out = s(&format!("out{}.mp4", (transition * 10.0) as u32));
            let mut p = project(vec![a, b, c], &out);
            p.transition_secs = transition;
            p.fade_in_secs = 0.5;
            p.fade_out_secs = 0.5;
            p.bgm_path = Some(s("bgm.wav"));
            p.bgm_volume = 0.5;
            p.titles = vec![Title { png_base64: b64.clone(), start_secs: 1.0, end_secs: 2.0 }];
            progress::clear_cancel();
            let r = export(&p).unwrap();
            let m = probe::probe(&r.output_path).unwrap();
            println!("transition={transition} expected={:.3} actual={:.3} {:?}x{:?}", r.duration_secs, m.duration_secs, m.width, m.height);
            assert!((r.duration_secs - (9.0 - 2.0 * transition)).abs() < 0.01);
            assert!((m.duration_secs - r.duration_secs).abs() < 0.15);
            assert_eq!((m.width, m.height), (Some(320), Some(240)));
            assert_eq!(m.audio_codec.as_deref(), Some("aac"));
        }

        // 中止: 既存の出力は壊さず、一時ファイルも残さない。
        std::fs::write(s("keep.mp4"), b"keep").unwrap();
        let p = project(vec![clip(&s("a.mp4"), 0.0, 4.0)], &s("keep.mp4"));
        progress::request_cancel();
        assert_eq!(export(&p).unwrap_err(), CANCELLED);
        progress::clear_cancel();
        assert_eq!(std::fs::read(s("keep.mp4")).unwrap(), b"keep");
        assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains(".part.")));
        println!("work dir: {}", d.display());
    }

    /// 本物のffmpegで、色合わせ用の短い動画と、通し再生用の一区間を作る。`--ignored`で実行する。
    #[test]
    #[ignore]
    fn real_exact_frame_and_proxy() {
        let dir = std::env::temp_dir().join("open-media-proxy-test");
        std::fs::create_dir_all(&dir).unwrap();
        let avi = dir.join("素材 x.avi").to_string_lossy().to_string();
        let ok = resolve_tool("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=12", "-f", "lavfi", "-i", "sine=d=12", "-c:v", "mpeg4", "-c:a", "libmp3lame", "-shortest", &avi])
            .status()
            .unwrap();
        assert!(ok.success());
        let part = proxy(&avi, 5.0, 4.0).unwrap();
        let m = probe::probe(&part).unwrap();
        assert!((m.duration_secs - 4.0).abs() < 0.2 && m.width == Some(960) && m.audio_codec.is_some());
        assert!(!untagged_hd(&part), "709と書かれている");
        assert!(proxy(&avi, 0.0, 31.0).is_err());
        let mut c = clip(&avi, 3.0, 3.1);
        (c.brightness, c.rotate) = (0.2, 90);
        let p = Project { clips: vec![c], width: 720, height: 1280, fps: 30.0, transition_secs: 0.0, fade_in_secs: 0.0, fade_out_secs: 0.0, titles: Vec::new(), bgm_path: None, bgm_volume: 1.0, crf: 20, output_path: String::new() };
        let exact = exact_frame(&p).unwrap();
        let m = probe::probe(&exact).unwrap();
        assert!(m.width == Some(720) && m.height == Some(1280) && m.duration_secs < 0.3);
        assert_eq!(exact_frame(&p).unwrap(), exact, "同じ条件は作り直さない");
        // 終端を指しても作れる
        let mut end = p.clone();
        (end.clips[0].start_secs, end.clips[0].end_secs) = (11.99, 12.11);
        assert!(exact_frame(&end).is_ok());
        assert!(frames(&avi, &[1.0], 640).is_ok());
    }
}
