use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::time::{Duration, Instant};

use crate::aur::AurClient;
use crate::package::AurPackage;
use crate::package_list::SimplePackageList;
use crate::ui::Ui;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Normal, // vim normal mode - j/k navigation, / to search
    Search, // typing mode - all keys go to search input
}

pub struct App {
    pub should_quit: bool,
    pub package_list: SimplePackageList,
    pub aur_client: AurClient,
    pub filtered_names: Vec<String>,
    pub selected_index: usize,
    pub search_input: String,
    pub selected_package: Option<AurPackage>,
    pub is_loading_details: bool,
    pub is_loading_list: bool,
    pub mode: Mode,
    last_search_time: Instant,
    needs_search_update: bool,
    last_selection_time: Instant,
    needs_details_update: bool,
    pub pending_g: bool, // For gg command
}

impl App {
    pub async fn new() -> Result<Self> {
        Ok(Self {
            should_quit: false,
            package_list: SimplePackageList::new().await?,
            aur_client: AurClient::new(),
            filtered_names: Vec::new(),
            selected_index: 0,
            search_input: String::new(),
            selected_package: None,
            is_loading_details: false,
            is_loading_list: false,
            mode: Mode::Normal,
            last_search_time: Instant::now(),
            needs_search_update: false,
            last_selection_time: Instant::now(),
            needs_details_update: false,
            pending_g: false,
        })
    }

    pub fn filter_packages(&mut self) {
        if self.search_input.is_empty() {
            self.filtered_names.clear();
        } else {
            self.filtered_names = self.package_list.search_optimized(&self.search_input);
        }

        // Reset selection
        self.selected_index = 0;
        self.selected_package = None;
    }

    pub fn selected_package_name(&self) -> Option<&String> {
        self.filtered_names.get(self.selected_index)
    }

    async fn load_selected_package_details(&mut self) -> Result<()> {
        if let Some(name) = self.selected_package_name().cloned() {
            if self.selected_package.as_ref().map(|p| &p.name) != Some(&name) {
                self.is_loading_details = true;
                self.selected_package = self.aur_client.get_package_info(&name).await?;
                self.is_loading_details = false;
            }
        }
        Ok(())
    }

    pub async fn run(&mut self) -> Result<()> {
        // Setup terminal
        crossterm::terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let ui = Ui::new();

        let result = self.run_app(&mut terminal, ui).await;

        // Restore terminal
        crossterm::terminal::disable_raw_mode()?;
        crossterm::execute!(
            terminal.backend_mut(),
            crossterm::terminal::LeaveAlternateScreen
        )?;

        result
    }

    async fn run_app(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        ui: Ui,
    ) -> Result<()> {
        loop {
            terminal.draw(|f| ui.render(f, self))?;

            if self.should_quit {
                break;
            }

            // Check if we need to perform a delayed search
            if self.needs_search_update
                && self.last_search_time.elapsed() > Duration::from_millis(300)
            {
                self.filter_packages();
                if !self.filtered_names.is_empty() {
                    self.last_selection_time = Instant::now();
                    self.needs_details_update = true;
                }
                self.needs_search_update = false;
            }

            // Check if we need to load package details
            if self.needs_details_update
                && self.last_selection_time.elapsed() > Duration::from_millis(500)
            {
                self.load_selected_package_details().await?;
                self.needs_details_update = false;
            }

            if event::poll(Duration::from_millis(50))? {
                if let Event::Key(key) = event::read()? {
                    self.handle_key_event(key).await?;
                }
            }
        }

        Ok(())
    }

    async fn handle_key_event(&mut self, key: KeyEvent) -> Result<()> {
        match self.mode {
            Mode::Normal => {
                match key.code {
                    KeyCode::Char('q') => self.should_quit = true,

                    // Navigation
                    KeyCode::Char('j') | KeyCode::Down => {
                        self.move_down();
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        self.move_up();
                    }

                    // gg and G commands
                    KeyCode::Char('g') => {
                        if self.pending_g {
                            // gg - go to top
                            self.go_to_top();
                            self.pending_g = false;
                        } else {
                            self.pending_g = true;
                        }
                    }
                    KeyCode::Char('G') => {
                        // Shift+G - go to bottom
                        self.go_to_bottom();
                        self.pending_g = false;
                    }

                    // Enter search mode
                    KeyCode::Char('/') | KeyCode::Char('i') => {
                        self.mode = Mode::Search;
                        self.pending_g = false;
                    }

                    // Actions
                    KeyCode::Enter => {
                        if let Some(pkg) = &self.selected_package {
                            println!("Would install: {}", pkg.name);
                        }
                        self.pending_g = false;
                    }

                    _ => {
                        // Any other key cancels pending g
                        self.pending_g = false;
                    }
                }
            }

            Mode::Search => {
                match key.code {
                    KeyCode::Esc => {
                        self.mode = Mode::Normal;
                    }
                    KeyCode::Enter => {
                        self.mode = Mode::Normal;
                    }

                    // Ctrl+N and Ctrl+P for navigation in search mode
                    KeyCode::Char('n')
                        if key
                            .modifiers
                            .contains(crossterm::event::KeyModifiers::CONTROL) =>
                    {
                        self.move_down();
                    }
                    KeyCode::Char('p')
                        if key
                            .modifiers
                            .contains(crossterm::event::KeyModifiers::CONTROL) =>
                    {
                        self.move_up();
                    }

                    // Search input
                    KeyCode::Char(c) => {
                        self.search_input.push(c);
                        self.last_search_time = Instant::now();
                        self.needs_search_update = true;
                    }
                    KeyCode::Backspace => {
                        self.search_input.pop();
                        self.last_search_time = Instant::now();
                        self.needs_search_update = true;
                    }

                    _ => {}
                }
            }
        }

        Ok(())
    }

    fn move_down(&mut self) {
        if !self.filtered_names.is_empty() {
            self.selected_index = (self.selected_index + 1) % self.filtered_names.len();
            self.last_selection_time = Instant::now();
            self.needs_details_update = true;
            self.selected_package = None;
        }
    }

    fn move_up(&mut self) {
        if !self.filtered_names.is_empty() {
            self.selected_index = if self.selected_index == 0 {
                self.filtered_names.len() - 1
            } else {
                self.selected_index - 1
            };
            self.last_selection_time = Instant::now();
            self.needs_details_update = true;
            self.selected_package = None;
        }
    }

    fn go_to_top(&mut self) {
        if !self.filtered_names.is_empty() {
            self.selected_index = 0;
            self.last_selection_time = Instant::now();
            self.needs_details_update = true;
            self.selected_package = None;
        }
    }

    fn go_to_bottom(&mut self) {
        if !self.filtered_names.is_empty() {
            self.selected_index = self.filtered_names.len() - 1;
            self.last_selection_time = Instant::now();
            self.needs_details_update = true;
            self.selected_package = None;
        }
    }
}
