//! Banc d'essai vidéo pour ReFlesh.
//!
//! Mesure, sur une ou deux vidéos :
//! - le temps de préparation (preroll) ;
//! - le temps jusqu'à la première image ;
//! - le temps de bascule vers une vidéo préchargée ;
//! - la cadence réelle et le facteur temps réel ;
//! - les décodeurs effectivement utilisés.
//!
//! Usage : `video-bench <A> [B] [--runs N] [--seconds S]`

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app::AppSink;

struct Player {
    pipeline: gst::Pipeline,
    sink: AppSink,
}

impl Player {
    fn new(file: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let pipeline = gst::Pipeline::new();
        let src = gst::ElementFactory::make("filesrc")
            .property("location", file)
            .build()?;
        let decode = gst::ElementFactory::make("decodebin").build()?;
        let convert = gst::ElementFactory::make("videoconvert").build()?;
        let caps = gstreamer_video::VideoCapsBuilder::new()
            .format(gstreamer_video::VideoFormat::Rgba)
            .build();
        let filter = gst::ElementFactory::make("capsfilter")
            .property("caps", &caps)
            .build()?;
        let sink = AppSink::builder()
            .caps(&caps)
            .max_buffers(4)
            .sync(true)
            .build();
        let sink_element: gst::Element = sink.clone().upcast();
        // Le son est drainé pour que qtdemux ne tombe pas en « not-linked » ;
        // la mesure de synchro audio réelle se fera avec un vrai sink plus tard.
        let audio = gst::ElementFactory::make("fakesink")
            .property("sync", true)
            .build()?;

        pipeline.add_many([&src, &decode, &convert, &filter, &sink_element, &audio])?;
        gst::Element::link_many([&src, &decode])?;
        gst::Element::link_many([&convert, &filter, &sink_element])?;

        // decodebin expose ses pads après analyse : on ne branche que la vidéo.
        let convert_weak = convert.downgrade();
        let audio_weak = audio.downgrade();
        decode.connect_pad_added(move |_decode, pad| {
            let name = pad.name();
            let media = pad
                .current_caps()
                .as_ref()
                .and_then(|caps| caps.structure(0))
                .map(|structure| structure.name().to_string())
                .unwrap_or_default();
            let target = if media.starts_with("video/") {
                convert_weak.upgrade()
            } else if media.starts_with("audio/") {
                audio_weak.upgrade()
            } else {
                None
            };
            let Some(target) = target else {
                return;
            };
            let Some(sink_pad) = target.static_pad("sink") else {
                return;
            };
            if sink_pad.is_linked() {
                return;
            }
            if let Err(error) = pad.link(&sink_pad) {
                eprintln!("liaison {name} -> {} : {error}", target.name());
            }
        });

        Ok(Self { pipeline, sink })
    }

    /// Passe en PAUSED et attend que le pipeline soit prerollé.
    fn preroll(&self) -> Result<Duration, Box<dyn std::error::Error>> {
        let started = Instant::now();
        self.pipeline.set_state(gst::State::Paused)?;
        let (result, _, _) = self.pipeline.state(gst::ClockTime::from_seconds(10));
        if let Err(error) = result {
            self.dump_bus();
            return Err(error.into());
        }
        Ok(started.elapsed())
    }

    /// Passe en PLAYING et renvoie le délai jusqu'à la première image.
    fn play(&self) -> Result<Duration, Box<dyn std::error::Error>> {
        let started = Instant::now();
        self.pipeline.set_state(gst::State::Playing)?;
        let sample = self
            .sink
            .try_pull_sample(gst::ClockTime::from_seconds(5))
            .ok_or("aucune image reçue")?;
        let elapsed = started.elapsed();
        drop(sample);
        Ok(elapsed)
    }

    /// Laisse tourner le pipeline et compte les images réellement reçues.
    /// Renvoie aussi le PTS de la dernière image, qui est la vraie position vidéo
    /// (la position du pipeline est polluée par la branche audio).
    fn run_for(
        &self,
        duration: Duration,
    ) -> Result<(u64, f64, f64), Box<dyn std::error::Error>> {
        let started = Instant::now();
        let mut frames = 0u64;
        let mut position = 0.0;
        while started.elapsed() < duration {
            if let Some(sample) = self
                .sink
                .try_pull_sample(gst::ClockTime::from_mseconds(20))
            {
                frames += 1;
                if let Some(pts) = sample.buffer().and_then(|buffer| buffer.pts()) {
                    position = pts.mseconds() as f64 / 1000.0;
                }
            }
        }
        Ok((frames, started.elapsed().as_secs_f64(), position))
    }

    fn decoders(&self) -> Vec<String> {
        let mut names = Vec::new();
        for element in self.pipeline.iterate_recurse() {
            let Ok(element) = element else {
                continue;
            };
            let Some(factory) = element.factory() else {
                continue;
            };
            let name = factory.name().to_string();
            if name.contains("dec") || name.contains("d3d11") || name.contains("nv") {
                names.push(name);
            }
        }
        names.sort();
        names.dedup();
        names
    }

    fn stop(&self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }

    fn dump_bus(&self) {
        let Some(bus) = self.pipeline.bus() else {
            return;
        };
        while let Some(message) = bus.pop() {
            match message.view() {
                gst::MessageView::Error(error) => {
                    let source = error
                        .src()
                        .map(|src| src.name().to_string())
                        .unwrap_or_default();
                    let debug = error
                        .debug()
                        .map(|debug| debug.to_string())
                        .unwrap_or_default();
                    eprintln!("bus error [{source}]: {} | {debug}", error.error());
                }
                gst::MessageView::Warning(warning) => {
                    let debug = warning
                        .debug()
                        .map(|debug| debug.to_string())
                        .unwrap_or_default();
                    eprintln!("bus warning: {} | {debug}", warning.error());
                }
                _ => {}
            }
        }
    }
}

struct Report {
    preroll_ms: f64,
    first_frame_ms: f64,
    switch_ms: f64,
    fps: f64,
    realtime: f64,
    preroll_b_ms: f64,
    decoders_a: Vec<String>,
    decoders_b: Vec<String>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("video-bench: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    let mut runs = 1usize;
    let mut seconds = 5.0f64;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--runs" => runs = args.next().ok_or("--runs attend un nombre")?.parse()?,
            "--seconds" => seconds = args.next().ok_or("--seconds attend un nombre")?.parse()?,
            other => files.push(PathBuf::from(other)),
        }
    }
    let (Some(file_a), file_b) = (files.first(), files.get(1)) else {
        return Err("usage: video-bench <A> [B] [--runs N] [--seconds S]".into());
    };

    gst::init()?;
    println!("gstreamer {}", gst::version_string());

    for run in 1..=runs {
        let a = Player::new(file_a)?;
        let preroll = a.preroll()?;
        let first_frame = a.play()?;
        let decoders_a = a.decoders();
        let (frames, elapsed, position) = a.run_for(Duration::from_secs_f64(seconds))?;

        let mut switch_ms = f64::NAN;
        let mut decoders_b = Vec::new();
        let mut preroll_b = Duration::ZERO;
        if let Some(file_b) = file_b {
            let b = Player::new(file_b)?;
            preroll_b = b.preroll()?;
            decoders_b = b.decoders();
            let take = Instant::now();
            b.pipeline.set_state(gst::State::Playing)?;
            if b.sink
                .try_pull_sample(gst::ClockTime::from_seconds(5))
                .is_none()
            {
                return Err("aucune image reçue après bascule".into());
            }
            switch_ms = take.elapsed().as_secs_f64() * 1000.0;
            let _ = a.pipeline.set_state(gst::State::Paused);
            let _ = b.run_for(Duration::from_secs_f64(seconds))?;
            b.stop();
        }
        a.stop();

        let report = Report {
            preroll_ms: preroll.as_secs_f64() * 1000.0,
            first_frame_ms: first_frame.as_secs_f64() * 1000.0,
            switch_ms,
            fps: frames as f64 / elapsed,
            realtime: position / elapsed,
            preroll_b_ms: preroll_b.as_secs_f64() * 1000.0,
            decoders_a,
            decoders_b,
        };
        println!(
            "run={run} preroll_ms={:.0} first_frame_ms={:.0} switch_ms={:.0} fps={:.1} position_s={:.2} play_s={:.2} realtime={:.2} preroll_b_ms={:.0} decoders_a=[{}] decoders_b=[{}]",
            report.preroll_ms,
            report.first_frame_ms,
            report.switch_ms,
            report.fps,
            position,
            elapsed,
            report.realtime,
            report.preroll_b_ms,
            report.decoders_a.join(","),
            report.decoders_b.join(","),
        );
    }
    Ok(())
}
