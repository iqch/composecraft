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
    /// Independent of the TCP listener and PhotoCraft composition-session mode.
    /// An AniCraft effect-file session is topmost even without this explicit flag.
    pub topmost: bool,
    pub control_port: u16,
    pub control_token: Option<String>,
    pub composition: bool,
    pub effect_file: Option<String>,
    pub effect_raster: Option<String>,
    pub effect_title: Option<String>,
}

impl Default for GuiOptions {
    fn default() -> Self {
        Self { remoting: false, topmost: false, control_port: 50495, control_token: env::var("COMPOSECRAFT_CONTROL_TOKEN").ok().filter(|token| !token.is_empty()), composition: false, effect_file: None, effect_raster: None, effect_title: None }
    }
}

impl GuiOptions {
    /// Normal GUI/control/composition launches stay in the regular Windows z-order.
    /// AniCraft editing sessions are deliberately pinned above their host.
    pub(crate) fn wants_topmost(&self) -> bool {
        self.topmost || self.effect_file.is_some()
    }
}

pub fn main_entry() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = dispatch(&args);
    if let Err(error) = result {
        eprintln!("ComposeCraft: {error}");
        // Windows GUI builds have no attached console; stderr would be invisible.
        // Only GUI startup failures show a native message box. CLI tools keep stderr.
        #[cfg(all(windows, feature = "gui"))]
        if args.is_empty() || args.first().is_some_and(|arg| arg == "gui" || arg.starts_with('-')) {
            let _ = rfd::MessageDialog::new().set_title("ComposeCraft could not start")
                .set_description(format!("{error}\n\nTry 'composecraft --help' for supported options."))
                .set_level(rfd::MessageLevel::Error).show();
        }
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
    let options = parse_gui_options(args)?;
    start_gui(options)
}

/// Parse GUI options independently of the window, so headless tests can
/// exercise all supported forms of --control and their order.
fn parse_gui_options(args: &[String]) -> Result<GuiOptions, Box<dyn std::error::Error>> {
    parse_gui_options_with_control_env(args, env::var("COMPOSECRAFT_CONTROL_PORT").ok().as_deref())
}

/// The environment is passed explicitly so tests never mutate the process
/// environment (Cargo tests may run in parallel).
fn parse_gui_options_with_control_env(args: &[String], env_port: Option<&str>) -> Result<GuiOptions, Box<dyn std::error::Error>> {
    let mut options = GuiOptions::default();
    if let Some(value) = env_port.map(str::trim).filter(|value| !value.is_empty()) {
        if !value.bytes().all(|digit| digit.is_ascii_digit()) {
            return Err(format!("COMPOSECRAFT_CONTROL_PORT must be a decimal TCP port in 0..=65535, got {value:?}").into());
        }
        options.control_port = value.parse::<u16>().map_err(|_| format!("COMPOSECRAFT_CONTROL_PORT must be a decimal TCP port in 0..=65535, got {value:?}"))?;
        options.remoting = true;
    }
    let mut index = usize::from(args.first().is_some_and(|command| command == "gui"));
    while index < args.len() {
        match args[index].as_str() {
            "--control" => {
                // With no numeric argument, preserve any valid port supplied
                // by COMPOSECRAFT_CONTROL_PORT; otherwise GUI remains standalone.
                if args.get(index + 1).is_some_and(|next| !next.is_empty() && next.bytes().all(|b| b.is_ascii_digit())) {
                    index += 1;
                    options.control_port = args[index].parse::<u16>().map_err(|_| "--control port must be an integer in 0..=65535")?;
                    options.remoting = true;
                }
            }
            "--remoting" => options.remoting = true,
            "--no-control" => options.remoting = false,
            // Window stacking is deliberately separate from API remoting.
            "--topmost" | "--always-on-top" => options.topmost = true,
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
                options.control_port = args.get(index).ok_or("--control-port needs a port")?.parse::<u16>().map_err(|_| "--control-port must be an integer in 0..=65535")?;
                options.remoting = true;
            }
            argument if argument.starts_with("--control-port=") => {
                options.control_port = argument.trim_start_matches("--control-port=").parse::<u16>().map_err(|_| "--control-port must be an integer in 0..=65535")?;
                options.remoting = true;
            }
            argument if argument.starts_with("--control=") => {
                options.control_port = argument.trim_start_matches("--control=").parse::<u16>().map_err(|_| "--control port must be an integer in 0..=65535")?;
                options.remoting = true;
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
        index += 1;
    }
    if options.effect_raster.is_some() && options.effect_file.is_none() { return Err("--anicraft-effect-raster requires --anicraft-effect-file".into()); }
    if options.effect_file.is_some() && options.composition { return Err("AniCraft effects and PhotoCraft sessions are mutually exclusive".into()); }
    Ok(options)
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
    println!("  composecraft [gui] [--control [PORT]] [--control-port PORT] [--no-control] [--topmost]");
    println!("  --topmost (alias --always-on-top) keeps the window above others; off by default");
    println!("  COMPOSECRAFT_CONTROL_PORT=PORT enables the GUI listener without any CLI flags");
    println!("  --control without PORT launches without remoting unless COMPOSECRAFT_CONTROL_PORT is set");
    println!("  An explicit --control PORT overrides the environment; --no-control disables the listener");
    println!("  --control and --composition-session do not enable topmost; AniCraft effect-file sessions do");
    println!("  --control=PORT and --control-port=PORT also work; 0 requests an available local port");
    println!("  Control errors are reported in the GUI; the editor stays open when the port cannot bind");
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

#[cfg(test)]
mod control_arguments_tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<GuiOptions, Box<dyn std::error::Error>> {
        parse_with_env(args, None)
    }

    fn parse_with_env(args: &[&str], port: Option<&str>) -> Result<GuiOptions, Box<dyn std::error::Error>> {
        parse_gui_options_with_control_env(&args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>(), port)
    }

    #[test]
    fn control_supports_positional_and_named_ports() {
        for spelling in [vec!["--control", "7985"], vec!["gui", "--control-port", "7985"],
            vec!["--control-port=7985"], vec!["--control=7985"]] {
            let options = parse(&spelling).expect("valid control invocation");
            assert!(options.remoting);
            assert_eq!(options.control_port, 7985);
        }
        let without_port = parse(&["--control"]).expect("GUI without control port");
        assert!(!without_port.remoting);
        assert!(!parse(&["gui", "--control", "--topmost"]).unwrap().remoting);
        assert!(!parse(&["gui", "--control", "--anicraft-effect-file", "effect.json"]).unwrap().remoting);
        let explicit_port = parse(&["--control", "--control-port", "7985"]).unwrap();
        assert!(explicit_port.remoting);
        assert_eq!(explicit_port.control_port, 7985);
        assert!(!parse(&["--control", "7985", "--no-control"]).unwrap().remoting);
    }

    #[test]
    fn control_environment_enables_a_per_process_listener() {
        for args in [vec![], vec!["gui"], vec!["--control"],
            vec!["--anicraft-effect-file", "effect.json"]] {
            let options = parse_with_env(&args, Some("18765")).expect("valid environment port");
            assert!(options.remoting, "environment listener was disabled for {args:?}");
            assert_eq!(options.control_port, 18765);
        }
        assert!(!parse_with_env(&[], None).unwrap().remoting);
        assert!(!parse_with_env(&["--control"], Some("")).unwrap().remoting);
        assert!(parse_with_env(&[], Some("0")).unwrap().remoting);
        assert_eq!(parse_with_env(&[], Some("0")).unwrap().control_port, 0);
    }

    #[test]
    fn explicit_control_arguments_override_the_environment() {
        let override_port = parse_with_env(&["--control", "21045"], Some("18765")).unwrap();
        assert!(override_port.remoting);
        assert_eq!(override_port.control_port, 21045);
        let named_port = parse_with_env(&["--control-port=21046"], Some("18765")).unwrap();
        assert!(named_port.remoting);
        assert_eq!(named_port.control_port, 21046);
        assert!(!parse_with_env(&["--no-control"], Some("18765")).unwrap().remoting);
        assert!(!parse_with_env(&["--control", "--no-control"], Some("18765")).unwrap().remoting);
        for invalid in ["abc", "-1", "65536", "12xyz"] {
            assert!(parse_with_env(&[], Some(invalid)).is_err(), "invalid environment port {invalid}");
        }
    }

    #[test]
    fn topmost_is_opt_in_and_independent_of_control_and_composition() {
        for spelling in [vec![], vec!["gui"], vec!["--control"], vec!["--control", "7985"],
            vec!["--control-port", "7985"], vec!["--remoting"], vec!["--composition-session"],
            vec!["--no-control"]] {
            let options = parse(&spelling).expect("valid normal GUI launch");
            assert!(!options.wants_topmost(), "unexpected topmost window: {spelling:?}");
            assert!(options.effect_file.is_none());
        }
        for spelling in [vec!["--topmost"], vec!["gui", "--always-on-top"],
            vec!["--control", "7985", "--topmost"], vec!["--composition-session", "--topmost"]] {
            let options = parse(&spelling).expect("explicit topmost GUI launch");
            assert!(options.wants_topmost(), "missing topmost window: {spelling:?}");
        }
    }

    #[test]
    fn anicraft_effect_session_keeps_its_window_above_the_editor() {
        let options = parse(&["--anicraft-effect-file", "effect.json"]).expect("AniCraft session");
        assert!(options.effect_file.is_some());
        assert!(!options.topmost, "effect-file topmost is implied without an explicit flag");
        assert!(options.wants_topmost(), "AniCraft editor must stay above its host");
    }

    #[test]
    fn control_rejects_invalid_ports_without_starting_gui() {
        assert!(parse(&["--control", "99999"]).is_err());
        assert!(parse(&["--control-port", "nonsense"]).is_err());
        assert!(parse(&["--control-port"]).is_err());
        assert!(parse(&["--control", "invalid"]).is_err());
    }
}
