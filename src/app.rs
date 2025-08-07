use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use crate::storage::{self, PomodoroData};
use anyhow::Result;

#[derive(Clone)]
pub struct App {
    pub running: bool,
    pub duration: Duration,
    pub elapsed: Duration,
    pub mode: PomodoroMode,
    pub work_duration: Duration,
    pub break_duration: Duration,
    pub long_break_duration: Duration,
    pub sessions_completed: u32,
    pub sessions_today: u32,
    pub sessions_until_long_break: u32,
    pub last_session_date: String,
    pub timezone_offset: i32, // Timezone offset in seconds, e.g., 28800 for GMT+8 (8 * 3600)
    pub completion_tx: Option<tokio::sync::mpsc::Sender<()>>,
}

// Wrapper type to make App Send + Sync for tokio::spawn
#[derive(Clone)]
pub struct SharedApp(Arc<Mutex<App>>);

impl SharedApp {
    pub fn new(app: App) -> Self {
        Self(Arc::new(Mutex::new(app)))
    }
    
    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, App> {
        self.0.lock().await
    }
}

#[derive(PartialEq, Clone)]
pub enum PomodoroMode {
    Work,
    Break,
    LongBreak,
}

impl App {
    pub fn should_handle_completion(&self) -> bool {
        // Add logic to determine if we should handle session completion
        // For example, when elapsed time reaches the current duration
        self.elapsed >= self.duration && self.running
    }
    
    pub async fn new() -> Result<Self> {
        let settings = storage::load_settings().await?;
        
        // Load saved data
        let data = storage::load_data().await?;
        
        Ok(App {
            running: false,
            duration: Duration::from_secs(settings.work_duration as u64 * 60),
            elapsed: Duration::from_secs(0),
            mode: PomodoroMode::Work,
            work_duration: Duration::from_secs(settings.work_duration as u64 * 60),
            break_duration: Duration::from_secs(settings.break_duration as u64 * 60),
            long_break_duration: Duration::from_secs(settings.long_break_duration as u64 * 60),
            sessions_completed: data.total_sessions,
            sessions_today: data.today_sessions,
            sessions_until_long_break: settings.sessions_until_long_break,
            last_session_date: data.last_updated,
            timezone_offset: 28800, // Default to GMT+8
            completion_tx: None,
        })
    }

    pub fn tick(&mut self) {
        if self.running {
            self.elapsed += Duration::from_millis(250);
        }
    }

    pub fn start_stop(&mut self) {
        self.running = !self.running;
    }

    pub fn reset(&mut self) {
        self.elapsed = Duration::from_secs(0);
        self.running = false;
    }

    pub fn switch_mode(&mut self) {
        match self.mode {
            PomodoroMode::Work => {
                self.mode = PomodoroMode::Break;
                self.duration = self.break_duration;
            }
            PomodoroMode::Break => {
                self.mode = PomodoroMode::Work;
                self.duration = self.work_duration;
            }
            PomodoroMode::LongBreak => {
                self.mode = PomodoroMode::Work;
                self.duration = self.work_duration;
            }
        }
        self.reset();
    }

    pub async fn handle_session_complete(&mut self) {
        match self.mode {
            PomodoroMode::Work => {
                self.sessions_completed += 1;
                
                // Update today's sessions
                let current_date = chrono::Local::now().format("%Y-%m-%d").to_string();
                let is_new_day = current_date != self.last_session_date;
                
                if is_new_day {
                    self.sessions_today = 1;
                    self.last_session_date = current_date;
                } else {
                    self.sessions_today += 1;
                }
                
                // Save session data to JSON file
                if let Err(e) = storage::save_data(self.sessions_completed, self.sessions_today).await {
                    eprintln!("Failed to save session data: {}", e);
                }
                
                if self.sessions_completed % self.sessions_until_long_break == 0 {
                    self.mode = PomodoroMode::LongBreak;
                    self.duration = self.long_break_duration;
                } else {
                    self.mode = PomodoroMode::Break;
                    self.duration = self.break_duration;
                }
            }
            PomodoroMode::Break | PomodoroMode::LongBreak => {
                self.mode = PomodoroMode::Work;
                self.duration = self.work_duration;
            }
        }
        self.reset();
        
        if let Err(e) = notify_rust::Notification::new()
            .summary("Pomodoro Timer")
            .body(&format!("{} session completed!", match self.mode {
                PomodoroMode::Work => "Work",
                PomodoroMode::Break => "Break",
                PomodoroMode::LongBreak => "Long break",
            }))
            .show() {
            eprintln!("Failed to show notification: {}", e);
        }
    }

    pub fn increase_duration(&mut self) {
        let increment = Duration::from_secs(60);
        match self.mode {
            PomodoroMode::Work => {
                self.work_duration += increment;
                self.duration = self.work_duration;
            }
            PomodoroMode::Break => {
                self.break_duration += increment;
                self.duration = self.break_duration;
            }
            PomodoroMode::LongBreak => {
                self.long_break_duration += increment;
                self.duration = self.long_break_duration;
            }
        }
    }

    pub fn decrease_duration(&mut self) {
        let decrement = Duration::from_secs(60);
        match self.mode {
            PomodoroMode::Work => {
                if self.work_duration > decrement {
                    self.work_duration -= decrement;
                    self.duration = self.work_duration;
                }
            }
            PomodoroMode::Break => {
                if self.break_duration > decrement {
                    self.break_duration -= decrement;
                    self.duration = self.break_duration;
                }
            }
            PomodoroMode::LongBreak => {
                if self.long_break_duration > decrement {
                    self.long_break_duration -= decrement;
                    self.duration = self.long_break_duration;
                }
            }
        }
    }
}
