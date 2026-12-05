//! コマ単位でぴったり合わせるカット(2026-12-05新設)。
//!
//! キーフレームでない位置から始まる/終わる分だけを同じ形式(H.264)で作り直し、中の大部分は無変換でコピーする。
//! 切る位置は映像のパケット情報から**計算で**決める(推測は使わない)。書き出し後に全コマ数を数え、違えば失敗にする。
//! `open-cpu`はこのPCに合うエンコード設定の選択と所要時間の予測に、`aruaru-llm`は方式の提案にだけ使う
//! (LLMの答えで切る位置が変わることはない。接続できなければ規則で提案する)。

use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::engine::editor::{same_file, Clip, Project, MAX_CLIPS};
use crate::engine::lossless::{ffprobe, needs_reencode, read_interval, run_ffmpeg, signature, start_offset};
use crate::engine::sidecar::resolve_tool;
use crate::progress;

const EPS: f64 = 0.0015;
const AUDIO_OK: [&str; 5] = ["aac", "mp3", "ac3", "eac3", "opus"];

#[derive(Debug, Clone)]
struct Video {
    width: u32,
    height: u32,
    pix_fmt: String,
    fps: f64,
    reorder: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipPlan {
    pub requested_start_secs: f64,
    pub requested_end_secs: f64,
    /// 出力に入る最初のコマの時刻と、最後のコマが終わる時刻。
    pub start_secs: f64,
    pub end_secs: f64,
    pub head_frames: usize,
    pub copy_frames: usize,
    pub tail_frames: usize,
    #[serde(skip)]
    head_at: f64,
    #[serde(skip)]
    key_at: f64,
    #[serde(skip)]
    tail_at: f64,
    #[serde(skip)]
    fps: f64,
}

impl ClipPlan {
    fn frames(&self) -> usize {
        self.head_frames + self.copy_frames + self.tail_frames
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prediction {
    pub clips: Vec<ClipPlan>,
    pub total_frames: usize,
    pub reencoded_frames: usize,
    /// このPCでの試しエンコードから予測した所要時間(秒)。
    pub estimated_secs: f64,
    pub encoder_preset: String,
    pub cpu_features: Vec<&'static str>,
    /// "smart"(境目だけ作り直す) / "full"(全部作り直す通常の書き出し)
    pub advice: &'static str,
    /// "llm" / "rule"
    pub advice_by: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartResult {
    pub output_paths: Vec<String>,
    pub duration_secs: f64,
    pub clips: Vec<ClipPlan>,
}

fn video_info(path: &str) -> Result<Video, String> {
    let text = ffprobe(&["-select_streams", "V:0", "-show_entries", "stream=codec_name,width,height,pix_fmt,r_frame_rate,has_b_frames,field_order", "-of", "json", path])?;
    let j: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let s = &j["streams"][0];
    let codec = s["codec_name"].as_str().unwrap_or("");
    if codec != "h264" {
        return Err(format!("コマ単位のカットはH.264の動画だけです(この動画: {codec})。通常の書き出しもコマ単位で正確です / Frame-exact smart cut needs H.264 (this is {codec}); the normal export is also frame-exact"));
    }
    if !matches!(s["field_order"].as_str(), None | Some("progressive") | Some("unknown")) {
        return Err("インターレース映像は対象外です。通常の書き出しを使ってください / Interlaced video is not supported; use the normal export".into());
    }
    let fps = s["r_frame_rate"]
        .as_str()
        .and_then(|r| r.split_once('/'))
        .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?))
        .filter(|f| f.is_finite() && *f > 1.0 && *f <= 240.0)
        .ok_or("フレームレートが分かりません / Unknown frame rate")?;
    Ok(Video {
        width: s["width"].as_u64().unwrap_or(0) as u32,
        height: s["height"].as_u64().unwrap_or(0) as u32,
        pix_fmt: s["pix_fmt"].as_str().unwrap_or("yuv420p").to_string(),
        fps,
        reorder: s["has_b_frames"].as_u64().unwrap_or(0) as u32,
    })
}

/// 復号の順の映像パケット(表示時刻, キーフレームか)。
fn packets(path: &str, from: f64, to: f64) -> Result<Vec<(f64, bool)>, String> {
    let offset = start_offset(path)?;
    let text = ffprobe(&["-select_streams", "V:0", "-read_intervals", &read_interval(from, to, offset), "-show_entries", "packet=pts_time,flags", "-of", "csv=p=0", path])?;
    Ok(text
        .lines()
        .filter_map(|l| {
            let mut f = l.split(',');
            let t = f.next()?.trim().parse::<f64>().ok()? - offset;
            Some((t, f.next()?.starts_with('K')))
        })
        .collect())
}

/// パケット情報から、作り直す先頭・コピーする中央・作り直す末尾を決める。
fn split_plan(pk: &[(f64, bool)], start: f64, end: f64, fps: f64) -> Result<ClipPlan, String> {
    let mut shown: Vec<f64> = pk.iter().map(|p| p.0).filter(|t| *t >= start - EPS && *t < end - EPS).collect();
    shown.sort_by(f64::total_cmp);
    if shown.is_empty() {
        return Err("区間にコマがありません / No frames in the section".into());
    }
    let step = 1.0 / fps;
    if shown.windows(2).any(|w| (w[1] - w[0] - step).abs() > step * 0.25 + 0.0011) {
        return Err("可変フレームレートの区間は対象外です。通常の書き出しを使ってください / Variable frame rate is not supported; use the normal export".into());
    }
    let mut later_min = vec![f64::INFINITY; pk.len() + 1];
    for i in (0..pk.len()).rev() {
        later_min[i] = later_min[i + 1].min(pk[i].0);
    }
    // 区間内の最初の「閉じた」キーフレーム(後のコマがそれより前に表示されない)
    let key = (0..pk.len()).find(|&i| pk[i].1 && pk[i].0 >= shown[0] - EPS && pk[i].0 < end - EPS && later_min[i] >= pk[i].0 - EPS);
    // そこから、欠けの出ない最後の切れ目
    let copy = key.and_then(|k| {
        let (mut max, mut best) = (f64::NEG_INFINITY, None);
        for i in k..pk.len() {
            max = max.max(pk[i].0);
            if max >= end - EPS {
                break;
            }
            if later_min[i + 1] > max {
                best = Some((i + 1 - k, max));
            }
        }
        best.map(|(n, max)| (pk[k].0, n, max))
    });
    let (head, copy_frames, tail, key_at, tail_at) = match copy {
        Some((key_at, n, max)) => {
            let head = shown.iter().filter(|t| **t < key_at - EPS).count();
            let tail = shown.iter().filter(|t| **t > max + EPS).count();
            if head + n + tail != shown.len() {
                (shown.len(), 0, 0, 0.0, 0.0)
            } else {
                (head, n, tail, key_at, shown.get(head + n).copied().unwrap_or(0.0))
            }
        }
        None => (shown.len(), 0, 0, 0.0, 0.0),
    };
    Ok(ClipPlan {
        requested_start_secs: start,
        requested_end_secs: end,
        start_secs: shown[0],
        end_secs: shown[shown.len() - 1] + step,
        head_frames: head,
        copy_frames,
        tail_frames: tail,
        head_at: shown[0],
        key_at,
        tail_at,
        fps,
    })
}

fn plan_clip(c: &Clip) -> Result<(Video, ClipPlan), String> {
    if !(c.start_secs.is_finite() && c.end_secs.is_finite() && c.start_secs >= 0.0 && c.end_secs - c.start_secs >= 0.05) {
        return Err("クリップの時刻が不正です / Bad clip time".into());
    }
    let v = video_info(&c.path)?;
    let pk = packets(&c.path, c.start_secs - 10.0, c.end_secs + 3.0)?;
    let plan = split_plan(&pk, c.start_secs, c.end_secs, v.fps)?;
    Ok((v, plan))
}

fn check(p: &Project) -> Result<(), String> {
    if p.clips.is_empty() || p.clips.len() > MAX_CLIPS {
        return Err(format!("クリップは1〜{MAX_CLIPS}本です / 1 to {MAX_CLIPS} clips"));
    }
    let blocked = needs_reencode(p);
    if !blocked.is_empty() {
        return Err(format!("次の設定は全体の再圧縮が必要です。通常の書き出しを使ってください / These need the normal export: {}", blocked.join(", ")));
    }
    Ok(())
}

fn encoder_args(v: &Video, preset: &str) -> Vec<String> {
    let mut a: Vec<String> = ["-c:v", "libx264", "-preset", preset, "-crf", "16", "-pix_fmt"].map(String::from).to_vec();
    a.push(v.pix_fmt.clone());
    // コピーする部分と表示の遅れをそろえる(そろわないと境目で時刻が逆転する)。
    match v.reorder {
        0 => a.extend(["-bf", "0"].map(String::from)),
        1 => a.extend(["-bf", "2", "-x264-params", "b-pyramid=none"].map(String::from)),
        _ => a.extend(["-bf", "3", "-x264-params", "b-pyramid=normal"].map(String::from)),
    }
    a
}

fn encode_part(path: &str, v: &Video, preset: &str, at: f64, frames: usize, out: &str) -> Result<(), String> {
    let mut a: Vec<String> = Vec::new();
    if at > EPS {
        a.extend(["-ss".into(), format!("{:.6}", at - EPS)]);
    }
    a.extend(["-i".into(), path.into(), "-map".into(), "0:V:0".into(), "-frames:v".into(), frames.to_string(), "-fps_mode".into(), "passthrough".into()]);
    a.extend(encoder_args(v, preset));
    a.extend(["-f".into(), "mpegts".into(), out.into()]);
    run_ffmpeg(&a)
}

/// 指定の時刻(Noneなら先頭)の1コマを復号した内容のハッシュ。
fn frame_hash(path: &str, at: Option<f64>) -> Option<String> {
    let mut c = resolve_tool("ffmpeg");
    c.args(["-v", "error"]);
    if let Some(t) = at.filter(|t| *t > EPS) {
        c.args(["-ss", &format!("{:.6}", t - EPS)]);
    }
    let o = c.args(["-i", path, "-map", "0:V:0", "-frames:v", "1", "-f", "framemd5", "-"]).output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().find(|l| !l.starts_with('#')).and_then(|l| l.split(',').nth(5)).map(|h| h.trim().to_string())
}

fn copy_part(path: &str, plan: &ClipPlan, out: &str) -> Result<(), String> {
    let wanted = frame_hash(path, Some(plan.key_at)).ok_or("コマを読めません / Cannot read the frame")?;
    for nudge in [0.001, 0.14, 0.27] {
        let mut a: Vec<String> = Vec::new();
        if plan.key_at > EPS {
            a.extend(["-ss".into(), format!("{:.6}", plan.key_at + nudge)]);
        }
        a.extend(["-i".into(), path.into(), "-map".into(), "0:V:0".into(), "-frames:v".into(), plan.copy_frames.to_string()]);
        a.extend(["-c", "copy", "-bsf:v", "h264_mp4toannexb", "-f", "mpegts", out].map(String::from));
        run_ffmpeg(&a)?;
        if frame_hash(out, None).as_deref() == Some(wanted.as_str()) {
            return Ok(());
        }
        if plan.key_at <= EPS {
            break;
        }
    }
    Err("キーフレームから正確にコピーできませんでした。通常の書き出しを使ってください / Could not copy from the keyframe; use the normal export".into())
}

fn video_frames(path: &str) -> Result<usize, String> {
    let t = ffprobe(&["-select_streams", "V:0", "-count_packets", "-show_entries", "stream=nb_read_packets", "-of", "csv=p=0", path])?;
    t.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty()).and_then(|s| s.parse().ok()).ok_or_else(|| "コマ数を数えられません / Cannot count frames".into())
}

fn concat(list: &Path, entries: &[(String, f64)]) -> Result<Vec<String>, String> {
    // 一覧には同じフォルダ内の部品名だけを書く。長さはコマ数から正確に指定する。
    let text: String = entries.iter().map(|(n, d)| format!("file '{n}'\nduration {d:.6}\n")).collect();
    std::fs::write(list, text).map_err(|e| e.to_string())?;
    Ok(["-f", "concat", "-safe", "0", "-auto_convert", "0", "-i"].map(String::from).into_iter().chain([list.to_string_lossy().to_string()]).collect())
}

/// クリップ1本分の部品。映像(作り直し・コピーの並び)と音声は別に作り、最後にまとめて重ねる。
struct Parts {
    video: Vec<(String, f64)>,
    audio: Option<(String, f64)>,
}

fn build_clip(i: usize, c: &Clip, v: &Video, plan: &ClipPlan, preset: &str, work: &Path) -> Result<Parts, String> {
    let name = |s: &str| work.join(format!("c{i}-{s}.ts")).to_string_lossy().to_string();
    let mut video = Vec::new();
    let mut add = |tag: &str, frames: usize| video.push((format!("c{i}-{tag}.ts"), frames as f64 / plan.fps));
    if plan.head_frames > 0 {
        encode_part(&c.path, v, preset, plan.head_at, plan.head_frames, &name("head"))?;
        add("head", plan.head_frames);
    }
    if plan.copy_frames > 0 {
        copy_part(&c.path, plan, &name("copy"))?;
        add("copy", plan.copy_frames);
    }
    if plan.tail_frames > 0 {
        encode_part(&c.path, v, preset, plan.tail_at, plan.tail_frames, &name("tail"))?;
        add("tail", plan.tail_frames);
    }
    let length = plan.frames() as f64 / plan.fps;
    let has_audio = !ffprobe(&["-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0", &c.path])?.trim().is_empty();
    let audio = if has_audio {
        // 音声は作り直さずにコピーする(精度は音声の1パケット=約0.02秒)。
        let mut a: Vec<String> = vec!["-vn".into()];
        if plan.start_secs > EPS {
            a.extend(["-ss".into(), format!("{:.6}", plan.start_secs)]);
        }
        // 入力側の移動は映像のキーフレームまで戻るため、開始より前の音声は捨てる(`-copypriorss 0`)。
        a.extend(["-i".into(), c.path.clone(), "-t".into(), format!("{length:.6}")]);
        a.extend(["-map", "0:a", "-c", "copy", "-copypriorss", "0", "-f", "mpegts"].map(String::from));
        a.push(name("audio"));
        run_ffmpeg(&a)?;
        Some((format!("c{i}-audio.ts"), length))
    } else {
        None
    };
    Ok(Parts { video, audio })
}

pub fn export(p: &Project, merge: bool) -> Result<SmartResult, String> {
    check(p)?;
    let out = PathBuf::from(&p.output_path);
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !["mp4", "mov", "m4v", "mkv"].contains(&ext.as_str()) {
        return Err("出力は .mp4 / .mov / .m4v / .mkv にしてください / Output must be .mp4, .mov, .m4v or .mkv".into());
    }
    let single = merge || p.clips.len() == 1;
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("cut").to_string();
    let targets: Vec<PathBuf> = if single { vec![out.clone()] } else { (1..=p.clips.len()).map(|i| out.with_file_name(format!("{stem}-{i}.{ext}"))).collect() };
    for t in &targets {
        if p.clips.iter().any(|c| same_file(Path::new(&c.path), t)) {
            return Err("出力先が元のファイルと同じです / Output must differ from the input files".into());
        }
        if !single && t.exists() {
            return Err(format!("すでにあるファイルは上書きしません / Already exists: {}", t.display()));
        }
    }
    for c in &p.clips {
        let audio = ffprobe(&["-select_streams", "a", "-show_entries", "stream=codec_name", "-of", "csv=p=0", &c.path])?;
        if let Some(bad) = audio.lines().map(|l| l.trim().trim_end_matches(',')).find(|l| !l.is_empty() && !AUDIO_OK.contains(l)) {
            return Err(format!("この音声形式({bad})はコマ単位のカットの対象外です。通常の書き出しを使ってください / Audio codec {bad} is not supported; use the normal export"));
        }
    }
    let planned = p.clips.iter().map(plan_clip).collect::<Result<Vec<_>, _>>()?;
    if merge && p.clips.len() > 1 {
        let shape = |v: &Video| (v.width, v.height, v.pix_fmt.clone(), (v.fps * 1000.0).round() as u64);
        let audio_shape = |path: &str| signature(path).map(|s| s.lines().filter(|l| l.contains("codec_type=audio")).map(|l| l.split("|extradata").next().unwrap_or(l).to_string()).collect::<Vec<_>>());
        let first = (shape(&planned[0].0), audio_shape(&p.clips[0].path)?);
        for (c, (v, _)) in p.clips.iter().zip(&planned).skip(1) {
            if (shape(v), audio_shape(&c.path)?) != first {
                return Err("解像度・フレームレート・音声の違う動画は、この方式ではつなげません / Videos with different size, frame rate or audio cannot be joined this way".into());
            }
        }
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let work = out.with_file_name(format!(".open-media-cut-{stamp}"));
    std::fs::create_dir_all(&work).map_err(|e| format!("出力先に書けません / Cannot write: {e}"))?;
    let result = write(p, &planned, &targets, &work, &ext, single);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn write(p: &Project, planned: &[(Video, ClipPlan)], targets: &[PathBuf], work: &Path, ext: &str, single: bool) -> Result<SmartResult, String> {
    let preset = crate::engine::cpu::recommended_x264_preset();
    let mut clips = Vec::new();
    for (i, (c, (v, plan))) in p.clips.iter().zip(planned).enumerate() {
        progress::emit("edit-progress", serde_json::json!({ "done": i, "total": p.clips.len(), "lossless": true }));
        clips.push(build_clip(i, c, v, plan, preset, work)?);
    }
    let groups: Vec<Vec<usize>> = if single { vec![(0..clips.len()).collect()] } else { (0..clips.len()).map(|i| vec![i]).collect() };
    let mut made = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        let video: Vec<_> = group.iter().flat_map(|&i| clips[i].video.clone()).collect();
        let audio: Vec<_> = group.iter().filter_map(|&i| clips[i].audio.clone()).collect();
        let mut a = concat(&work.join(format!("v{g}.txt")), &video)?;
        if !audio.is_empty() {
            a.extend(concat(&work.join(format!("a{g}.txt")), &audio)?);
            a.extend(["-map", "0:v:0", "-map", "1:a", "-c", "copy"].map(String::from));
        } else {
            a.extend(["-map", "0:v:0", "-c", "copy"].map(String::from));
        }
        if ext != "mkv" {
            // 作り直した部分の設定データを映像の中に持たせる形式(avc3)にする。
            a.extend(["-tag:v", "avc3", "-movflags", "+faststart"].map(String::from));
        }
        let file = work.join(format!("out{g}.{ext}"));
        a.push(file.to_string_lossy().to_string());
        run_ffmpeg(&a)?;
        let expected: usize = group.iter().map(|&i| planned[i].1.frames()).sum();
        let got = video_frames(&file.to_string_lossy())?;
        if got != expected {
            return Err(format!("コマ数が合いません(予定{expected}、結果{got})。通常の書き出しを使ってください / Frame count mismatch (planned {expected}, got {got}); use the normal export"));
        }
        made.push(file);
    }
    let mut duration = 0.0;
    let mut output_paths = Vec::new();
    for (file, target) in made.iter().zip(targets) {
        std::fs::rename(file, target).map_err(|e| format!("出力先へ保存できません / Cannot save: {e}"))?;
        let path = target.to_string_lossy().to_string();
        duration += crate::engine::probe::probe(&path)?.duration_secs;
        output_paths.push(path);
    }
    Ok(SmartResult { output_paths, duration_secs: duration, clips: planned.iter().map(|x| x.1.clone()).collect() })
}

/// 方式の提案を`aruaru-llm`(Qwen、Connect)に尋ねる。答えが読めなければNone。
fn ask_llm(url: &str, reencoded: usize, total: usize, secs: f64) -> Option<&'static str> {
    let url = url.trim().trim_end_matches('/');
    if url.is_empty() {
        return None;
    }
    let prompt = format!(
        "<|im_start|>system\nYou choose a video export method. Answer with the number only.<|im_end|>\n<|im_start|>user\nFrames to re-encode at cut edges: {reencoded} of {total}. Predicted smart cut time: {secs:.0} s.\n1. Smart cut: copy most frames unchanged, re-encode only the edges.\n2. Re-encode everything.\nWhich number keeps the most quality in the least time?<|im_end|>\n<|im_start|>assistant\n"
    );
    let body = serde_json::json!({ "prompt": prompt, "max_new_tokens": 3 }).to_string();
    let text = ureq::post(&format!("{url}/aruaru_llm.Llm/GenerateQwen"))
        .header("Content-Type", "application/json")
        .header("x-tenant", "open-media")
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .build()
        .send(body.as_str())
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    match v["text"].as_str()?.chars().find(|c| c.is_ascii_digit())? {
        '1' => Some("smart"),
        '2' => Some("full"),
        _ => None,
    }
}

/// 書き出し前の予測: 実際に使われる開始・終了、作り直すコマ数、このPCでの所要時間、方式の提案。
pub fn predict(p: &Project, llm_url: &str) -> Result<Prediction, String> {
    check(p)?;
    let planned = p.clips.iter().map(plan_clip).collect::<Result<Vec<_>, _>>()?;
    let total: usize = planned.iter().map(|x| x.1.frames()).sum();
    let reencoded: usize = planned.iter().map(|x| x.1.head_frames + x.1.tail_frames).sum();
    let preset = crate::engine::cpu::recommended_x264_preset();
    // このPCの速さを、最初のクリップの冒頭を実際に30コマ作り直して測る。
    let (v, first) = &planned[0];
    let tmp = std::env::temp_dir().join(format!("open-media-speed-{}.ts", std::process::id()));
    let sample = first.frames().min(30);
    let begun = std::time::Instant::now();
    let encoded = encode_part(&p.clips[0].path, v, preset, first.head_at, sample, &tmp.to_string_lossy());
    let per_frame = begun.elapsed().as_secs_f64() / sample as f64;
    let _ = std::fs::remove_file(&tmp);
    encoded?;
    // 作り直し以外にも、コピー・照合・音声・結合でffmpegを何度も起動する。その1回分も実際に測る。
    let begun = std::time::Instant::now();
    let _ = frame_hash(&p.clips[0].path, Some(first.start_secs));
    let call = begun.elapsed().as_secs_f64();
    let estimated = per_frame * reencoded as f64 + call * (6 * p.clips.len() + 3) as f64;
    let (advice, advice_by) = match ask_llm(llm_url, reencoded, total, estimated) {
        Some(a) => (a, "llm"),
        None => (if reencoded * 2 > total { "full" } else { "smart" }, "rule"),
    };
    Ok(Prediction {
        clips: planned.into_iter().map(|x| x.1).collect(),
        total_frames: total,
        reencoded_frames: reencoded,
        estimated_secs: estimated,
        encoder_preset: preset.to_string(),
        cpu_features: crate::engine::cpu::estimate_cpu_encode_speed().detected_features,
        advice,
        advice_by,
    })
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

    #[test]
    fn plan_splits_into_head_copy_tail() {
        // 10コマごとのキーフレーム、1コマ=1秒、並べ替えなし
        let pk: Vec<(f64, bool)> = (0..40).map(|i| (i as f64, i % 10 == 0)).collect();
        let p = split_plan(&pk, 3.0, 27.0, 1.0).unwrap();
        assert_eq!((p.head_frames, p.copy_frames, p.tail_frames), (7, 17, 0));
        assert_eq!((p.start_secs, p.end_secs), (3.0, 27.0));
        let p = split_plan(&pk, 2.0, 8.0, 1.0).unwrap();
        assert_eq!((p.head_frames, p.copy_frames, p.tail_frames), (6, 0, 0));
    }

    /// 本物のffmpegで、指定どおりのコマだけが入ること(全コマを元と見比べる)を確かめる。
    #[test]
    #[ignore = "ffmpeg/ffprobe が必要"]
    fn real_smart_cut() {
        let d = std::env::temp_dir().join(format!("om-smart-test-{} 日本語", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let s = |n: &str| d.join(n).to_string_lossy().to_string();
        let ff = |a: &[&str]| assert!(resolve_tool("ffmpeg").args(["-y", "-v", "error"]).args(a).status().unwrap().success());
        // 画素の平均で「どのコマか」を見分けられる素材(testsrc2はコマごとに絵が違う)
        let gray = |f: &str| -> Vec<Vec<u8>> {
            let o = resolve_tool("ffmpeg").args(["-v", "error", "-i", f, "-map", "0:v:0", "-vf", "scale=64:48,format=gray", "-fps_mode", "passthrough", "-f", "rawvideo", "-"]).output().unwrap();
            assert!(o.stderr.is_empty(), "{f}: {}", String::from_utf8_lossy(&o.stderr));
            o.stdout.chunks(64 * 48).map(<[u8]>::to_vec).collect()
        };
        let diff = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| (i32::from(*x) - i32::from(*y)).unsigned_abs()).sum::<u32>() as f64 / a.len() as f64;
        for (src_name, extra) in [("a.mp4", vec![]), ("b.mkv", vec![]), ("c.mp4", vec!["-bf", "0"])] {
            let src = s(src_name);
            let mut a = vec!["-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=20", "-f", "lavfi", "-i", "sine=f=440:r=48000:d=20", "-c:v", "libx264", "-g", "60", "-sc_threshold", "0", "-pix_fmt", "yuv420p"];
            a.extend(extra);
            a.extend(["-c:a", "aac", "-shortest", &src]);
            ff(&a);
            let original = gray(&src);
            for out_ext in ["mp4", "mkv"] {
                // 7.3秒=219コマ目、11.5秒=345コマ目、13.1秒=393コマ目、18.46秒(553コマ目の途中。MKVは版により映像が約0.02秒遅れて始まるので、コマの境目を避ける)
                let clips = vec![clip(&src, 7.3, 11.5), clip(&src, 13.1, 18.46)];
                let wanted: Vec<usize> = (219..345).chain(393..554).collect();
                let out = s(&format!("{src_name}-out.{out_ext}"));
                progress::clear_cancel();
                let r = export(&project(clips, &out), true).unwrap_or_else(|e| panic!("{src_name}->{out_ext}: {e}"));
                let got = gray(&out);
                assert_eq!(got.len(), wanted.len(), "{src_name}->{out_ext}");
                let mut worst = 0.0f64;
                for (i, (g, &w)) in got.iter().zip(&wanted).enumerate() {
                    let d0 = diff(g, &original[w]);
                    worst = worst.max(d0);
                    // 目的のコマが、前後のコマより確実に近い
                    assert!(d0 < diff(g, &original[w - 1]) && d0 < diff(g, &original[w + 1]), "{src_name}->{out_ext} frame {i} is not source frame {w}: {d0}");
                }
                let probe_a = ffprobe(&["-select_streams", "a:0", "-show_entries", "stream=duration", "-of", "csv=p=0", &out]).unwrap();
                println!("{src_name}->{out_ext}: {} frames exact, worst pixel diff {worst:.2}, head/copy/tail {:?}, duration {:.3} (want {:.3}) audio {}", got.len(), r.clips.iter().map(|c| (c.head_frames, c.copy_frames, c.tail_frames)).collect::<Vec<_>>(), r.duration_secs, wanted.len() as f64 / 30.0, probe_a.trim());
                assert!((r.duration_secs - wanted.len() as f64 / 30.0).abs() < 0.12, "{}", r.duration_secs);
            }
            let p = predict(&project(vec![clip(&src, 7.3, 11.5)], ""), "").unwrap();
            assert_eq!((p.total_frames, p.advice_by), (126, "rule"));
            assert!(p.estimated_secs > 0.0 && p.reencoded_frames < 126);
        }
    }
}
