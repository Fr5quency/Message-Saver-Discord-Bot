use crate::vault;
use anyhow::{ensure,Result};
use crossterm::{cursor::MoveTo,event::{self,Event,KeyCode,KeyEventKind},execute,terminal::{self,Clear,ClearType,EnterAlternateScreen,LeaveAlternateScreen}};
use std::{io::{self,Write},path::{Path,PathBuf},time::{Duration,Instant},fs};

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _=execute!(io::stdout(),LeaveAlternateScreen);
        let _=terminal::disable_raw_mode();
    }
}
fn entries(dir:&Path,files:bool)->Result<Vec<PathBuf>>{
    crate::logs::checked_dir(dir)?;
    let mut list=Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry=entry?;
        let ty=entry.file_type()?;
        if files {
            if ty.is_file() && entry.file_name().to_string_lossy().ends_with(".txt.locked") {list.push(entry.path());}
        } else if ty.is_dir() { list.push(entry.path()); }
    }
    list.sort();
    if files {list.reverse();}
    Ok(list)
}
fn clean(s:&str)->String {
    s.chars().map(|c|if c.is_control(){' '}else{c}).collect()
}
pub fn browse(token:&str)->Result<()> {
    ensure!(token.starts_with("v1:"),"Register a terminal token in Terminal or Both mode first.");
    let key=vault::login(token)?;
    let root=Path::new("Logs");
    ensure!(root.is_dir(),"No logs yet.");
    let deadline=Instant::now()+Duration::from_secs(3600);
    terminal::enable_raw_mode()?;
    let _screen=Screen;
    execute!(io::stdout(),EnterAlternateScreen)?;
    let mut stack=vec![(root.to_owned(),0usize)];
    let mut message:Option<Vec<String>>=None;
    let mut scroll=0usize;
    while Instant::now()<deadline {
        let depth=stack.len();
        let (dir,selected)=stack.last_mut().unwrap();
        let (w,h)=terminal::size()?;
        let rows=usize::from(h.saturating_sub(5).max(1));
        let width=usize::from(w.saturating_sub(5).max(1));
        let files=entries(dir,depth==3)?;
        *selected=(*selected).min(files.len().saturating_sub(1));
        execute!(io::stdout(),Clear(ClearType::All),MoveTo(0,0))?;
        print!("Message Saver  /  Locked logs viewer\r\nUp/Down  Enter  Backspace  Q quit\r\n{}\r\n",clean(&dir.to_string_lossy()));
        if let Some(lines)=&message {
            scroll=scroll.min(lines.len().saturating_sub(rows));
            for line in lines.iter().skip(scroll).take(rows) { print!("{line}\r\n"); }
        } else {
            if files.is_empty(){print!("No messages here.\r\n");}
            for (i,path) in files.iter().enumerate().skip(*selected/rows*rows).take(rows) {
                let name=clean(&path.file_name().unwrap().to_string_lossy());
                print!("{} {}\r\n",if i==*selected {">"} else {" "},name.trim_end_matches(".locked").chars().take(width).collect::<String>());
            }
        }
        io::stdout().flush()?;
        if !event::poll(deadline.saturating_duration_since(Instant::now()))? {break;}
        let Event::Key(k)=event::read()? else {continue};
        if k.kind!=KeyEventKind::Press {continue;}
        match k.code {
            KeyCode::Char('q'|'Q') => break,
            KeyCode::Up if message.is_some()=>scroll=scroll.saturating_sub(1),
            KeyCode::Down if message.is_some()=>scroll+=1,
            KeyCode::Up=>*selected=selected.saturating_sub(1),
            KeyCode::Down=>*selected+=1,
            KeyCode::Backspace|KeyCode::Esc=>{
                if message.take().is_none() {
                    if depth==1 {break;}
                    stack.pop();
                }
            }
            KeyCode::Enter if message.is_none() && !files.is_empty()=>{
                let path=files[*selected].clone();
                if depth<3 {stack.push((path,0));continue;}
                let name=path.file_name().unwrap().to_string_lossy();
                let id=name.trim_end_matches(".txt.locked");
                ensure!(crate::config::valid_id(id) && fs::metadata(&path)?.len()<1_000_000,"Invalid log file");
                let body=String::from_utf8(vault::open(&key,id,&fs::read(&path)?)?)?;
                let mut lines=vec![format!("{id}.txt")];
                for line in body.lines(){
                    let chars:Vec<char>=clean(line).chars().collect();
                    if chars.is_empty(){lines.push(String::new());}
                    for slice in chars.chunks(width){lines.push(slice.iter().collect());}
                }
                message=Some(lines);scroll=0;
            }
            _=>{}
        }
    }
    Ok(())
}
