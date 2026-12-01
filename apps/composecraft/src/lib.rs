#![forbid(unsafe_code)]

#[cfg(feature = "gui")]
mod gui;
#[cfg(feature = "gui")]
pub mod icon_assets;
#[cfg(feature = "gui")]
mod composition;
#[cfg(feature = "gui")]
mod diagnostics;
#[cfg(feature = "gui")]
mod fx_session;
#[cfg(feature = "python")]
mod python;

mod mcp;

use composition_core::{GraphInputAdapter, JsonGraphAdapter, NodeOp};
use composition_engine::{render_prepared, FrameSources};
use composecraft_automation::Controller;
use composition_core::Graph;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};

#[derive(Clone)]
pub struct GuiOptions {
    pub remoting: bool,
    pub control_port: u16,
    pub control_token: Option<String>,
    pub composition: bool,
    pub effect_file: Option<String>,
    pub effect_raster: Option<String>,
    pub effect_title: Option<String>,
}

impl Default for GuiOptions {
    fn default() -> Self {
        Self { remoting: false, control_port: 50495, control_token: env::var("COMPOSECRAFT_CONTROL_TOKEN").ok().filter(|token| !token.is_empty()), composition: false, effect_file: None, effect_raster: None, effect_title: None }
    }
}

pub fn main_entry() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = dispatch(&args);
    if let Err(error) = result {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn dispatch(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if matches!(args.first().map(String::as_str), Some("help" | "--help" | "-h")) { help(); return Ok(()); }
    if matches!(args.first().map(String::as_str), Some("agent")) && args.len() == 1 { return agent(); }
    if matches!(args.first().map(String::as_str), Some("mcp")) { return mcp::serve(&args[1..]); }
    if matches!(args.first().map(String::as_str), Some("demo")) && args.len() == 1 { return demo(); }
    if matches!(args.first().map(String::as_str), Some("check")) && args.len() == 1 { return check(); }
    if matches!(args.first().map(String::as_str), Some("compose-check")) && args.len() == 2 { return compose_check(&args[1]); }
    if matches!(args.first().map(String::as_str), Some("compose-render")) && args.len() == 3 { return compose_render(&args[1], &args[2]); }
    #[cfg(feature = "python")]
    if args.first().is_some_and(|command| command == "python") && args.len() == 2 { return python::run_file(&args[1]); }
    let mut options = GuiOptions::default();
    let mut index = usize::from(args.first().is_some_and(|command| command == "gui"));
    while index < args.len() {
        match args[index].as_str() {
            "--control" | "--remoting" => options.remoting = true,
            "--no-control" => options.remoting = false,
            "--composition-session" => options.composition = true,
            "--anicraft-effect-file" => {
                index += 1;
                options.effect_file = Some(args.get(index).ok_or("--anicraft-effect-file needs a path")?.to_string());
            }
            "--anicraft-effect-raster" => {
                index += 1;
                options.effect_raster = Some(args.get(index).ok_or("--anicraft-effect-raster needs a PNG file path")?.to_string());
            }
            "--anicraft-effect-title" => {
                index += 1;
                options.effect_title = Some(args.get(index).ok_or("--anicraft-effect-title needs a title")?.to_string());
            }
            "--control-port" => {
                index += 1;
                options.control_port = args.get(index).ok_or("--control-port needs a port")?.parse::<u16>()?;
                options.remoting = true;
            }
            argument if argument.starts_with("--control-port=") => {
                options.control_port = argument.trim_start_matches("--control-port=").parse::<u16>()?;
                options.remoting = true;
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
        index += 1;
    }
    if options.effect_raster.is_some() && options.effect_file.is_none() { return Err("--anicraft-effect-raster requires --anicraft-effect-file".into()); }
    if options.effect_file.is_some() && options.composition { return Err("AniCraft effects and PhotoCraft sessions are mutually exclusive".into()); }
    start_gui(options)
}

#[cfg(feature = "gui")]
fn start_gui(options: GuiOptions) -> Result<(), Box<dyn std::error::Error>> {
    gui::start(options)
}
#[cfg(not(feature = "gui"))]
fn start_gui(_options: GuiOptions) -> Result<(), Box<dyn std::error::Error>> {
    Err("GUI feature is disabled; build with --features gui".into())
}

fn help() {
    println!("ComposeCraft 0.3 — composition-core / composition-engine");
    println!("  composecraft [gui] [--control] [--control-port PORT]");
    println!("  cc --composition-session - PhotoCraft Composition editor session");
    println!("  cc --anicraft-effect-file SCRIPT.json --anicraft-effect-raster FRAME.png --anicraft-effect-title TITLE - embedded AniCraft editor");
    println!("  composecraft demo     - render a sample graph in CLI");
    println!("  composecraft agent    - legacy JSON lines on stdin (NOT MCP)");
    println!("  composecraft-cli mcp --automation-read-root DIR --automation-write-root DIR - restricted stdio MCP tools");
    println!("  composecraft check    - validate demo graph");
    println!("  composecraft-cli compose-check SCRIPT.json          - validate and normalize a script");
    println!("  composecraft-cli compose-render SCRIPT.json OUT.rgba32f - render pixels to raw linear-premultiplied RGBA32F");
    println!("  COMPOSECRAFT_CONTROL_TOKEN - optional 64-hex local control credential");
    #[cfg(feature = "python")]
    println!("  composecraft python path.py - run embedded Python script");
}

fn demo() -> Result<(), Box<dyn std::error::Error>> {
    let (graph, output) = Graph::demo()?;
    let prepared = composition_core::PreparedGraph::new(graph.clone(), composition_core::RenderSettings::for_output(output, 2, 2))?;
    let frame = render_prepared(&prepared, &FrameSources::default())?;
    println!("Graph: {} nodes, frame: {}x{}", graph.nodes().len(), frame.width, frame.height);
    if let Some(pixel) = frame.pixel(0, 0) { println!("Pixel, linear straight RGBA: {:?}", pixel.straight()); }
    println!("Graph JSON:\n{}", serde_json::to_string_pretty(&graph)?);
    Ok(())
}

fn check() -> Result<(), Box<dyn std::error::Error>> {
    let (graph, output) = Graph::demo()?;
    graph.validate()?;
    let prepared = composition_core::PreparedGraph::new(graph, composition_core::RenderSettings::for_output(output, 2, 2))?;
    render_prepared(&prepared, &FrameSources::default())?;
    println!("OK: graph and sample renderer");
    Ok(())
}

fn compose_check(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    let prepared = JsonGraphAdapter.prepare(&bytes)?;
    println!("ComposeCraft graph OK: {} nodes; {}x{}; frame {}/{}..{}; output node {}", prepared.graph.nodes().len(), prepared.render.width, prepared.render.height, prepared.render.frame, prepared.render.first_frame, prepared.render.last_frame, prepared.render.output);
    Ok(())
}

fn compose_render(path: &str, output: &str) -> Result<(), Box<dyn std::error::Error>> {
    let prepared = JsonGraphAdapter.prepare(&fs::read(path)?)?;
    if prepared.graph.nodes().iter().any(|node| !node.disabled && matches!(node.op, NodeOp::Read { .. } | NodeOp::ImageInput)) {
        return Err("headless raw renderer currently accepts only graphs without external image sources; use the GUI file adapter for Read".into());
    }
    let frame = render_prepared(&prepared, &FrameSources::default())?;
    let mut bytes = Vec::with_capacity(frame.pixels.len() * 16);
    for pixel in &frame.pixels {
        for channel in pixel.rgba { bytes.extend_from_slice(&channel.to_le_bytes()); }
    }
    fs::write(output, bytes)?;
    println!("ComposeCraft rendered {}x{} RGBA32F linear premultiplied pixels to {output}", frame.width, frame.height);
    Ok(())
}

fn agent() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let mut controller = Controller::new();
    eprintln!("ComposeCraft headless JSON-lines control started (not an MCP endpoint)");
    for line in stdin.lock().lines() {
        let line = line?;
        if line.is_empty() { continue; }
        writeln!(stdout, "{}", controller.handle_line(&line))?;
        stdout.flush()?;
    }
    Ok(())
}
