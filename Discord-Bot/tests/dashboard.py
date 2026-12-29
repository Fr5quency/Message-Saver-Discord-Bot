"""Exercise the dashboard in Chrome with simulated API responses and no Discord connection."""
from playwright.sync_api import sync_playwright, expect
from pathlib import Path
import urllib.parse as url

def respond(route):
    global erased, update
    req = route.request
    path = url.urlparse(req.url).path
    args = url.parse_qs(url.urlparse(req.url).query)
    if path == '/favicon.ico':
        return route.fulfill(status=204)
    if path in ['/', '/style.css', '/app.js']:
        return route.fulfill(path=Path('web') / (path.lstrip('/') or 'index.html'), headers={'Content-Security-Policy': "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"})
    if req.headers.get('authorization') != 'Bearer test':
        return route.fulfill(status=401, body='Invalid dashboard token')
    if path == '/api/stats':
        return route.fulfill(json=dict(update=update, count=0 if erased else 51, bots=[dict(slot=1, name='Example', id='400', state='Connected', saved_this_run=51, errors=0)], retention_days=7, channels=1, archive_all_servers=(w == 390)))
    if path == '/api/update' and req.method == 'POST':
        decision=req.post_data_json
        assert decision['version']=='2.3.0'
        assert decision['action']==('update' if w==390 else 'ignore')
        update=dict(version='2.3.0',state='preparing' if w==390 else 'ignored')
        return route.fulfill(json=update)
    if path == '/api/messages':
        msgs = [dict(created=1777777777, guild='100', channel='200', guild_name='Sample server', channel_name='general', author='300', author_name='delta.user', bot_name='Example', content='Hello <b>text</b>', bot='400')]
        msgs.append(dict(created=1777777778,guild='DM',channel='901',channel_name='Reader',author='902',author_name='<b>Reader</b>',bot_name='OtherBot',content='Voluntary test',bot='400'))
        msgs.append(dict(created=1777777779,guild='100',channel='200',author='303',content='Legacy',bot='404'))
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
        erased = False
        update={}
        page.on('pageerror', lambda e: errors.append(str(e)))
        page.route('**/*', respond)
        page.goto('http://127.0.0.1:8787/')
        L = page.locator
        for val in ['wrong', 'test']:
            L('#token').fill(val)
            L('#loginForm button').click()
            if val == 'wrong':
                expect(L('#notice')).to_contain_text('Invalid')
        expect(L('#count')).to_have_text('51')
        expect(L('#update')).to_be_hidden()
        update=dict(version='2.3.0',state='available')
        expect(L('#updateTitle')).to_contain_text('2.3.0V',timeout=10000)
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
        L('#author').fill('300')
        L('#purgeForm button').click()
        expect(L('#notice')).to_contain_text('Removed 51')
        expect(L('#updateTitle')).to_contain_text('2.3.0V')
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
        assert not errors, errors
        print('Dashboard checks passed')
        page.close()
    b.close()
