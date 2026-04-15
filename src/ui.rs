//    Copyright 2021 Phillip Cloud
//
//    Licensed under the Apache License, Version 2.0 (the "License");
//    you may not use this file except in compliance with the License.
//    You may obtain a copy of the License at
//
//        http://www.apache.org/licenses/LICENSE-2.0
//
//    Unless required by applicable law or agreed to in writing, software
//    distributed under the License is distributed on an "AS IS" BASIS,
//    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//    See the License for the specific language governing permissions and
//    limitations under the License.

use crate::app::{App, Disclaimer};
use crate::engine::{GuessResult, HitAccuracy, RowState};
use crate::theme::BlockTheme;
use std::time::{SystemTime, UNIX_EPOCH};
use tui::{
    Frame,
    backend::Backend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Span, Spans},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

pub enum Error {
    ConvertUsizeToU16(std::num::TryFromIntError),
}

use Disclaimer::*;
use GuessResult::*;

const ROWS: usize = 6;
// const COLUMNS: usize = 5;
const CELL_WIDTH: usize = 5;
const CELL_HEIGHT: usize = 3;
const PADDING: usize = 1;

/// Draw the current frame of the app given the current app state and a terminal frame to draw in
///
/// * `frame` - frame that is the terminal the game is played in
/// * `app` - the app of the game to represent to the terminal
pub fn draw<B: Backend>(
    frame: &mut Frame<B>,
    app: &mut App,
    columns: usize,
) -> Result<(), crate::ui::Error> {
    // a LOT of this code comes from a Minesweeper implementation in Rust, found at:
    // https://github.com/cpcloud/minesweep-rs/blob/main/src/ui.rs
    let terminal_rect = frame.size();

    let bg_block = Block::default()
        .border_style(Style::default().fg(app.theme.background_color))
        .style(Style::default().bg(app.theme.background_color));
    frame.render_widget(bg_block, terminal_rect);

    let grid_width =
        u16::try_from(CELL_WIDTH * columns + 2 * PADDING).map_err(Error::ConvertUsizeToU16)?;
    let grid_height =
        u16::try_from(CELL_HEIGHT * ROWS + 2 * PADDING).map_err(Error::ConvertUsizeToU16)?;

    let row_constraints = std::iter::repeat(Constraint::Length(
        u16::try_from(CELL_HEIGHT).map_err(Error::ConvertUsizeToU16)?,
    ))
    .take(ROWS)
    .collect::<Vec<_>>();

    let col_constraints = std::iter::repeat(Constraint::Length(
        u16::try_from(CELL_WIDTH).map_err(Error::ConvertUsizeToU16)?,
    ))
    .take(columns)
    .collect::<Vec<_>>();

    let outer_rects = Layout::default()
        .direction(Direction::Vertical)
        .vertical_margin(1)
        .horizontal_margin(1)
        .constraints(vec![Constraint::Min(grid_height)])
        .split(frame.size());

    let game_rectangle = outer_rects[0];

    let mut horizontal_pad_block_width = 0;
    if terminal_rect.width.checked_sub(grid_width) != None {
        horizontal_pad_block_width = (terminal_rect.width - grid_width) / 2;
    }
    let center_center_horizontally = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(vec![
            Constraint::Min(horizontal_pad_block_width),
            Constraint::Length(grid_width),
            Constraint::Min(horizontal_pad_block_width),
        ])
        .split(game_rectangle);

    let mut vertical_pad_block_height = 0;
    if game_rectangle.height.checked_sub(grid_height) != None {
        vertical_pad_block_height = (game_rectangle.height - grid_height) / 2;
    }
    let center_content_vertically = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![
            Constraint::Min(vertical_pad_block_height),
            Constraint::Length(grid_height),
            Constraint::Min(vertical_pad_block_height),
        ])
        .split(center_center_horizontally[1]);

    let top_section_render_thing = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(center_content_vertically[0]);

    let keyboard_render_things = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(center_content_vertically[2]);

    let game_board = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(app.theme.background_color));

    let game_board_section = center_content_vertically[1];
    frame.render_widget(game_board, game_board_section);
    draw_header(frame, app, top_section_render_thing[0]);
    draw_keyboard(frame, app, keyboard_render_things[1]);

    let row_chunks = Layout::default()
        .direction(Direction::Vertical)
        .vertical_margin(1)
        .horizontal_margin(0)
        .constraints(row_constraints.clone())
        .split(game_board_section);

    let board_state = app.game.row_states();

    for (row_index, row_chunk) in row_chunks.into_iter().enumerate() {
        let row = board_state[row_index];

        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .vertical_margin(0)
            .horizontal_margin(1)
            .constraints(col_constraints.clone())
            .split(row_chunk);

        match row {
            RowState::Current => render_active_row(frame, app, chunks),
            RowState::Empty => render_empty_row(frame, app, chunks),
            RowState::AlreadyGuessed => render_already_guessed_row(frame, app, row_index, chunks),
        }
    }

    Ok(())
}

/// Helper function to render an empty row when there is nothing to add
///
/// * `frame` - terminal frame being used
/// * `app` - current app and all it's states
/// * `cell_chunks` - cells of the board
pub fn render_empty_row<B: Backend>(
    frame: &mut Frame<B>,
    app: &mut App,
    cell_chunks: Vec<Rect>,
) -> () {
    for cell_chunk in cell_chunks.into_iter() {
        let content = render_cell_with_text_and_colors(
            " ".to_string(),
            BlockTheme {
                border_color: app.theme.empty_row_block_color,
                text_color: app.theme.empty_row_block_color,
                border_thickness: app.theme.row_border_thickness,
                border_brightness: Modifier::empty(),
            },
        );

        frame.render_widget(content, cell_chunk);
    }
}

/// Helper function rendering contents of an active row
///
/// * `frame` - terminal frame being used
/// * `app` - current app and all it's states
/// * `cell_chunks` - cells of the board
pub fn render_active_row<B: Backend>(
    frame: &mut Frame<B>,
    app: &mut App,
    cell_chunks: Vec<Rect>,
) -> () {
    let mut chars = app.input.chars();

    for cell_chunk in cell_chunks.into_iter() {
        let text = match chars.next() {
            Some(l) => l.to_string(),
            _ => " ".to_string(),
        };
        let content = render_cell_with_text_and_colors(
            text,
            BlockTheme {
                border_color: app.theme.border_color,
                text_color: app.theme.active_row_input_color,
                border_thickness: app.theme.row_border_thickness,
                border_brightness: Modifier::empty(),
            },
        );
        frame.render_widget(content, cell_chunk);
    }
}

/// Helper function to render contents of previous rows
///
/// * `frame` - terminal frame being used
/// * `app` - current app and all it's states
/// * `cell_chunks` - cells of the board
pub fn render_already_guessed_row<B: Backend>(
    frame: &mut Frame<B>,
    app: &mut App,
    row_index: usize,
    chunks: Vec<Rect>,
) -> () {
    if let Some(word_guess) = app.game.guesses().get(row_index) {
        let items = chunks.iter().zip(word_guess.letters.iter());

        for (chunk, guess_letter) in items {
            let character = guess_letter.letter.to_string();
            let accuracy = guess_letter.accuracy;

            let color = match accuracy {
                HitAccuracy::InRightPlace => app.theme.guess_in_right_place_color,
                HitAccuracy::InWord => app.theme.guess_in_word_color,
                HitAccuracy::NotInWord => app.theme.guess_not_in_word_color,
            };

            let brightness = match accuracy {
                HitAccuracy::NotInWord => Modifier::DIM,
                _ => Modifier::empty(),
            };

            let content = render_cell_with_text_and_colors(
                character,
                BlockTheme {
                    border_color: color,
                    text_color: color,
                    border_thickness: app.theme.guessed_row_border_thickness,
                    border_brightness: brightness,
                },
            );

            frame.render_widget(content, *chunk);
        }
    }
}

/// Helper function to render text using the given theme
///
/// * `text` - text being rendered to the terminal
/// * `block_theme` - theme used to style text
pub fn render_cell_with_text_and_colors(
    text: String,
    block_theme: BlockTheme,
) -> Paragraph<'static> {
    let text = formatted_cell_text(text);

    Paragraph::new(text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(block_theme.border_thickness)
                .border_style(Style::default().fg(block_theme.border_color))
                .style(
                    Style::default()
                        .add_modifier(block_theme.border_brightness)
                        .add_modifier(Modifier::BOLD),
                ),
        )
        .alignment(Alignment::Center)
        .style(Style::default().fg(block_theme.text_color))
}

/// This is taken directly from the minesweeper app
/// * https://github.com/cpcloud/minesweep-rs/blob/main/src/ui.rs
///
/// format text in the cell
///
/// * `text` - text being formatted to match cell parameters
fn formatted_cell_text(text: String) -> String {
    let single_row_text = format!("{:^length$}", text, length = CELL_WIDTH - 2);
    let pad_line = " ".repeat(CELL_WIDTH);
    let num_pad_lines = CELL_HEIGHT - 3;

    std::iter::repeat(pad_line.clone())
        .take(num_pad_lines / 2)
        .chain(std::iter::once(single_row_text.clone()))
        .chain(std::iter::repeat(pad_line).take(num_pad_lines / 2))
        .collect::<Vec<_>>()
        .join("\n")
}


fn animate_scrolltext(text: &str) -> String {
    const MAX_VISIBLE_CHARS: usize = 80;
    const MS_PER_CHAR: u128 = 250;

    let chars: Vec<char> = text.chars().collect();

    if chars.len() <= MAX_VISIBLE_CHARS {
        return text.to_string();
    }

    // Add spacer so the loop has a visible gap before restarting.
    let spacer = "     ";
    let padded: Vec<char> = format!("{}{}", text, spacer).chars().collect();
    let total_len = padded.len();

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let offset = ((now_ms / MS_PER_CHAR) as usize) % total_len;

    let mut visible = String::with_capacity(MAX_VISIBLE_CHARS);

    for i in 0..MAX_VISIBLE_CHARS {
        let idx = (offset + i) % total_len;
        visible.push(padded[idx]);
    }

    visible
}

/// Draw header (disclaimer/message) to terminal frame
///
/// * `frame` - terminal window displayed to user
/// * `app` - app represented in ui to the terminal
/// * `chunk` - the rectangle where the message is displayed
pub fn draw_header<B: Backend>(frame: &mut Frame<B>, app: &mut App, chunk: Rect) {
    let text = match &app.disclaimer {
        Some(GameWonMessage(definition, date)) => {
            format!("'{definition}.' {date}. Press any key to exit.")
        },
        Some(GameOverMessage(answer)) => {
            format!("Game over! The answer was '{answer}'. Press any key to exit.")
        }
        Some(MoveFeedback(f)) => match f {
            DoesNotIncludeRequiredLetter(letter) => {
                format!("Does not include the required letter '{letter}'")
            }
            LetterDoesNotMatch(ch, idx) => {
                let number = match idx {
                    1 => "1st".to_string(),
                    2 => "2nd".to_string(),
                    3 => "3rd".to_string(),
                    _ => format!("{idx}th"),
                };
                format!("The {number} letter must be '{ch}'")
            }
            IncorrectCharacterCount => String::from("Your guess must be 5 characters long!"),
            NotInDictionary => String::from("Not a valid word!"),
            DuplicateGuess => String::from("You already guessed that!"),
            GameIsAlreadyOver => String::from("The game is already over!"),
            Valid => String::from(""),
        },
        Some(ClassHint(class)) => {
            format!("The word's part of speech is: {class}")
        },
        Some(DefinitonHint(definition)) => {
            format!("'{definition}'")
        },
        Some(WelcomeMessage) => {
            String::from("Welcome to Wiktionle. You have six tries to guess the answer. Good luck!")
        }
        None => String::from(""),
    };

    let display_text = animate_scrolltext(&text);

    let header_text_color = match &app.disclaimer {
        Some(GameWonMessage(_definition, _date)) => app.theme.header_text_success_color,
        Some(WelcomeMessage) => app.theme.welcome_message_color,
        _ => app.theme.header_text_error_color,
    };

    let header_text = Paragraph::new(display_text)
        .wrap(Wrap { trim: true })
        .style(Style::default().fg(header_text_color))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().fg(app.theme.border_color))
                .title("Wordlet")
                .border_type(BorderType::Plain),
        );

    frame.render_widget(header_text, chunk);
}


/// Draw the letters available for the guess in the bottom rectangle
///
/// * `frame` - terminal window displayed to user
/// * `app` - app represented in ui to the terminal
/// * `chunk` - the rectangle where the available letters are displayed
pub fn draw_keyboard<B: Backend>(frame: &mut Frame<B>, app: &mut App, chunk: Rect) {
    let keyboard_key_rows = vec!["qwertyuiop", "asdfghjkl", "zxcvbnm"];
    let keyboard_spans = keyboard_key_rows
        .iter()
        .fold(vec![], |mut acc, keyboard_row| {
            // when we draw the keyboard, we want a blank space after every character
            // except for the last character, so that we don't go off-center
            let letters: Vec<Span> = keyboard_row
                .chars()
                .into_iter()
                .enumerate()
                .map(|(letter_index, letter)| {
                    let use_offset = letter_index != keyboard_row.len() - 1;
                    keyboard_letter(&app, letter, use_offset)
                })
                .collect();

            acc.push(Spans::from(letters));
            acc
        });

    let keyboard_visualization = Paragraph::new(keyboard_spans)
        .style(Style::default())
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().fg(app.theme.border_color))
                .title("Available Letters")
                .border_type(BorderType::Plain),
        );

    frame.render_widget(keyboard_visualization, chunk);
}

/// Color letters based on what is known to not be in the word, what is in the right place
/// and what is not in the word
///
/// * `app` - current app and it's state
/// * `le` - character(letter) being checked
/// * `use_offset` - flag determining whether a space needs to be included afeter the letter
pub fn keyboard_letter<'a>(app: &'a App, le: char, use_offset: bool) -> Span<'a> {
    use HitAccuracy::*;
    let key_state = app.game.get_letter_match_state(le);

    let color = match key_state {
        None => app.theme.keyboard_not_guessed_color,
        Some(InRightPlace) => app.theme.keyboard_in_right_place_color,
        Some(InWord) => app.theme.keyboard_in_word_color,
        Some(NotInWord) => app.theme.keyboard_not_in_word_color,
    };

    let display_modifier = match key_state {
        Some(NotInWord) => Modifier::DIM,
        _ => Modifier::empty(),
    };

    let key_string = match use_offset {
        true => format!("{le} "),
        false => le.to_string(),
    };

    Span::styled(
        key_string,
        Style::default().fg(color).add_modifier(display_modifier),
    )
}
