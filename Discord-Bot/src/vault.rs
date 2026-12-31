use anyhow::{anyhow,bail,ensure,Context,Result};
use chacha20poly1305::{aead::{Aead,AeadCore,KeyInit,OsRng,Payload},XChaCha20Poly1305,XNonce};
use std::{fs,io::Write,path::Path,sync::Arc};
use zeroize::Zeroizing;

pub type Key=Arc<Zeroizing<[u8;32]>>;
const MARK:&[u8]=b"Message Saver terminal key v1";
fn derive(input:&str,salt:&[u8])->Result<Key>{
    let mut raw=Zeroizing::new([0u8;32]);
    argon2::Argon2::default().hash_password_into(input.as_bytes(),salt,&mut *raw)
        .map_err(|_|anyhow!("Could not derive the terminal key"))?;
    Ok(Arc::new(raw))
}
pub fn seal(key:&Key,id:&str,text:&[u8])->Result<Vec<u8>>{
    let nonce=XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let data=XChaCha20Poly1305::new(key.as_ref().as_ref().into()).encrypt(&nonce,Payload{msg:text,aad:id.as_bytes()})
        .map_err(|_|anyhow!("Encryption failed"))?;
    let mut out=nonce.to_vec();
    out.extend(data);
    Ok(out)
}
pub fn open(key:&Key,id:&str,data:&[u8])->Result<Vec<u8>>{
    ensure!(data.len()>=40,"Incomplete encrypted file");
    XChaCha20Poly1305::new(key.as_ref().as_ref().into()).decrypt(XNonce::from_slice(&data[..24]),Payload{msg:&data[24..],aad:id.as_bytes()})
        .map_err(|_|anyhow!("Wrong token or damaged file"))
}
pub fn register(input:&str)->Result<(String,Key)>{
    let salt=XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let key=derive(input,&salt)?;
    let mut record=salt.to_vec();
    record.extend(seal(&key,"terminal",MARK)?);
    Ok((format!("v1:{}",hex::encode(record)),key))
}
pub(crate) fn verify(record:&str,input:&str)->Result<Option<Key>>{
    let data=hex::decode(record.strip_prefix("v1:").context("Missing terminal verifier")?)?;
    ensure!(data.len()==64+MARK.len(),"Invalid terminal verifier");
    let key=derive(input,&data[..24])?;
    Ok(open(&key,"terminal",&data[24..]).is_ok_and(|v|v==MARK).then_some(key))
}
// A resume flag alone cannot unlock an archive. Verify the inherited key
// against the same enrolled marker used for interactive login.
pub fn resume(record:&str,raw:Zeroizing<[u8;32]>)->Result<Key>{
    let data=hex::decode(record.strip_prefix("v1:").context("Missing terminal verifier")?)?;
    ensure!(data.len()==64+MARK.len(),"Invalid terminal verifier");
    let key=Arc::new(raw);
    ensure!(open(&key,"terminal",&data[24..])?==MARK,"Invalid restart key");
    Ok(key)
}
pub fn login(record:&str)->Result<Key>{
    authenticate(record).map(|(key,_)|key)
}
fn authenticate(record:&str)->Result<(Key,Zeroizing<String>)>{
    loop {
        let input=Zeroizing::new(rpassword::prompt_password("Terminal token (hidden): ")?);
        if input.eq_ignore_ascii_case("forgot"){
            println!("Reminders require a running Terminal or Both session. At its lock screen type forgot. Otherwise use the original terminal token from your password manager.");
            continue;
        }
        if let Some(key)=verify(record,&input)? {return Ok((key,input));}
        eprintln!("Incorrect terminal token. Try again.");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
fn save_record(path:&Path,record:&str)->Result<()> {
    let text=fs::read_to_string(path).context("Create a private .env file before registering your terminal token")?;
    let mut lines=Vec::new();
    let mut matches=0;
    for line in text.lines() {
        let plain=line.trim_start().strip_prefix("export ").unwrap_or(line).trim();
        if plain.split_once('=').is_some_and(|(k,_)|k.trim()=="TERMINAL_TOKEN") {
            matches+=1;
        } else {lines.push(line);}
    }
    ensure!(matches<=1,"Keep just one TERMINAL_TOKEN in .env");
    let mut tmp=tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    writeln!(tmp,"{}\nTERMINAL_TOKEN={record}",lines.join("\n"))?;
    tmp.flush()?;
    tmp.persist(path)?;
    Ok(())
}
// Keep the reminder separate from the persistent verifier. No recoverable
// terminal password is written to .env, the log folder or backup files.
pub const REMINDER:&str="Message Saver interactive reminder v1";
pub fn enroll(secrets:&mut crate::config::Secrets)->Result<(Key,Vec<u8>)>{
    if secrets.terminal.starts_with("v1:") {
        let (key,input)=authenticate(&secrets.terminal)?;
        let reminder=seal(&key,REMINDER,input.as_bytes())?;
        return Ok((key,reminder))
    }
    if Path::new("Logs").is_dir() && fs::read_dir("Logs")?.next().is_some() {
        bail!("Logs already exists. Restore the original TERMINAL_TOKEN verifier from your .env backup before starting.");
    }
    ensure!(secrets.terminal.is_empty(),"Leave TERMINAL_TOKEN blank on first use. Create the token at the hidden prompt.");
    println!("Create a terminal token. Keep it in a password manager and back up .env after setup. Lost credentials cannot be reset for old files.");
    let input=Zeroizing::new(rpassword::prompt_password("New terminal token (32-128 letters, numbers, - or _): ")?);
    ensure!(crate::config::valid_secret(&input) && *input!=secrets.dashboard && !secrets.tokens.contains(&input),
        "Choose a separate 32-128 character token using letters, digits, - or _.");
    let confirm=Zeroizing::new(rpassword::prompt_password("Repeat terminal token: ")?);
    ensure!(*input==*confirm,"Tokens differ. No changes made.");
    let (record,key)=register(&input)?;
    save_record(Path::new("./.env"),&record)?;
    secrets.terminal=record;
    let reminder=seal(&key,REMINDER,input.as_bytes())?;
    Ok((key,reminder))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_messages() {
        let input="a-test-token-for-a-synthetic-archive";
        let (v,k)=register(input).unwrap();
        let dir=tempfile::tempdir().unwrap();
        let env=dir.path().join(".env");
        fs::write(&env,"OTHER=sample\nTERMINAL_TOKEN=\n").unwrap();
        save_record(&env,&v).unwrap();
        let config=fs::read_to_string(env).unwrap();
        assert!(config.contains("OTHER=sample") && !config.contains(input));
        assert!(verify(&v,"invalid").unwrap().is_none());
        let key=verify(&v,input).unwrap().unwrap();
        let mut data=seal(&k,"123",b"test message").unwrap();
        assert_eq!(open(&key,"123",&data).unwrap(),b"test message");
        assert!(open(&key,"456",&data).is_err());
        data[25]^=1;
        assert!(open(&key,"123",&data).is_err());
    }
}
