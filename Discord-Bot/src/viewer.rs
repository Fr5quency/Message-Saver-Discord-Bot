use crate::vault;
use anyhow::{ensure, Result};
use crossterm::{
    cursor::MoveTo,
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseButton,
        MouseEventKind,
    },
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
fn message_id(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".txt.locked")?;
    let id = if let Some((_, suffix)) = stem.rsplit_once(" (") {
        suffix.strip_suffix(')')?
    } else {
        stem
    };
    crate::config::valid_id(id).then_some(id)
}

fn entries(dir: &Path, files: bool) -> Result<Vec<PathBuf>> {
    crate::logs::checked_dir(dir)?;
    let mut list = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if files {
            if ty.is_file() && message_id(&entry.file_name().to_string_lossy()).is_some() {
                list.push(entry.path());
            }
        } else if ty.is_dir() {
            list.push(entry.path());
        }
    }
    if files {
        list.sort_by_cached_key(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            std::cmp::Reverse(
                message_id(&name)
                    .and_then(|id| id.parse::<u64>().ok())
                    .unwrap_or(0),
            )
        });
    } else {
        list.sort();
    }
    Ok(list)
}
fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
pub fn browse(token: &str) -> Result<()> {
    ensure!(
        token.starts_with("v1:"),
        "Register a terminal token in Terminal or Both mode first."
    );
    let key = vault::login(token)?;
    let root = Path::new("Logs");
    ensure!(root.is_dir(), "No logs yet.");
    let deadline = Instant::now() + Duration::from_secs(3600);
    terminal::enable_raw_mode()?;
    let _screen = Screen;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let _ = execute!(io::stdout(), EnableMouseCapture);
    let mut stack = vec![(root.to_owned(), 0usize)];
    let mut message: Option<Vec<String>> = None;
    let mut scroll = 0usize;
    while Instant::now() < deadline {
        let depth = stack.len();
        let (dir, selected) = stack.last_mut().unwrap();
        let (w, h) = terminal::size()?;
        let rows = usize::from(h.saturating_sub(5).max(1));
        let width = usize::from(w.saturating_sub(5).max(1));
        let files = entries(dir, depth == 3)?;
        *selected = (*selected).min(files.len().saturating_sub(1));
        execute!(io::stdout(), Clear(ClearType::All), MoveTo(0, 0))?;
        for (row, text) in [
            "Message Saver  /  Protected logs",
            "Click or Enter  Up/Down  Backspace  Q quit",
            &clean(&dir.to_string_lossy()),
        ]
        .iter()
        .enumerate()
        {
            execute!(io::stdout(), MoveTo(0, row as u16))?;
            print!("{}", text.chars().take(width).collect::<String>());
        }
        execute!(io::stdout(), MoveTo(0, 3))?;
        if let Some(lines) = &message {
            scroll = scroll.min(lines.len().saturating_sub(rows));
            for line in lines.iter().skip(scroll).take(rows) {
                print!("{line}\r\n");
            }
        } else {
            if files.is_empty() {
                print!("No messages here.\r\n");
            }
            for (i, path) in files
                .iter()
                .enumerate()
                .skip(*selected / rows * rows)
                .take(rows)
            {
                execute!(io::stdout(), MoveTo(0, (3 + i % rows) as u16))?;
                let name = clean(&path.file_name().unwrap().to_string_lossy());
                print!(
                    "{} {}\r\n",
                    if i == *selected { ">" } else { " " },
                    name.trim_end_matches(".locked")
                        .chars()
                        .take(width)
                        .collect::<String>()
                );
            }
        }
        io::stdout().flush()?;
        // Ignore mouse movement without repeatedly rescanning large log folders.
        let code = loop {
            if Instant::now() >= deadline
                || !event::poll(deadline.saturating_duration_since(Instant::now()))?
            {
                return Ok(());
            }
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => break k.code,
                Event::Mouse(m) => match m.kind {
                    MouseEventKind::Down(MouseButton::Left) if message.is_none() && m.row >= 3 => {
                        let offset = usize::from(m.row) - 3;
                        let index = *selected / rows * rows + offset;
                        if offset < rows && index < files.len() {
                            *selected = index;
                            break KeyCode::Enter;
                        }
                    }
                    MouseEventKind::ScrollUp => break KeyCode::Up,
                    MouseEventKind::ScrollDown => break KeyCode::Down,
                    _ => {}
                },
                Event::Resize(..) => break KeyCode::Null,
                _ => {}
            }
        };
        match code {
            KeyCode::Char('q' | 'Q') => break,
            KeyCode::Up if message.is_some() => scroll = scroll.saturating_sub(1),
            KeyCode::Down if message.is_some() => scroll += 1,
            KeyCode::Up => *selected = selected.saturating_sub(1),
            KeyCode::Down => *selected += 1,
            KeyCode::Backspace | KeyCode::Esc => {
                if message.take().is_none() {
                    if depth == 1 {
                        break;
                    }
                    stack.pop();
                }
            }
            KeyCode::Enter if message.is_none() && !files.is_empty() => {
                let path = files[*selected].clone();
                if depth < 3 {
                    stack.push((path, 0));
                    continue;
                }
                let name = path.file_name().unwrap().to_string_lossy();
                let id = message_id(&name).ok_or_else(|| anyhow::anyhow!("Invalid log name"))?;
                ensure!(fs::metadata(&path)?.len() < 1_000_000, "Invalid log file");
                let body = String::from_utf8(vault::open(&key, id, &fs::read(&path)?)?)?;
                let mut lines = vec![clean(name.trim_end_matches(".locked"))];
                for line in body.lines() {
                    let chars: Vec<char> = clean(line).chars().collect();
                    if chars.is_empty() {
                        lines.push(String::new());
                    }
                    for slice in chars.chunks(width) {
                        lines.push(slice.iter().collect());
                    }
                }
                message = Some(lines);
                scroll = 0;
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_and_named_logs_sort_by_message_id() {
        assert_eq!(message_id("alex (123).txt.locked"), Some("123"));
        assert_eq!(message_id("sample (123) (456).txt.locked"), Some("456"));
        assert_eq!(message_id("88.txt.locked"), Some("88"));
        for invalid in [
            "alex (0).txt.locked",
            "alex (xyz).txt.locked",
            "123.txt",
            "1.txt.locked.locked",
        ] {
            assert_eq!(message_id(invalid), None);
        }
        let root = tempfile::tempdir().unwrap();
        for name in [
            "zoe (4).txt.locked",
            "amy (38).txt.locked",
            "9.txt.locked",
            "invalid.txt.locked",
        ] {
            fs::write(root.path().join(name), b"fixture").unwrap();
        }
        let files = entries(root.path(), true).unwrap();
        assert_eq!(files.len(), 3);
        assert!(files[0].ends_with("amy (38).txt.locked"));
        assert!(files[1].ends_with("9.txt.locked"));
    }
}
