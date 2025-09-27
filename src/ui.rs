use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use crate::app::App;

pub struct Ui;

impl Ui {
    pub fn new() -> Self {
        Self
    }

    pub fn render(&self, f: &mut Frame, app: &App) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(2),
            ])
            .split(f.size());

        self.render_search_input(f, chunks[0], app);

        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[1]);

        self.render_package_list(f, main_chunks[0], app);
        self.render_package_preview(f, main_chunks[1], app);

        self.render_status_bar(f, chunks[2], app);
    }

    fn render_search_input(&self, f: &mut Frame, area: Rect, app: &App) {
        let search_text = format!("Search: {}", app.search_input);
        let cursor_x = area.x + search_text.len() as u16 + 1;

        let mode_indicator = match app.mode {
            crate::app::Mode::Normal => {
                if app.pending_g {
                    " [NORMAL - g]"
                } else {
                    " [NORMAL]"
                }
            }
            crate::app::Mode::Search => " [SEARCH]",
        };

        let title = if app.is_loading_list {
            format!("Loading package list...{}", mode_indicator)
        } else if app.filtered_names.is_empty() && !app.search_input.is_empty() {
            format!("No matches found{}", mode_indicator)
        } else {
            format!("AUR Package Search{}", mode_indicator)
        };

        let search_widget = Paragraph::new(search_text)
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title(title));

        f.render_widget(search_widget, area);

        if matches!(app.mode, crate::app::Mode::Search) {
            f.set_cursor(cursor_x, area.y + 1);
        }
    }

    fn render_package_list(&self, f: &mut Frame, area: Rect, app: &App) {
        if app.filtered_names.is_empty() {
            let empty_widget = Paragraph::new("Start typing to search AUR packages...")
                .style(Style::default().fg(Color::Gray))
                .block(Block::default().borders(Borders::ALL).title("Packages"));
            f.render_widget(empty_widget, area);
            return;
        }

        let items: Vec<ListItem> = app
            .filtered_names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let style = if i == app.selected_index {
                    Style::default().bg(Color::Blue).fg(Color::White)
                } else {
                    Style::default()
                };

                let line = Line::from(vec![Span::styled(
                    name,
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                )]);

                ListItem::new(line).style(style)
            })
            .collect();

        let packages_list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(format!("Packages ({})", app.filtered_names.len())),
            )
            .highlight_style(Style::default().add_modifier(Modifier::BOLD));

        f.render_widget(packages_list, area);
    }

    fn render_package_preview(&self, f: &mut Frame, area: Rect, app: &App) {
        if app.is_loading_details {
            let loading = Paragraph::new("Loading package details...")
                .style(Style::default().fg(Color::Yellow))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("Package Details"),
                );
            f.render_widget(loading, area);
            return;
        }

        if let Some(pkg) = &app.selected_package {
            let clone_url = pkg.clone_url();

            let details = vec![
                Line::from(vec![
                    Span::styled("Package: ", Style::default().add_modifier(Modifier::BOLD)),
                    Span::styled(
                        &pkg.name,
                        Style::default()
                            .fg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Version: ", Style::default().add_modifier(Modifier::BOLD)),
                    Span::raw(&pkg.version),
                ]),
                Line::from(vec![
                    Span::styled(
                        "Maintainer: ",
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(pkg.maintainer.as_deref().unwrap_or("Orphaned")),
                ]),
                Line::from(vec![
                    Span::styled("Votes: ", Style::default().add_modifier(Modifier::BOLD)),
                    Span::styled(pkg.votes.to_string(), Style::default().fg(Color::Yellow)),
                    Span::raw("  "),
                    Span::styled(
                        "Popularity: ",
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(format!("{:.2}%", pkg.popularity)),
                ]),
                Line::from(""),
                Line::from(vec![Span::styled(
                    "Description:",
                    Style::default().add_modifier(Modifier::BOLD),
                )]),
                Line::from(
                    pkg.description
                        .as_deref()
                        .unwrap_or("No description available"),
                ),
                Line::from(""),
                Line::from(vec![Span::styled(
                    "AUR URL:",
                    Style::default().add_modifier(Modifier::BOLD),
                )]),
                Line::from(clone_url.as_str()),
            ];

            let preview = Paragraph::new(details)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("Package Details"),
                )
                .wrap(ratatui::widgets::Wrap { trim: true });

            f.render_widget(preview, area);
        } else {
            let empty_preview = Paragraph::new("Select a package to view details")
                .style(Style::default().fg(Color::Gray))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("Package Details"),
                );
            f.render_widget(empty_preview, area);
        }
    }

    fn render_status_bar(&self, f: &mut Frame, area: Rect, app: &App) {
        let help_text = if app.selected_package.is_some() {
            "↑/↓: navigate | Enter: install | i: info | q: quit"
        } else {
            "Type to search | ↑/↓: navigate | q: quit"
        };

        let status = Paragraph::new(help_text)
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::TOP));

        f.render_widget(status, area);
    }
}
