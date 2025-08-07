// startup loop, event handling 

use std::{error::Error, io, time::Duration};

use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};

mod app;
mod ui;
mod storage;
mod redis_client;

use app::{App, SharedApp};
use ui::ui;

use tokio::time;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // create app and load saved data
    let mut app = App::new().await?;
    
    // Load saved session data
    match storage::load_data().await {
        Ok(data) => {
            app.sessions_completed = data.total_sessions;
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            if today == data.last_updated {
                app.sessions_today = data.today_sessions;
            }
        }
        Err(e) => {
            eprintln!("Failed to load saved data: {}", e);
        }
    }

    // Create the shared app instance
    let shared_app = SharedApp::new(app);
    
    // Run the app
    let res = run_app(&mut terminal, shared_app).await;

    // restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{err:?}");
    }

    Ok(())
}

async fn run_app<B: Backend>(terminal: &mut Terminal<B>, shared_app: SharedApp) -> io::Result<()> {
    let tick_rate = Duration::from_millis(250);
    let mut last_tick = std::time::Instant::now();
    
    // Create a channel for async completion notifications
    let (completion_tx, mut completion_rx) = tokio::sync::mpsc::channel(32);
    
    // Store the sender in the app
    {
        let mut app = shared_app.lock().await;
        app.completion_tx = Some(completion_tx);
    }
    
    // Clone for the async task
    let async_app = shared_app.clone();
    
    // Spawn a background task for async operations
    let handle = tokio::spawn(async move {
        let mut interval = time::interval(Duration::from_millis(100));
        
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    // Check if we need to handle session completion
                    let should_handle = {
                        let app = async_app.lock().await;
                        app.should_handle_completion() && app.running
                    };
                    
                    if should_handle {
                        // Clone what we need for the async operation
                        let app_clone = async_app.clone();
                        
                        // Spawn a new task for the async operation
                        tokio::spawn(async move {
                            // Get a lock, call the async function, then release the lock
                            let mut app = app_clone.lock().await;
                            app.handle_session_complete().await;
                        });
                    }
                }
            }
        }
    });
    
    // Main event loop
    loop {
        // Render the UI
        {
            let app = shared_app.lock().await;
            terminal.draw(|f| ui(f, &*app))?;
        }
        
        // Handle input with a timeout
        let poll_timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or_else(|| Duration::from_secs(0));
        
        // Check for key events
        if crossterm::event::poll(poll_timeout)? {
            if let Event::Key(key) = event::read()? {
                let mut app = shared_app.lock().await;
                match key.code {
                    KeyCode::Char('q') => {
                        handle.abort();
                        return Ok(());
                    },
                    KeyCode::Char('s') => app.start_stop(),
                    KeyCode::Char('r') => app.reset(),
                    KeyCode::Char('w') => app.switch_mode(),
                    KeyCode::Char('+') => app.increase_duration(),
                    KeyCode::Char('-') => app.decrease_duration(),
                    _ => {}
                }
            }
        }
        
        // Handle ticks
        if last_tick.elapsed() >= tick_rate {
            let mut app = shared_app.lock().await;
            app.tick();
            last_tick = std::time::Instant::now();
        }
        
        // Handle any completion notifications (non-blocking check)
        if let Ok(()) = completion_rx.try_recv() {
            // Handle completion if needed
        }
    }
}