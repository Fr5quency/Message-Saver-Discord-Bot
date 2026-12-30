from pathlib import Path
import re,sqlite3,tomllib
p=Path(__file__).resolve().parents[1]
s=(p/'src/database.rs').read_text()
sc=re.search(r'const SCHEMA: &str = "(.*?)";',s,re.S).group(1)
c=sqlite3.connect(':memory:'); c.executescript(sc)
queries=re.findall(r'(?:execute|prepare|query_row)\("(.*?)"',s,re.S)
def q(prefix): return next(x for x in queries if x.startswith(prefix))
cons=q('INSERT INTO consent'); ins=q('INSERT OR IGNORE INTO messages'); delete=q('DELETE FROM messages WHERE guild=?1 AND channel=?2 AND author=?3 AND'); edit=q('UPDATE messages SET content'); tomb=q('INSERT OR IGNORE INTO removed'); rem=q('DELETE FROM messages WHERE guild=?1 AND channel=?2 AND id'); search=next(x for x in queries if 'ORDER BY created DESC' in x); purge=q('UPDATE consent SET active=0'); ttl=q('DELETE FROM messages WHERE created');
row=('10','1','2','3','hello',100,100,'4',0,False)
assert c.execute(ins,row).rowcount==0
assert c.execute(cons,('1','2','3','9',True,98)).rowcount==1
assert c.execute(ins,row).rowcount==1
assert c.execute(ins,row).rowcount==0
assert c.execute(edit,('1','2','10','new',102)).rowcount==1
assert c.execute(edit,('1','2','10','old',101)).rowcount==0
assert c.execute(search,(0,'new','','','',50,0,'','',0,0,'',0,None,'','')).fetchone()[4]=='new'
assert c.execute(search,(0,'new','','999','',50,0,'','',0,0,'',0,None,'','')).fetchone() is None
c.execute(tomb,('11',100));c.execute(rem,('1','2','11'))
assert c.execute(ins,('11',*row[1:])).rowcount==0
assert c.execute(cons,('1','2','3','12',False,103)).rowcount==1
c.execute(delete,('1','2','3',True,103));assert c.execute('SELECT count(*) FROM messages').fetchone()[0]==0
assert c.execute(ins,('13','1','2','3','hello',105,105,'4',0,False)).rowcount==0
assert c.execute(cons,('1','2','3','14',True,106)).rowcount==1
assert c.execute(ins,('15','1','2','3','hello',107,107,'4',0,False)).rowcount==1
c.execute(purge,('3',108));assert c.execute(cons,('1','2','3','16',True,108)).rowcount==0
c.execute(ttl,(108,));assert c.execute('SELECT count(*) FROM messages').fetchone()[0]==0
# The new mode admits authors without preferences and still honors explicit revocations.
auto=('17','10','11','12','test',109,109,'4',0,True)
assert c.execute(ins,auto).rowcount==1
assert c.execute(ins,auto).rowcount==0
assert c.execute(cons,('10','11','12','18',False,110)).rowcount==1
assert c.execute(ins,('19','10','11','12','test',111,111,'4',0,True)).rowcount==0
assert c.execute(ins,('20','21','22','12','test',111,111,'4',0,True)).rowcount==1
c.execute(q('INSERT OR REPLACE INTO purged_authors'),('12',112))
assert c.execute(ins,('23','21','22','12','test',113,113,'4',0,True)).rowcount==0
print('PASS: automatic archiving across servers, deduplication, opt-out and global purge')
for f in [p/'Cargo.toml',p/'config.example.toml']:
 with f.open('rb') as h: tomllib.load(h)
print('PASS: SQL schema, no consent, consent, duplicate detection, edit ordering, search, channel filtering, delete tombstone, opt-out, re-opt-in, purge guard, retention; TOML parsed')
