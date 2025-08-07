use chrono::{Datelike, TimeZone};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Style, Modifier},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Gauge},
    Frame,
};

use crate::app::{App, PomodoroMode};

pub fn ui(frame: &mut Frame, app: &App) {
    // First split into left main area and right stats area
    let main_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(20),  // Main area
            Constraint::Percentage(80),  // Stats area
        ])
        .split(frame.area());

    // Split the stats area vertically
    let stats_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Total sessions
            Constraint::Length(3),  // Today's sessions
            Constraint::Length(3),  // Year Progress
            Constraint::Min(1),     // Empty space
        ])
        .split(main_layout[0]);

    // Split the main area vertically
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Title
            Constraint::Length(3),  // Timer (made thinner to match Day Progress)
            Constraint::Length(3),  // Day Progress
            Constraint::Length(3),  // Controls
        ])
        .split(main_layout[1]);



    // Title
    let title = Paragraph::new(Line::from(vec![
        Span::styled("Tomato🍅 ", Style::default().fg(Color::Red)),
        Span::raw("soldier🪖"),
    ]))
    .block(Block::default().borders(Borders::ALL))
    .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(title, main_chunks[0]);

    // Timer
    let minutes = (app.duration.as_secs() - app.elapsed.as_secs()) / 60;
    let seconds = (app.duration.as_secs() - app.elapsed.as_secs()) % 60;
    let time_str = format!("{:02}:{:02}", minutes, seconds);
    
    let progress = 1.0 - (app.elapsed.as_secs_f64() / app.duration.as_secs_f64());
    let gauge_style = match app.mode {
        PomodoroMode::Work => (Color::Green, Color::DarkGray),
        PomodoroMode::Break => (Color::Blue, Color::DarkGray),
        PomodoroMode::LongBreak => (Color::Cyan, Color::DarkGray),
    };
    
    let timer_block = Block::default()
        .borders(Borders::ALL)
        .title(match app.mode {
            PomodoroMode::Work => "Work Time",
            PomodoroMode::Break => "Break Time",
            PomodoroMode::LongBreak => "Long Break",
        });
    
    let gauge = Gauge::default()
        .block(timer_block)
        .gauge_style(Style::default()
            .fg(gauge_style.0)
            .bg(gauge_style.1)
            .add_modifier(Modifier::BOLD))
        .label(time_str)
        .ratio(progress)
        .use_unicode(true);
    
    frame.render_widget(gauge, main_chunks[1]);
    
    // Calculate day progress with timezone offset
    let current_time = std::time::SystemTime::now();
    let since_epoch = current_time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    
    // Calculate seconds since midnight in the target timezone
    let seconds_in_day = 24 * 60 * 60;
    let seconds_since_midnight = (since_epoch.as_secs() as i64 + app.timezone_offset as i64).rem_euclid(seconds_in_day as i64) as u64;
    let day_progress = seconds_since_midnight as f64 / (24.0 * 60.0 * 60.0);
    let day_progress_bar = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title("Day Progress"))
        .gauge_style(Style::default().fg(Color::Yellow).bg(Color::DarkGray))
        .ratio(day_progress)
        .use_unicode(true);
    
    frame.render_widget(day_progress_bar, main_chunks[2]);

    // Controls
    let controls = Paragraph::new(Line::from(vec![
        Span::styled("s", Style::default().fg(Color::Yellow)),
        Span::raw(" start/stop | "),
        Span::styled("r", Style::default().fg(Color::Yellow)),
        Span::raw(" reset | "),
        Span::styled("w", Style::default().fg(Color::Yellow)),
        Span::raw(" switch mode | "),
        Span::styled("+", Style::default().fg(Color::Yellow)),
        Span::raw("/"),
        Span::styled("-", Style::default().fg(Color::Yellow)),
        Span::raw(" adjust time | "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" quit"),
    ]))
    .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(controls, main_chunks[3]);

    // Total Sessions Counter
    let total_sessions = Paragraph::new(format!("{}", app.sessions_completed))
        .block(Block::default()
            .borders(Borders::ALL)
            .title("🥷 Level"))
        .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(total_sessions, stats_chunks[0]);

    // Today's Sessions Counter
    let today_sessions = Paragraph::new(format!("{}", app.sessions_today))
        .block(Block::default()
            .borders(Borders::ALL)
            .title("Today's Gain"))
        .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(today_sessions, stats_chunks[1]);
    
    // Year Progress Bar
    let now = chrono::Local::now();
    let year_start = chrono::Local.with_ymd_and_hms(now.year(), 1, 1, 0, 0, 0).unwrap();
    let year_end = chrono::Local.with_ymd_and_hms(now.year() + 1, 1, 1, 0, 0, 0).unwrap();
    let year_duration = (year_end - year_start).num_seconds() as f64;
    let year_elapsed = (now - year_start).num_seconds() as f64;
    let year_progress = year_elapsed / year_duration;
    
    let year_progress_percent = (year_progress * 100.0).round() as u32;
    let year_progress_bar = Gauge::default()
        .block(Block::default()
            .borders(Borders::ALL)
            .title(format!("Year Progress ({}%)", year_progress_percent)))
        .gauge_style(Style::default().fg(Color::Magenta).bg(Color::DarkGray))
        .ratio(year_progress)
        .use_unicode(true);
    frame.render_widget(year_progress_bar, stats_chunks[2]);

}