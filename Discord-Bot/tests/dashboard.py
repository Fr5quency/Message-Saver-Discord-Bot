"""Exercise the dashboard in Chrome with simulated API responses and no Discord connection."""
from playwright.sync_api import sync_playwright, expect
from pathlib import Path
import urllib.parse as url

def respond(route):
    global erased, update, state, saved, checked, rev, issued
    req = route.request
    path = url.urlparse(req.url).path
    args = url.parse_qs(url.urlparse(req.url).query)
    if path == '/favicon.ico':
        return route.fulfill(status=204)
    if path == '/version':
        return route.fulfill(body=release['current'])
    if path == '/':
        html=Path('web/index.html').read_text().replace('2.5.1V',release['current']+'V')
        return route.fulfill(body=html, content_type='text/html', headers={'Content-Security-Policy': "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"})
    if path in ['/style.css', '/app.js','/language.js','/tools.js']:
        return route.fulfill(path=Path('web') / (path.lstrip('/') or 'index.html'), headers={'Content-Security-Policy': "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"})
    if path=='/recovery':
        assert req.method=='POST' and req.headers.get('x-ms-recovery')=='1'
        proof=req.post_data_json
        if proof['action']=='options':
            return route.fulfill(json=dict(authenticator=w==390,terminal=True,locked=w==1280))
        if proof['action']=='request':
            return route.fulfill(json=dict(id='request-test',locked=True))
        if w==390:
            assert proof['action']=='authenticator' and proof['code']=='012345'
        else:
            assert proof==dict(action='terminal',code='01234567',id='request-test')
        return route.fulfill(json=dict(token='temporary-test-reminder',session='session.test'))
    auth=req.headers.get('authorization')
    if path=='/api/stats' and auth=='Bearer reload.test' and issued:
        issued=False
    elif auth!='Bearer session.test' and not (path=='/api/stats' and auth=='Bearer test'):
        return route.fulfill(status=401, body='Invalid dashboard token')
    if path == '/api/reload' and req.method == 'POST':
        issued=True
        return route.fulfill(json='reload.test')
    if path=='/api/security':
        if req.method=='POST':
            return route.fulfill(json=dict(key='TEST-KEY-ONLY'))
        device=dict(id="second",label='Chrome · Android · Pixel 9',ip='192.0.2.40',started=1777777800,last=1777777888)
        return route.fulfill(json=dict(current='one',public=False,local=[],remote=[device],factor='Off',pause=None,push=False,startup=False,tunnel=dict(state='local',url=None),events=[dict(kind='Sign-in',time=1777777888,detail='Remote · 192.0.2.40 · Chrome · Android · Pixel 9')]))
    if path=='/api/performance':
        return route.fulfill(json=[])
    if path=='/api/explorer':
        return route.fulfill(json=[dict(guild='100',channel='200',server='Sample',name='general',count=25,bytes=2048)])
    if path=='/api/events':
        return route.fulfill(json=[dict(kind='Installed',version='2.5.1',time=1777777888,detail='<b>release notes</b>')])
    if path=='/api/diagnostics':
        return route.fulfill(json=dict(database=True,config=True,available=1073741824,threshold=512,backup='Scheduled',slots=[]))
    if path=='/api/stream':
        return route.fulfill(status=503)
    if path == '/api/settings':
        if req.method == 'POST':
            assert req.post_data_json['confirmed'] and req.post_data_json['original']==saved
            saved=req.post_data_json['text']
        return route.fulfill(json=dict(text=saved))
    if path == '/api/bot':
        action=req.post_data_json['action']
        assert req.post_data_json['slot']==1
        state='Stopped' if action=='stop' else 'Connected'
        return route.fulfill(json=dict(state=state))
    if path == '/api/insights':
        return route.fulfill(json=dict(hour=[['2026-01-07 16:00',10]],day=[['2026-01-07',20]],server=[['Sample · 100',25]],channel=[['general · 200',27]],database=1024,logs=2048,backups=3072,available=1048576,estimate=120))
    if path == '/api/check':
        checked=True
        return route.fulfill(json=release)
    if path == '/api/stats':
        return route.fulfill(headers={'X-MS-Session':'session.test'}, json=dict(public_dashboard=remote,update=update,time=1777777888,revision=rev,release=release,backup=dict(state='Scheduled',interval=24,keep=7), count=0 if erased else 51, bots=[dict(slot=1, name='Example', id='400', state=state, latency_ms=43,since=1777777777,diagnostics=['Check channel permissions'],reconnects=2,saved_this_run=51, errors=0)], retention_days=7, channels=1, archive_all_servers=(w == 390)))
    if path == '/api/update' and req.method == 'POST':
        decision=req.post_data_json
        assert decision['version']=='2.5.4'
        assert decision['action']==('update' if w==390 else 'ignore')
        update=dict(version='2.5.4',state='preparing' if w==390 else 'ignored')
        return route.fulfill(json=update)
    if path == '/api/messages':
        msgs = [dict(id='999',created=1777777777, guild='100', channel='200', guild_name='Sample server', channel_name='general', author='300', author_name='delta.user', bot_name='Example', content='Hello <b>text</b>', bot='400')]
        msgs.append(dict(created=1777777778,guild='DM',channel='901',channel_name='Reader',author='902',author_name='<b>Reader</b>',bot_name='OtherBot',content='Voluntary test',bot='400'))
        msgs.append(dict(created=1777777779,guild='100',channel='200',author='303',content='Legacy',bot='404'))
        if rev>0:msgs[0]['content']='Live entry '+str(rev)+' Hello <b>text</b>'
        return route.fulfill(json={'rows':  [] if erased or args.get('q') == ['missing'] else msgs, 'more': args.get('offset') == ['0'] and (not erased)})
    if path.startswith('/api/export/'):
        return route.fulfill(body='[]' if path.endswith('json') else 'id,content')
    if path == '/api/purge' and req.method == 'POST' and (req.post_data_json == dict(author='300')):
        erased = True
        return route.fulfill(json={'removed': 51})
    return route.abort()
with sync_playwright() as pw:
    b = pw.chromium.launch(channel='chrome')
    for w, h in [(1280, 960), (390, 844)]:
        print(w, h, flush=True)
        page = b.new_page(viewport=dict(width=w, height=h))
        page.set_default_timeout(10000)
        errors = []
        state='Connected'
        release=dict(current='2.5.1',automatic=(w==390),installed=True,details=dict(latest='2.5V',notes='<b>sample changelog</b>'))
        saved='retention_days=7\nport=8787'
        remote=dict(state='quick',url='https://sample-link.trycloudflare.com')
        checked=issued=False
        rev=0
        erased = False
        update={}
        page.on('pageerror', lambda e: errors.append(str(e)))
        page.route('**/*', respond)
        page.goto('http://127.0.0.1:8787/')
        L = page.locator
        L('#forgotDashboard').click()
        expect(L('#useTerminal')).to_be_visible()
        if w==1280:
            expect(L('#useAuth')).to_be_hidden()
            L('#useTerminal').click()
            expect(L('#recoveryNote')).to_contain_text('locked terminal')
            L('#recoveryCode').fill('01234567')
        else:
            L('#useAuth').click()
            L('#recoveryCode').fill('012345')
        L('#recoveryForm button').click()
        expect(L('#reminderToken')).to_have_text('temporary-test-reminder')
        assert 'temporary-test-reminder' not in page.evaluate('JSON.stringify([localStorage,sessionStorage])')
        page.keyboard.press('Enter')
        expect(L('#reminderToken')).to_be_empty()
        expect(L('#reminder')).to_be_hidden()
        L('#logout').click()
        for val in ['wrong', 'test']:
            L('#token').fill(val)
            L('#loginForm button').click()
            if val == 'wrong':
                expect(L('#notice')).to_contain_text('Invalid')
        expect(L('#count')).to_have_text('51')
        expect(L('#remoteLink')).to_have_value(remote['url'])
        expect(L('#copyRemote')).to_be_visible()
        remote=dict(state='local',url=None)
        page.evaluate('stats()')
        expect(L('#remoteLink')).to_be_hidden()
        expect(L('#remoteLink')).to_have_value('')
        expect(L('#remoteState')).to_have_text('Local only')
        expect(L('#update')).to_be_hidden()
        update=dict(version='2.5.4',state='available')
        expect(L('#updateTitle')).to_contain_text('2.5.4V',timeout=10000)
        expect(L('#channels')).to_have_text('All servers' if w == 390 else '1 opt-in channel')
        expect(L('#messages')).to_contain_text('<b>text</b>')
        for value in ['Sample server', 'ID: 100', '#general', 'ID: 200', 'Direct messages','Reader','ID: 901']:
            expect(L('#messages')).to_contain_text(value)
        assert page.evaluate('document.documentElement.scrollWidth <= window.innerWidth')
        first=L('#messages tr').first
        expect(first.locator('td').nth(2)).to_contain_text('delta.user')
        expect(first.locator('td').nth(2)).to_contain_text('ID: 300')
        expect(first.locator('td').nth(4)).to_contain_text('Example')
        expect(first.locator('td').nth(4)).to_contain_text('ID: 400')
        expect(L('#bots')).to_contain_text('ID: 400')
        expect(L('#messages')).to_contain_text('<b>Reader</b>')
        expect(L('#messages b')).to_have_count(0)
        expect(L('#messages tr').last.locator('td').nth(2)).to_have_text('Username unavailableID: 303')
        expect(L('#messages tr').last.locator('td').nth(4)).to_have_text('Username unavailableID: 404')
        L('#next').click()
        expect(L('#page')).to_have_text('Page 2')
        L('#prev').click()
        expect(L('#page')).to_have_text('Page 1')
        L('#q').fill('missing')
        L('#q').press('Enter')
        expect(L('#messages')).to_contain_text('No matching')
        L('#clearFilters').click()
        expect(L('#q')).to_have_value('')
        expect(L('#messages')).to_contain_text('<b>text</b>')
        for fmt in ['csv', 'json']:
            with page.expect_download() as dl:
                L('#' + fmt).click()
            assert dl.value.suggested_filename == 'archive.' + fmt
        page.on('dialog', lambda d: d.accept())
        L('#pause').click()
        rev=1
        page.evaluate('stats()')
        expect(L('#messages')).not_to_contain_text('Live entry')
        L('#pause').click()
        expect(L('#messages')).to_contain_text('Live entry 1')
        rev=2
        page.evaluate('stats()')
        expect(L('#messages')).to_contain_text('Live entry 2')
        L('[data-view=explorer]').click()
        L('#tree summary').click()
        L('#tree button').click()
        expect(L('#channel')).to_have_value('200')
        L('#clearFilters').click()
        L('#advanced summary').click()
        L('#exact').fill('Hello')
        L('#max').fill('120')
        L('#files').select_option('yes')
        L('#authorId').fill('300, 301')
        with page.expect_request('**/api/messages?*') as advanced:
            L('#exact').press('Enter')
        query=url.parse_qs(url.urlparse(advanced.value.url).query)
        assert query['author']==['300,301'] and query['exact']==['Hello'] and query['files']==['yes'] and query['max']==['120']
        L('#clearFilters').click()
        L('#q').fill('<b>')
        L('#username').fill('delta')
        L('#message').fill('999')
        L('#authorId').fill('300')
        L('#start').fill('2026-01-01')
        L('#end').fill('2026-01-07')
        with page.expect_request('**/api/messages?*') as search:
            L('#q').press('Enter')
        args=url.parse_qs(url.urlparse(search.value.url).query)
        assert args['message']==['999'] and args['author']==['300'] and args['username']==['delta']
        assert int(args['end'][0])-int(args['start'][0])==7*86400
        expect(L('#messages mark')).to_have_text('<b>')
        L('[data-view=connections]').click()
        L('#diagnose').click()
        expect(L('#checks')).to_contain_text('Passed')
        expect(L('#bots')).to_contain_text('43 ms')
        expect(L('#bots')).to_contain_text('Check channel permissions')
        for action in ['Stop','Start','Restart']:
            L('#bots').get_by_role('button',name=action,exact=True).click()
            expect(L('#controlNote')).to_contain_text(action.lower()+' requested')
        L('[data-view=activity]').click()
        expect(L('#storage')).to_contain_text('1.0 MiB')
        expect(L('#backupState')).to_contain_text('Keep 7')
        for group in ['hour','day','server','channel']:
            L('#group').select_option(group)
            expect(L('#chart progress')).to_have_count(1)
        L('#chart button').click()
        expect(L('#channel')).to_have_value('200')
        L('[data-view=activity]').click()
        expect(L('#trends .trendbars')).to_have_count(4)
        L('#period').select_option('30')
        expect(L('#trends button')).to_have_count(120)
        L('[data-view=security]').click()
        expect(L('#devices')).to_contain_text('Pixel 9')
        expect(L('#audit')).to_contain_text('192.0.2.40')
        L('#pair').click()
        expect(L('#secret')).to_have_value('TEST-KEY-ONLY')
        assert page.evaluate('document.documentElement.scrollWidth <= window.innerWidth')
        L('[data-view=center]').click()
        expect(L('#secret')).to_have_value('')
        L('#eventType').select_option('updates')
        expect(L('#events')).to_contain_text('Installed 2.5.1V')
        expect(L('#events b')).to_have_count(0)
        L('[data-view=settings]').click()
        expect(L('#config')).to_have_value(saved)
        L('#config').fill('retention_days=4\nport=8787')
        L('#saveConfig').click()
        expect(L('#configNote')).to_contain_text('Saved.')
        assert 'retention_days=4' in saved
        L('#check').click()
        expect(L('#versions')).to_contain_text('2.5V')
        expect(L('#versions')).to_contain_text('Auto-update On' if w==390 else 'Auto-update Off')
        expect(L('#notes b')).to_have_count(0)
        for theme in ['light','black','dark']:
            L('#theme').select_option(theme)
            expect(L('html')).to_have_attribute('data-theme',theme)
            if theme=='light':
                expect(L('#logout')).to_have_css('background-color','rgb(237, 240, 250)')
            assert page.evaluate('document.documentElement.scrollWidth <= window.innerWidth')
        assert checked
        L('[data-view=archive]').click()
        L('#author').fill('300')
        L('#purgeForm button').click()
        expect(L('#notice')).to_contain_text('Removed 51')
        expect(L('#updateTitle')).to_contain_text('2.5.4V')
        if w==390:
            L('#installUpdate').click()
            expect(L('#updateTitle')).to_contain_text('Preparing')
            expect(L('#updateActions')).to_be_hidden()
        else:
            L('#ignoreUpdate').click()
            expect(L('#update')).to_be_hidden()
        L('#logout').click()
        expect(L('#workspace')).to_be_hidden()
        assert L('#messages').text_content() == ''
        assert not L('#config').input_value()
        assert not L('#chart').text_content()
        assert not L('#remoteLink').input_value()
        if w==1280:
            # A locked tab refreshes without getting a new session.
            release.update(current='2.5.2',automatic=True)
            expect(L('.version')).to_have_text('2.5.2V',timeout=15000)
            expect(L('#workspace')).to_be_hidden()
            L('#token').fill('test')
            L('#loginForm button').click()
            expect(L('#workspace')).to_be_visible()
            # Also cover upgrades that complete between two polls.
            release.update(current='2.5.3')
            expect(L('.version')).to_have_text('2.5.3V',timeout=15000)
            expect(L('#workspace')).to_be_visible()
            assert not issued
            assert page.evaluate('sessionStorage.length===0 && !JSON.stringify(localStorage).includes("test")')
            L('#language').click()
            expect(L('html')).to_have_attribute('dir','rtl')
            expect(L('#workspace')).to_be_visible()
            expect(L('[data-view=settings]')).to_have_text('الإعدادات')
            page.reload()
            expect(L('#workspace')).to_be_hidden()
        assert not errors, errors
        print('Dashboard checks passed')
        page.close()
    b.close()
