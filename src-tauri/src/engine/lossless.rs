//! 再圧縮なしのカット(2026-12-04新設、LosslessCutと同じ考え方。コードは独自)。
//!
//! 映像・音声のデータを作り直さず(`-c copy`)、指定の区間だけを取り出す。画質・音質は変わらず速い。
//! そのかわり、**映像の開始はキーフレームにしか置けない**ので、指定より少し前(直前のキーフレーム)から始まる。
//! 終了は、欠けの出ない切れ目(指定より数コマ手前になることがある)に合わせる。実際の開始・終了位置は結果で知らせる。

use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::engine::editor::{same_file, Project, MAX_CLIPS};
use crate::engine::sidecar::resolve_tool;
use crate::progress;

const CANCELLED: &str = "書き出しを中止しました / Export cancelled";
const CONTAINERS: [&str; 9] = ["mp4", "mov", "m4v", "mkv", "webm", "ts", "m2ts", "avi", "mpg"];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub requested_start_secs: f64,
    /// 実際に始まる位置(直前のキーフレーム)。
    pub actual_start_secs: f64,
    /// 実際の終了位置。
    pub end_secs: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LosslessResult {
    pub output_paths: Vec<String>,
    pub duration_secs: f64,
    pub segments: Vec<Segment>,
}

pub(crate) fn ffprobe(args: &[&str]) -> Result<String, String> {
    let o = resolve_tool("ffprobe").args(["-v", "error"]).args(args).output().map_err(|e| format!("ffprobeを起動できません / Cannot start ffprobe: {e}"))?;
    if !o.status.success() {
        return Err(format!("読み込めません / Cannot read: {}", String::from_utf8_lossy(&o.stderr).chars().take(300).collect::<String>()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

pub(crate) fn start_offset(path: &str) -> Result<f64, String> {
    Ok(ffprobe(&["-show_entries", "format=start_time", "-of", "csv=p=0", path])?.trim().parse().unwrap_or(0.0))
}

/// ffprobeの読み取り範囲。先頭付近は移動せずに最初から読む(TSは先頭への移動で最初のキーフレームを飛ばす)。
pub(crate) fn read_interval(from: f64, to: f64, offset: f64) -> String {
    if from <= 0.0 {
        format!("%{:.6}", to + offset)
    } else {
        format!("{:.6}%{:.6}", from + offset, to + offset)
    }
}

/// `from`〜`to`秒(ファイル先頭を0とする)にある映像キーフレームの時刻。復号せずパケットの情報だけを読む。
pub fn keyframes(path: &str, from: f64, to: f64) -> Result<Vec<f64>, String> {
    if !(from.is_finite() && to.is_finite() && to >= from) {
        return Err("時刻が不正です / Bad time".into());
    }
    let offset = start_offset(path)?;
    let interval = read_interval(from, to, offset);
    let text = ffprobe(&["-select_streams", "V:0", "-read_intervals", &interval, "-show_entries", "packet=pts_time,flags", "-of", "csv=p=0", path])?;
    let mut v: Vec<f64> = text
        .lines()
        .filter_map(|l| {
            let mut f = l.split(',');
            let t: f64 = f.next()?.trim().parse().ok()?;
            f.next()?.starts_with('K').then_some((t - offset).max(0.0))
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v.dedup();
    Ok(v)
}

/// `t`以前で最も近いキーフレーム。近くに無ければ範囲を広げ、最後はファイル先頭から探す。
pub fn keyframe_before(path: &str, t: f64) -> Result<f64, String> {
    if t <= 0.001 {
        return Ok(0.0);
    }
    for back in [30.0, 180.0, t] {
        if let Some(k) = keyframes(path, t - back, t + 0.5)?.into_iter().filter(|k| *k <= t + 0.001).next_back() {
            return Ok(k);
        }
    }
    Ok(0.0)
}

/// 映像を`key`のキーフレームから`end`まで取り出すとき、欠けや飛びの出ない切れ目を探す。
/// パケットは復号の順に並ぶため、時間だけで切ると境目で数コマ抜ける。「ここまでの全コマが、残りの全コマより先に表示される」
/// 最後の位置で切る。戻り値は(映像のパケット数, 実際の終了位置, 先頭キーフレームの表示の遅れ)。
fn clean_end(path: &str, key: f64, end: f64) -> Result<(usize, f64, f64), String> {
    let offset = start_offset(path)?;
    let interval = read_interval(key - 5.0, end + 3.0, offset);
    let text = ffprobe(&["-select_streams", "V:0", "-read_intervals", &interval, "-show_entries", "packet=pts_time,dts_time,duration_time,flags", "-of", "csv=p=0", path])?;
    let mut delays = Vec::new();
    let packets: Vec<(f64, f64, bool)> = text
        .lines()
        .filter_map(|l| {
            let mut f = l.split(',');
            let pts = f.next()?.trim().parse::<f64>().ok()? - offset;
            delays.push(f.next()?.trim().parse::<f64>().ok().map(|dts| (pts + offset - dts).clamp(0.0, 1.0)));
            let dur = f.next()?.trim().parse().unwrap_or(0.0);
            Some((pts, dur, f.next()?.starts_with('K')))
        })
        .collect();
    let first = packets.iter().position(|(t, _, k)| *k && (t - key).abs() < 0.002 || *k && key == 0.0).ok_or("キーフレームが見つかりません / Keyframe not found")?;
    // 入れ物によっては映像がこの分だけ後ろへずれるため、長さの指定に足す(分からなければ0.2秒)。
    let delay = delays.get(first).copied().flatten().unwrap_or(0.2);
    find_clean_end(&packets[first..], end).map(|(n, e)| (n, e, delay)).ok_or_else(|| "区間が短すぎて切り出せません / The section is too short to cut".to_string())
}

fn find_clean_end(packets: &[(f64, f64, bool)], end: f64) -> Option<(usize, f64)> {
    let mut later_min = vec![f64::INFINITY; packets.len() + 1];
    for i in (0..packets.len()).rev() {
        later_min[i] = later_min[i + 1].min(packets[i].0);
    }
    let (mut max, mut max_end, mut best) = (f64::NEG_INFINITY, 0.0, None);
    for (i, (pts, dur, _)) in packets.iter().enumerate() {
        if *pts > max {
            max = *pts;
            max_end = pts + dur;
        }
        if max >= end - 0.0005 {
            break;
        }
        if later_min[i + 1] > max {
            best = Some((i + 1, max_end));
        }
    }
    best
}

/// `from`秒以降で最初のキーフレームの映像パケット(データのハッシュ, 大きさ)。`from`がNoneならファイルの先頭。
fn first_key_packet(path: &str, at: Option<f64>) -> Result<(String, i64), String> {
    let offset = if at.is_some() { start_offset(path)? } else { 0.0 };
    let interval = match at {
        // TSは移動が不正確なので、少し手前から読む。
        Some(t) => read_interval(t - 5.0, t + 1.0, offset),
        None => "%+#1".to_string(),
    };
    let text = ffprobe(&["-select_streams", "V:0", "-read_intervals", &interval, "-show_data_hash", "md5", "-show_entries", "packet=pts_time,size,flags,data_hash", "-of", "compact=p=0", path])?;
    for line in text.lines() {
        let field = |k: &str| line.split('|').find_map(|f| f.strip_prefix(k).and_then(|v| v.strip_prefix('=')));
        let pts: f64 = field("pts_time").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        if field("flags").is_some_and(|f| f.starts_with('K')) && at.map_or(true, |t| (pts - offset - t).abs() < 0.002 || t == 0.0) {
            return Ok((field("data_hash").unwrap_or("").to_string(), field("size").and_then(|v| v.parse().ok()).unwrap_or(-1)));
        }
        if at.is_none() {
            break;
        }
    }
    Err("キーフレームが見つかりません / Keyframe not found".into())
}

/// つなげられるかを判断するための、ストリーム構成の要約(コーデックの初期化データまで一致が必要)。
pub(crate) fn signature(path: &str) -> Result<String, String> {
    ffprobe(&[
        "-show_data_hash",
        "md5",
        "-show_entries",
        "stream=codec_type,codec_name,profile,width,height,pix_fmt,sample_rate,channels,extradata_hash",
        "-of",
        "compact",
        path,
    ])
}

fn is_ts(ext: &str) -> bool {
    matches!(ext, "ts" | "m2ts" | "mpg")
}

fn extension(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// 再圧縮なしでは反映できない設定があれば、その一覧を返す。
pub(crate) fn needs_reencode(p: &Project) -> Vec<&'static str> {
    let mut v = Vec::new();
    let mut add = |cond: bool, name| {
        if cond {
            v.push(name);
        }
    };
    add(p.clips.iter().any(|c| c.speed != 1.0), "速度 / speed");
    add(p.clips.iter().any(|c| c.volume != 1.0), "音量 / volume");
    add(p.clips.iter().any(|c| c.rotate != 0 || c.flip_h), "回転・反転 / rotate, mirror");
    add(p.clips.iter().any(|c| c.brightness != 0.0 || c.contrast != 1.0 || c.saturation != 1.0), "色の調整 / colors");
    add(p.clips.len() > 1 && p.transition_secs > 0.0, "クロスフェード / crossfade");
    add(p.fade_in_secs > 0.0 || p.fade_out_secs > 0.0, "フェード / fades");
    add(!p.titles.is_empty(), "テロップ / titles");
    add(p.bgm_path.as_deref().is_some_and(|s| !s.is_empty()), "BGM / music");
    v
}

pub(crate) fn run_ffmpeg(args: &[String]) -> Result<(), String> {
    let mut child = resolve_tool("ffmpeg")
        .args(["-y", "-hide_banner", "-v", "error", "-nostats"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpegを起動できません / Cannot start ffmpeg: {e}"))?;
    let mut err = child.stderr.take().ok_or("stderr")?;
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = err.read_to_end(&mut b);
        let s = String::from_utf8_lossy(&b).to_string();
        let skip = s.chars().count().saturating_sub(800);
        s.chars().skip(skip).collect::<String>()
    });
    let status = loop {
        if progress::is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let tail = reader.join().unwrap_or_default();
    if status.success() {
        Ok(())
    } else {
        Err(format!("再圧縮なしの書き出しに失敗しました(出力形式を.mkvにすると通る場合があります) / Lossless export failed (try .mkv): {tail}"))
    }
}

/// クリップの区間を再圧縮せずに書き出す。`merge`なら1本につなげ、そうでなければ`名前-1.mp4`のように分けて保存する。
pub fn export(p: &Project, merge: bool) -> Result<LosslessResult, String> {
    if p.clips.is_empty() || p.clips.len() > MAX_CLIPS {
        return Err(format!("クリップは1〜{MAX_CLIPS}本です / 1 to {MAX_CLIPS} clips"));
    }
    let blocked = needs_reencode(p);
    if !blocked.is_empty() {
        return Err(format!(
            "次の設定は再圧縮が必要です。外すか、通常の書き出しを使ってください / These need re-encoding; reset them or use the normal export: {}",
            blocked.join(", ")
        ));
    }
    let out = PathBuf::from(&p.output_path);
    let ext = extension(&out);
    if !CONTAINERS.contains(&ext.as_str()) {
        return Err("出力の拡張子は、元のファイルと同じか .mkv にしてください / Use the source extension or .mkv".into());
    }
    for c in &p.clips {
        let src = extension(Path::new(&c.path));
        if is_ts(&src) && ext != src {
            return Err(format!("TS/MPEG系の動画は、出力も .{src} にしてください / TS and MPEG files must keep .{src}"));
        }
        if ext != "mkv" && ext != src {
            return Err(format!("出力の拡張子は .{src} か .mkv にしてください / Output must be .{src} or .mkv"));
        }
        if !(c.start_secs.is_finite() && c.end_secs.is_finite() && c.start_secs >= 0.0 && c.end_secs - c.start_secs >= 0.1) {
            return Err("クリップの時刻が不正です / Bad clip time".into());
        }
    }
    let single = merge || p.clips.len() == 1;
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("cut").to_string();
    let targets: Vec<PathBuf> = if single { vec![out.clone()] } else { (1..=p.clips.len()).map(|i| out.with_file_name(format!("{stem}-{i}.{ext}"))).collect() };
    for t in &targets {
        if p.clips.iter().any(|c| same_file(Path::new(&c.path), t)) {
            return Err("出力先が元のファイルと同じです。別の名前にしてください / Output must differ from the input files".into());
        }
        // 保存画面で上書きを確認していない連番のファイルは、勝手に消さない。
        if !single && t.exists() {
            return Err(format!("すでにあるファイルは上書きしません。別の名前にしてください / Already exists: {}", t.display()));
        }
    }
    if merge && p.clips.len() > 1 {
        if is_ts(&ext) {
            return Err("TS/MPEG系は、再圧縮なしでつなぐと時刻がずれるためつなげません。「1本につなげる」を外してください / TS and MPEG cuts cannot be joined losslessly here; turn off joining".into());
        }
        let first = signature(&p.clips[0].path)?;
        for c in &p.clips[1..] {
            if c.path != p.clips[0].path && signature(&c.path)? != first {
                return Err("形式(コーデック・解像度・音声など)が違う動画は、再圧縮なしではつなげられません。「1本につなげる」を外すか、通常の書き出しを使ってください / These videos differ in codec or format and cannot be joined without re-encoding".into());
            }
        }
    }

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    // 一時ファイルは出力先と同じ場所に作る(大きな動画でもシステムドライブを使わず、名前の変更で完成できる)。
    let work = out.with_file_name(format!(".open-media-cut-{stamp}"));
    std::fs::create_dir_all(&work).map_err(|e| format!("出力先に書けません / Cannot write: {e}"))?;
    let result = write(p, &targets, &work, &ext, merge);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn write(p: &Project, targets: &[PathBuf], work: &Path, ext: &str, merge: bool) -> Result<LosslessResult, String> {
    let n = p.clips.len();
    let mut parts = Vec::new();
    let mut segments = Vec::new();
    for (i, c) in p.clips.iter().enumerate() {
        progress::emit("edit-progress", serde_json::json!({ "done": i, "total": n, "lossless": true }));
        let key = keyframe_before(&c.path, c.start_secs)?;
        let (frames, end, delay) = clean_end(&c.path, key, c.end_secs)?;
        let part = work.join(format!("part{i}.{ext}"));
        let wanted = first_key_packet(&c.path, Some(key))?;
        // ffmpegの位置指定は入れ物によって少し手前へずれ、1つ前のキーフレームから始まることがある。
        // 出力の先頭が目的のキーフレームかを照合し、違えば指定を後ろへずらして切り直す。
        let mut matched = false;
        for nudge in [0.001, 0.14, 0.27] {
            let mut a: Vec<String> = Vec::new();
            if key > 0.0 {
                a.extend(["-ss".into(), format!("{:.6}", key + nudge)]);
            }
            a.extend(["-i".into(), c.path.clone(), "-t".into(), format!("{:.6}", end - key + delay + 0.001), "-frames:v".into(), frames.to_string()]);
            a.extend(["-map", "0:V:0", "-map", "0:a?"].map(String::from));
            if extension(Path::new(&c.path)) == ext {
                a.extend(["-map", "0:s?"].map(String::from));
            }
            a.extend(["-c", "copy", "-avoid_negative_ts", "make_zero"].map(String::from));
            a.push(part.to_string_lossy().to_string());
            run_ffmpeg(&a)?;
            let Ok(got) = first_key_packet(&part.to_string_lossy(), None) else { continue };
            // TSは入れ物の都合でキーフレームに数十バイトの違いが出るため、大きさで照合する。
            let ts = is_ts(ext);
            if got.0 == wanted.0 || (ts && (got.1 - wanted.1).abs() <= 64) {
                matched = true;
                break;
            }
            if key <= 0.0 {
                break;
            }
        }
        if !matched {
            return Err("この動画は、指定の位置で正確に切り出せませんでした。通常の書き出しを使ってください / Could not cut this video exactly at the keyframe; use the normal export".into());
        }
        parts.push(part);
        segments.push(Segment { requested_start_secs: c.start_secs, actual_start_secs: key, end_secs: end });
    }
    if merge && n > 1 {
        let list = work.join("list.txt");
        // 一覧には同じフォルダ内の部品名だけを書く(元の場所の文字を引用符で扱わずに済む)。
        // 部品の長さも書く(ffmpeg 6.1はMKVの部品の長さを長く見積もり、つなぎ目に空きが出る)。
        let text: String = segments.iter().enumerate().map(|(i, s)| format!("file 'part{i}.{ext}'\nduration {:.6}\n", s.end_secs - s.actual_start_secs)).collect();
        std::fs::write(&list, text).map_err(|e| e.to_string())?;
        let joined = work.join(format!("joined.{ext}"));
        // 構成の一致は確認済みなので、自動変換(キーフレームへの設定データの付け足し)はさせない。
        let mut a: Vec<String> = ["-f", "concat", "-safe", "0", "-auto_convert", "0", "-i"].map(String::from).to_vec();
        a.push(list.to_string_lossy().to_string());
        a.extend(["-map", "0", "-c", "copy"].map(String::from));
        a.push(joined.to_string_lossy().to_string());
        run_ffmpeg(&a)?;
        parts = vec![joined];
    }
    // すべて作れてから、出力先の名前にする(失敗・中止で既存のファイルを壊さない)。
    let mut duration = 0.0;
    let mut output_paths = Vec::new();
    for (part, target) in parts.iter().zip(targets) {
        std::fs::rename(part, target).map_err(|e| format!("出力先へ保存できません / Cannot save: {e}"))?;
        let path = target.to_string_lossy().to_string();
        duration += crate::engine::probe::probe(&path)?.duration_secs;
        output_paths.push(path);
    }
    Ok(LosslessResult { output_paths, duration_secs: duration, segments })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::editor::Clip;

    fn clip(path: &str, s: f64, e: f64) -> Clip {
        Clip { path: path.into(), start_secs: s, end_secs: e, speed: 1.0, volume: 1.0, rotate: 0, flip_h: false, brightness: 0.0, contrast: 1.0, saturation: 1.0 }
    }

    fn project(clips: Vec<Clip>, out: &str) -> Project {
        Project { clips, width: 320, height: 240, fps: 30.0, transition_secs: 0.0, fade_in_secs: 0.0, fade_out_secs: 0.0, titles: vec![], bgm_path: None, bgm_volume: 1.0, crf: 23, output_path: out.into() }
    }

    #[test]
    fn cut_point_never_leaves_a_hole() {
        // 復号の順: I0 P3 B1 B2 P6 B4 B5 (時刻=コマ番号)
        let v: Vec<(f64, f64, bool)> = [0.0, 3.0, 1.0, 2.0, 6.0, 4.0, 5.0].iter().map(|t| (*t, 1.0, *t == 0.0)).collect();
        assert_eq!(find_clean_end(&v, 5.0), Some((4, 4.0)));
        assert_eq!(find_clean_end(&v, 7.0), Some((7, 7.0)));
        assert_eq!(find_clean_end(&v, 0.0), None);
    }

    #[test]
    fn effects_are_refused() {
        let mut p = project(vec![clip("a.mp4", 0.0, 1.0)], "o.mp4");
        p.clips[0].speed = 2.0;
        p.fade_in_secs = 1.0;
        let e = export(&p, true).unwrap_err();
        assert!(e.contains("speed") && e.contains("fades"), "{e}");
    }

    /// 本物のffmpegで、取り出したデータが元と1バイトも違わないことをパケットのハッシュで確かめる。
    #[test]
    #[ignore = "ffmpeg/ffprobe が必要"]
    fn real_lossless_cut() {
        let d = std::env::temp_dir().join(format!("om-cut-test-{} 日本語 it's", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let s = |n: &str| d.join(n).to_string_lossy().to_string();
        let ff = |a: &[&str]| assert!(resolve_tool("ffmpeg").args(["-y", "-v", "error"]).args(a).status().unwrap().success());
        let hashes = |f: &str, map: &str| -> Vec<String> {
            let o = resolve_tool("ffmpeg").args(["-v", "error", "-i", f, "-map", map, "-c", "copy", "-f", "framemd5", "-"]).output().unwrap();
            String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split(',').nth(5).map(|x| x.trim().to_string())).collect()
        };
        for ext in ["mp4", "mkv", "mov", "ts"] {
            let src = s(&format!("src.{ext}"));
            // 30fps・2秒ごとのキーフレーム、Bフレームあり
            ff(&["-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=20", "-f", "lavfi", "-i", "sine=f=440:r=48000:d=20", "-c:v", "libx264", "-g", "60", "-keyint_min", "60", "-sc_threshold", "0", "-c:a", "aac", "-shortest", &src]);
            let k = keyframes(&src, 0.0, 20.0).unwrap();
            assert!((k[1] - k[0] - 2.0).abs() < 0.01, "{ext} {k:?}");
            assert!((keyframe_before(&src, 7.3).unwrap() - 6.0).abs() < 0.05, "{ext}");

            progress::clear_cancel();
            let out = s(&format!("one.{ext}"));
            let r = export(&project(vec![clip(&src, 7.3, 11.0)], &out), true).unwrap();
            assert!((r.segments[0].actual_start_secs - 6.0).abs() < 0.05, "{ext}");
            // TSは音声と映像の開始がそろわない分、全体の長さがやや長くなる。
            assert!((r.duration_secs - 5.0).abs() < if ext == "ts" { 0.4 } else { 0.25 }, "{ext} {}", r.duration_secs);
            assert!(r.segments[0].end_secs <= 11.001 && r.segments[0].end_secs > 10.8, "{ext} {}", r.segments[0].end_secs);
            // コマの飛びが無い(隣り合う表示時刻の差がすべて1コマ分)。
            let t = ffprobe(&["-select_streams", "v:0", "-show_entries", "frame=pts_time", "-of", "csv=p=0", &out]).unwrap();
            let t: Vec<f64> = t.lines().filter_map(|l| l.trim_end_matches(',').parse().ok()).collect();
            let bad: Vec<_> = t.windows(2).filter(|w| (w[1] - w[0] - 1.0 / 30.0).abs() >= 0.003).collect();
            assert!(bad.is_empty(), "{ext} frames={} bad={bad:?} first={:?} last={:?}", t.len(), t.first(), t.last());
            for map in ["0:v:0", "0:a:0"] {
                let (a, b) = (hashes(&src, map), hashes(&out, map));
                let known: std::collections::HashSet<&String> = a.iter().collect();
                let same = b.iter().filter(|h| known.contains(h)).count();
                println!("{ext} {map}: {same}/{} packets identical, duration {:.3}", b.len(), r.duration_secs);
                // TSは入れ物の都合でキーフレームに設定データが付き直るため、完全一致でない場合がある。
                assert!(!b.is_empty() && same * 100 >= b.len() * if ext == "ts" { 90 } else { 100 }, "{ext} {map} {same}/{}", b.len());
            }
            // 先頭の映像パケットは、元の6秒のキーフレームそのもの。
            if ext != "ts" {
                assert_eq!(hashes(&out, "0:v:0")[0], hashes(&src, "0:v:0")[180], "{ext}");
            }

            let merged = s(&format!("merged.{ext}"));
            // ffmpegの版によってはMKVの映像が約0.02秒遅れて始まるので、2本目は境目の少し後を指定する。
            let clips = vec![clip(&src, 0.0, 4.0), clip(&src, 10.05, 14.0)];
            if ext == "ts" {
                assert!(export(&project(clips.clone(), &merged), true).unwrap_err().contains("cannot be joined"));
                assert_eq!(export(&project(clips, &s("sep.ts")), false).unwrap().output_paths.len(), 2);
                continue;
            }
            let r = export(&project(clips.clone(), &merged), true).unwrap();
            println!("{ext} merged duration {:.3}", r.duration_secs);
            assert!((r.duration_secs - 8.0).abs() < 0.4, "{ext} {}", r.duration_secs);
            let o = resolve_tool("ffmpeg").args(["-v", "error", "-i", &merged, "-f", "null", "-"]).output().unwrap();
            assert!(o.status.success() && o.stderr.is_empty(), "{ext} decode: {}", String::from_utf8_lossy(&o.stderr));
            // つないだ後も、全パケットが元と同じ。復号した全コマも元のコマと一致する。
            for map in ["0:v:0", "0:a:0"] {
                let (a, b) = (hashes(&src, map), hashes(&merged, map));
                let known: std::collections::HashSet<&String> = a.iter().collect();
                let different = b.iter().filter(|h| !known.contains(h)).count();
                assert_eq!(different, 0, "{ext} merged {map}: {different}/{} differ", b.len());
            }
            let decoded = |f: &str| -> Vec<String> {
                let o = resolve_tool("ffmpeg").args(["-v", "error", "-i", f, "-map", "0:v:0", "-f", "framemd5", "-"]).output().unwrap();
                String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split(',').nth(5).map(|x| x.trim().to_string())).collect()
            };
            let (a, b) = (decoded(&src), decoded(&merged));
            let known: std::collections::HashSet<&String> = a.iter().collect();
            assert!(b.len() > 200 && b.iter().all(|h| known.contains(h)), "{ext} decoded frames differ");

            let r = export(&project(clips.clone(), &s(&format!("sep.{ext}"))), false).unwrap();
            assert_eq!(r.output_paths.len(), 2);
            assert!(export(&project(clips, &s(&format!("sep.{ext}"))), false).unwrap_err().contains("exists"));
        }
        // 形式の違う動画はつなげない / 元のファイルへは書かない / 中止で既存ファイルを壊さない
        let other = s("other.mp4");
        ff(&["-f", "lavfi", "-i", "testsrc=s=640x360:r=25:d=3", "-c:v", "libx264", &other]);
        let p = project(vec![clip(&s("src.mp4"), 0.0, 2.0), clip(&other, 0.0, 2.0)], &s("mix.mp4"));
        assert!(export(&p, true).unwrap_err().contains("cannot be joined"));
        assert!(export(&project(vec![clip(&other, 0.0, 2.0)], &other), true).unwrap_err().contains("differ"));
        std::fs::write(s("keep.mp4"), b"keep").unwrap();
        progress::request_cancel();
        assert_eq!(export(&project(vec![clip(&other, 0.0, 2.0)], &s("keep.mp4")), true).unwrap_err(), CANCELLED);
        progress::clear_cancel();
        assert_eq!(std::fs::read(s("keep.mp4")).unwrap(), b"keep");
        assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(".open-media-cut")));
    }
}
