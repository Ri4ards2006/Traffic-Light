use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Terminal;

use traffic_light_typestate::{run_parity_sim, select_next_lane, DynamicIntersection, Mode};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--parity") {
        let (t, g, crc) = run_parity_sim(1_000_000);
        println!("ticks=1000000\ntransitions={t}\ngreen_cycles={g}\ntrace_crc32=0x{crc:08x}");
        return Ok(());
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    stdout.execute(EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut state = DynamicIntersection::new();
    let mut mode = Mode::Day;
    let mut timer = 0i32;
    let mut manual = 0i32;
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(8),
                    Constraint::Length(3),
                ])
                .split(f.area());

            let header = Paragraph::new(format!(
                "Traffic-Light Typestate TUI | Mode: {:?} | Active Lane: {} | Phase: {}",
                mode,
                state.active_lane() + 1,
                state.phase_name()
            ))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Intersection Controller"),
            );
            f.render_widget(header, chunks[0]);

            let mut lines = Vec::new();
            for lane in 0..4u8 {
                let is_active = lane == state.active_lane();
                let (label, color) = if !is_active {
                    ("RED        | Ped: GREEN", Color::Red)
                } else {
                    match state {
                        DynamicIntersection::AllRed(_) => ("RED        | Ped: RED", Color::Red),
                        DynamicIntersection::RedYellow(_) => {
                            ("RED+YELLOW | Ped: RED", Color::Yellow)
                        }
                        DynamicIntersection::Green(_) => ("GREEN      | Ped: LEFT", Color::Green),
                        DynamicIntersection::Yellow(_) => ("YELLOW     | Ped: RED", Color::Yellow),
                    }
                };
                lines.push(Line::from(vec![
                    Span::raw(format!("  Lane {} : ", lane + 1)),
                    Span::styled(
                        label,
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                ]));
            }
            let body = Paragraph::new(lines).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("4-Way Signal Matrix"),
            );
            f.render_widget(body, chunks[1]);

            let help =
                Paragraph::new("Keys: [m] Toggle Day/Night | [1]/[2] Manual Override | [q] Quit")
                    .block(Block::default().borders(Borders::ALL));
            f.render_widget(help, chunks[2]);
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(k) = event::read()? {
                match k.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('m') => {
                        mode = if mode == Mode::Day {
                            Mode::Night
                        } else {
                            Mode::Day
                        };
                    }
                    KeyCode::Char('1') => manual = 1,
                    KeyCode::Char('2') => manual = 2,
                    _ => {}
                }
            }
        }

        if last_tick.elapsed() >= Duration::from_millis(350) {
            last_tick = Instant::now();
            timer += 1;
            let sensors = [30, 20, 50, 18];
            state = match state {
                DynamicIntersection::AllRed(s) if timer >= 2 => {
                    let next =
                        select_next_lane(&sensors, mode.threshold_cm(), manual, s.active_lane);
                    manual = 0;
                    timer = 0;
                    DynamicIntersection::RedYellow(s.to_red_yellow(next))
                }
                DynamicIntersection::RedYellow(s) if timer >= 2 => {
                    timer = 0;
                    DynamicIntersection::Green(s.to_green())
                }
                DynamicIntersection::Green(s) if timer >= mode.green_ticks() => {
                    timer = 0;
                    DynamicIntersection::Yellow(s.to_yellow())
                }
                DynamicIntersection::Yellow(s) if timer >= 3 => {
                    timer = 0;
                    DynamicIntersection::AllRed(s.to_all_red())
                }
                other => other,
            };
        }
    }

    disable_raw_mode()?;
    terminal.backend_mut().execute(LeaveAlternateScreen)?;
    Ok(())
}
