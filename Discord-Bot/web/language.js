'use strict';
// Translate interface strings only. Archive content, user names, IDs and TOML
// are never used as translation keys or sent to a translation service.
const arabic=new Map(`Security|الأمان
Forgot dashboard token?|نسيت رمز لوحة التحكم؟
Get terminal code|طلب رمز من الطرفية
Verification code|رمز التحقق
Verify and sign in|تحقق وسجّل الدخول
Back to sign-in|العودة لتسجيل الدخول
Your dashboard token|رمز لوحة التحكم الخاص بك
Save it in a password manager. Press Enter to hide it. It clears in 30 seconds.|احفظه في مدير كلمات المرور. اضغط Enter لإخفائه. سيختفي بعد 30 ثانية.
Hide token|إخفاء الرمز
Choose a recovery method.|اختر طريقة الاسترداد.
Please wait before trying again. Five failed attempts pause recovery for five minutes.|انتظر قبل المحاولة مجددًا. بعد خمس محاولات فاشلة يتوقف الاسترداد لخمس دقائق.
Invalid or expired code. Use a fresh code.|رمز خاطئ أو منتهي الصلاحية. استخدم رمزًا جديدًا.
Recovery unavailable. Check the running bot or use your private .env file.|الاسترداد غير متاح. تحقق من تشغيل البوت أو راجع ملف .env الخاص بك.
Type code in the locked terminal and confirm your terminal token. Enter the eight digits here within 90 seconds.|اكتب code في الطرفية المقفلة ثم أدخل رمز الطرفية للتأكيد. أدخل الأرقام الثمانية هنا خلال 90 ثانية.
Enter the eight digits shown in the bot terminal within 90 seconds.|أدخل الأرقام الثمانية الظاهرة في طرفية البوت خلال 90 ثانية.
Enter the current six digits from Google Authenticator.|أدخل الأرقام الستة الحالية من Google Authenticator.
Open the local dashboard on the device running Message Saver to recover your token.|لاسترداد الرمز، افتح اللوحة المحلية على الجهاز الذي يشغّل البوت.
Refresh the page to check login options.|حدّث الصفحة للتحقق من خيارات تسجيل الدخول.
Remote access|الوصول عن بُعد
Emergency lockdown|إغلاق طارئ
Start maintenance|بدء الصيانة
Resume public access|استئناف الوصول العام
Maintenance|الصيانة
Lockdown|إغلاق طارئ
Remote connections are paused. Resume from Security on this device.|الاتصالات عن بُعد متوقفة. استأنفها من الأمان على هذا الجهاز.
Maintenance closes remote access. Lockdown also signs out every local session. Bots keep running. Only the local dashboard can reopen access.|توقف الصيانة الوصول عن بُعد. ينهي الإغلاق الطارئ الجلسات المحلية أيضاً. تواصل البوتات العمل. يمكنك إعادة فتح الوصول من اللوحة المحلية فقط.
Two-factor authentication|المصادقة الثنائية
Require a six-digit authenticator code with your dashboard token for remote sign-ins. Set up on the host device.|اطلب رمز مصادقة من ستة أرقام مع رمز اللوحة عند الدخول عن بُعد. قم بالإعداد على الجهاز المضيف.
Set up Google Authenticator|إعداد Google Authenticator
Open Google Authenticator. Tap + and choose Enter a setup key.|افتح Google Authenticator واضغط + ثم اختر إدخال مفتاح الإعداد.
For Account name, use Message Saver Dashboard.|اكتب Message Saver Dashboard في اسم الحساب.
Enter the private key below and choose Time based. Tap Add.|أدخل المفتاح الخاص أدناه واختر مستند إلى الوقت ثم اضغط إضافة.
Enter the six-digit code here within five minutes. Save your key privately for recovery.|أدخل الرمز المكوّن من ستة أرقام خلال خمس دقائق. احتفظ بالمفتاح في مكان آمن للاسترداد.
Setup key|مفتاح الإعداد
Verification code|رمز التحقق
Verify and enable|تحقق وفعّل
Cancel|إلغاء
Authenticator code if enabled|رمز المصادقة إن كان مفعّلاً
Check your token and authenticator code or sign in again.|تحقق من رمز اللوحة ورمز المصادقة أو سجّل الدخول مرة أخرى.
Session manager|إدارة الجلسات
IP at sign-in, device and last activity. Browsers can hide or misreport device models. Sessions expire after 24 hours idle or seven days total.|عنوان IP عند الدخول والجهاز وآخر نشاط. قد يخفي المتصفح طراز الجهاز أو يخطئ في تحديده. تنتهي الجلسة بعد 24 ساعة من الخمول أو سبعة أيام إجمالاً.
Security activity|سجل الأمان
Recent sign-ins, failures, rate limits and access changes. Device details are browser reports, not proof of identity.|عمليات الدخول والإخفاقات والقيود وتغييرات الوصول الأخيرة. بيانات الجهاز يرسلها المتصفح ولا تثبت الهوية.
Startup and mobile alerts|بدء التشغيل وتنبيهات الهاتف
Use --enable-startup or --disable-startup on the host. Set PUSHOVER_APP_TOKEN and PUSHOVER_USER_KEY in .env to receive private alerts. Restart after editing .env.|استخدم ‎--enable-startup أو ‎--disable-startup على المضيف. اضبط PUSHOVER_APP_TOKEN وPUSHOVER_USER_KEY في ‎.env لتلقي التنبيهات ثم أعد التشغيل.
Send test alert|إرسال تنبيه تجريبي
Fleet performance|أداء البوتات
Daily averages from one-minute samples while the app runs. Missing days have no samples. Select a bar for its UTC date and value.|متوسطات يومية من عينات كل دقيقة أثناء التشغيل. لا توجد بيانات للأيام المفقودة. اختر عموداً لعرض التاريخ بالتوقيت العالمي والقيمة.
7 days|٧ أيام
30 days|٣٠ يوماً
Archive limit in MiB · 0 for unlimited|حد الأرشيف بالميبي بايت · 0 بلا حد
Archive limit|حد الأرشيف
Archive nearly full|الأرشيف شبه ممتلئ
Archive limit reached. New writes over the limit are skipped.|تم بلوغ حد الأرشيف. سيتم تخطي الكتابة التي تتجاوز الحد.
Named tunnel|نفق ثابت
Your permanent HTTPS address is connected.|عنوان HTTPS الدائم متصل.
Active database and protected logs|قاعدة البيانات النشطة والسجلات المحمية
Unlimited|بلا حد
Last HTTPS check|آخر فحص HTTPS
Desktop sign-in|بدء التشغيل عند تسجيل الدخول
This session|هذه الجلسة
Signed in|تسجيل الدخول
Last active|آخر نشاط
Revoke|إنهاء
Local|محلي
Remote|عن بُعد
Sign-in|تسجيل دخول
Failed sign-in|فشل تسجيل الدخول
Login throttled|تقييد محاولات الدخول
Sign out all devices and disable public access until you reopen it locally?|هل تريد إنهاء جميع الجلسات وتعطيل الوصول العام حتى تعيد فتحه محلياً؟
Disconnect remote devices and pause public access?|هل تريد فصل الأجهزة البعيدة وإيقاف الوصول العام مؤقتاً؟
Allow public access again if enabled in config.toml?|هل تريد استئناف الوصول العام إذا كان مفعلاً في config.toml؟
Sign this session out?|هل تريد إنهاء هذه الجلسة؟
Enabled. Use the next code for remote sign-in.|تم التفعيل. استخدم الرمز التالي للدخول عن بُعد.
Test alert queued.|تمت إضافة تنبيه الاختبار إلى قائمة الإرسال.
Keep the setup key private.|حافظ على سرية مفتاح الإعداد.
Done|تم
Verified|تم التحقق
Backup verified|تم التحقق من النسخة الاحتياطية
Session revoked|تم إنهاء الجلسة
HTTPS check failed|فشل فحص HTTPS
Uptime|مدة الاتصال
Public dashboard|لوحة التحكم العامة
PUBLIC DASHBOARD · HTTPS|لوحة التحكم العامة · HTTPS
HTTPS active|اتصال HTTPS نشط
HTTPS proxy|وكيل HTTPS
Copy HTTPS link|نسخ رابط HTTPS
HTTPS link copied.|تم نسخ رابط HTTPS.
Copy the selected link.|انسخ الرابط المحدد.
Local only|محلي فقط
Temporary Cloudflare link. Copy it before leaving. It may change after a restart. Keep your token private.|رابط مؤقت من Cloudflare. انسخه قبل المغادرة. قد يتغير بعد إعادة التشغيل. حافظ على سرية الرمز.
Use your configured HTTPS address. Check it from another device before leaving.|استخدم عنوان HTTPS الذي أعددته. اختبره من جهاز آخر قبل المغادرة.
Preparing the HTTPS tunnel. Your local dashboard is available.|جارٍ إعداد اتصال HTTPS. اللوحة المحلية متاحة.
The tunnel is unavailable. Retrying automatically. Check your connection and firewall.|الاتصال العام غير متاح. ستتم إعادة المحاولة تلقائياً. تحقق من الشبكة وجدار الحماية.
Check PUBLIC_DASHBOARD_URL in .env and restart. Use an HTTPS domain without a path.|راجع PUBLIC_DASHBOARD_URL في ‎.env وأعد التشغيل. استخدم نطاق HTTPS دون مسار.
Install cloudflared with pkg install cloudflared and check your network. Retrying automatically.|ثبّت cloudflared باستخدام pkg install cloudflared وتحقق من الشبكة. ستتم إعادة المحاولة تلقائياً.
Public access is off. You can change it in Settings.|الوصول العام معطّل. يمكنك تغييره من الإعدادات.
Open the HTTPS address before signing in.|افتح رابط HTTPS قبل تسجيل الدخول.
Public connection ended. Check the current link on the host device.|انتهى الاتصال العام. تحقق من الرابط الحالي على الجهاز المضيف.
Public access changes within seconds after saving. On publishes the login page through Cloudflare or your configured HTTPS proxy. Anyone with the token has full dashboard access. Off keeps it on this device.|يتغير الوصول العام خلال ثوانٍ من الحفظ. يتيح التشغيل صفحة الدخول عبر Cloudflare أو وكيل HTTPS الذي أعددته. يتيح الرمز التحكم الكامل باللوحة. يقتصر الوصول على هذا الجهاز عند التعطيل.
Install app|تثبيت التطبيق
Lock dashboard|قفل اللوحة
FR5QUENCY / LOCAL ARCHIVE|FR5QUENCY / الأرشيف المحلي
Unlock your archive|افتح أرشيفك
Enter the dashboard token from your .env file. Temporary HTTPS links can change after updates. Lock it before you leave.|أدخل رمز اللوحة من ملف ‎.env. قد تتغير روابط HTTPS المؤقتة بعد التحديثات. اقفل اللوحة قبل المغادرة.
Dashboard token|رمز لوحة التحكم
Enter DASHBOARD_TOKEN|أدخل DASHBOARD_TOKEN
Unlock dashboard →|فتح لوحة التحكم ←
SOFTWARE UPDATE|تحديث البرنامج
Ignore|تجاهل
Update|تحديث
Overview|نظرة عامة
Connecting|جارٍ الاتصال
5s refresh|تحديث كل ٥ ثوانٍ
Live|مباشر
Stored messages|الرسائل المحفوظة
Bot slots|عدد البوتات
Retention · days|مدة الحفظ بالأيام
Server scope|نطاق الخوادم
Archive|الأرشيف
Explore|تصفح
Bots|البوتات
Activity|النشاط
Notifications|الإشعارات
Settings|الإعدادات
Message archive|أرشيف الرسائل
Follow newest|متابعة الأحدث
Pause live|إيقاف العرض مؤقتاً
Resume live|استئناف العرض
Message contains|محتوى الرسالة
Search messages…|ابحث في الرسائل…
Server ID|معرّف الخادم
Channel ID|معرّف القناة
First bot ID|معرّف أول بوت
Author username|اسم المستخدم
Author IDs|معرّفات الكتّاب
Message ID|معرّف الرسالة
All servers|كل الخوادم
All channels|كل القنوات
All bots|كل البوتات
Username contains…|جزء من اسم المستخدم…
Comma-separated IDs|معرّفات مفصولة بفواصل
Exact ID|المعرّف الكامل
From · UTC|من · UTC
Through · UTC|حتى · UTC
Search|بحث
Clear|مسح
Advanced search|بحث متقدم
Exact phrase|عبارة مطابقة
Case-sensitive phrase|عبارة تراعي حالة الأحرف
Attachments|المرفقات
Any|الكل
With attachments|مع مرفقات
Without attachments|بلا مرفقات
Min characters|أقل عدد للأحرف
Max characters|أقصى عدد للأحرف
Attachment filters cover messages recorded since 2.4V. Only counts are stored.|تعمل فلاتر المرفقات من الإصدار 2.4V. يُحفظ العدد فقط.
Older messages may show the last known or current Discord username. Exports use the last search and include up to 10,000 matches. Keep downloaded copies private.|قد تعرض الرسائل القديمة آخر اسم معروف أو الاسم الحالي. يشمل التصدير حتى ١٠ آلاف نتيجة من آخر بحث. حافظ على خصوصية النسخ.
Time · UTC|الوقت · UTC
Server / channel|الخادم / القناة
Author|الكاتب
Message|الرسالة
Recording bot|البوت المسجل
← Previous|السابق →
Next →|← التالي
Page|صفحة
Privacy controls|الخصوصية
Remove an author’s stored messages and stop automatic saving. They can opt back in per channel. Exports and backup copies remain separate.|احذف رسائل الكاتب وأوقف حفظها تلقائياً. يمكنه الاشتراك مجدداً لكل قناة. لا يشمل الحذف النسخ المصدرة والاحتياطية.
Discord author ID|معرّف الكاتب في ديسكورد
Purge and revoke|حذف وإلغاء الاشتراك
Server explorer|تصفح الخوادم
Refresh|تحديث
Choose a channel to view its messages. Counts reflect the retained dashboard archive.|اختر قناة لعرض رسائلها. الأعداد تخص الرسائل المحفوظة في اللوحة.
Notification center|مركز الإشعارات
All events|كل الأحداث
Update history|سجل التحديثات
Backups|النسخ الاحتياطية
Bots and errors|البوتات والأخطاء
Bot connections|اتصالات البوتات
Per session|لهذه الجلسة
Latency uses the last gateway heartbeat. Permission checks use cached channels and may take a minute. Stopped bots stay off until started or the app reopens.|يُحسب التأخير من آخر نبضة اتصال. قد يستغرق فحص أذونات القنوات المتاحة دقيقة. تبقى البوتات المتوقفة متوقفة إلى أن تشغّلها أو تعيد فتح التطبيق.
Bot|البوت
Status / uptime|الحالة والمدة
Latency|زمن الاستجابة
Saved|المحفوظ
Reconnects|إعادة الاتصال
Errors / diagnostics|الأخطاء والتشخيص
Controls|التحكم
Start|تشغيل
Stop|إيقاف
Restart|إعادة التشغيل
Connected|متصل
Disconnected|غير متصل
Starting|جارٍ التشغيل
Stopped|متوقف
Stopping|جارٍ الإيقاف
System diagnostics|تشخيص النظام
Run checks|بدء الفحص
Check the database, configuration, disk space and cached Discord permissions.|افحص قاعدة البيانات والإعدادات والمساحة وأذونات ديسكورد المتاحة.
Message activity|نشاط الرسائل
Hour · last 24 hours|بالساعة · آخر ٢٤ ساعة
Day|اليوم
Server|الخادم
Channel|القناة
Retained dashboard messages · UTC · Select a bar to search its messages.|الرسائل المحفوظة · UTC · اختر عموداً لعرض رسائله.
Storage|التخزين
Capacity uses free space and the current average database and log size per message. Future backups and other files will also use space.|السعة تقديرية حسب المساحة المتاحة ومتوسط حجم الرسائل والسجلات. تستهلك النسخ الاحتياطية والملفات الأخرى مساحة إضافية.
Storage by server|التخزين لكل خادم
Message text bytes and encrypted files. Database overhead and backups are separate.|حجم النصوص والملفات المشفّرة دون ملفات قاعدة البيانات الإضافية والنسخ الاحتياطية.
Encrypted backups|نسخ احتياطية مشفّرة
Set BACKUP_PASSWORD, BACKUP_INTERVAL_HOURS and BACKUP_KEEP in .env, then restart. Keep the password and original .env separately. Backups in data/backups may retain deleted messages until rotated.|اضبط BACKUP_PASSWORD وBACKUP_INTERVAL_HOURS وBACKUP_KEEP في ‎.env ثم أعد التشغيل. احفظ كلمة المرور والملف الأصلي بشكل منفصل. قد تبقى الرسائل المحذوفة في النسخ حتى استبدالها.
Appearance|المظهر
Saved in this browser on this device.|يُحفظ في هذا المتصفح على هذا الجهاز.
Theme|السمة
Dark|داكن
Light|فاتح
AMOLED black|أسود AMOLED
Accent|لون التمييز
Reset|إعادة الضبط
Desktop notifications|إشعارات سطح المكتب
Get an alert when a bot disconnects or reconnects, or an update arrives. Keep this dashboard unlocked. For native alerts without a browser, use DESKTOP_NOTIFICATIONS=1 in .env and restart.|تلقَّ تنبيهاً عند انقطاع الاتصال أو عودته أو توفر تحديث. اترك اللوحة مفتوحة. للتنبيهات دون المتصفح فعّل إشعارات سطح المكتب وأعد التشغيل.
Enable browser alerts|تفعيل إشعارات المتصفح
Disable browser alerts|إيقاف إشعارات المتصفح
Software updates|تحديثات البرنامج
Check for updates|البحث عن تحديثات
Roll back to 2.5V|الرجوع إلى 2.5V
Latest changelog|آخر التغييرات
Configuration|إعدادات البرنامج
Reload file|إعادة تحميل الملف
Save config.toml|حفظ config.toml
Except for public access, changes apply at restart. A shorter retention period or narrower channel list can permanently remove messages. Enabling all servers changes who is recorded. Obtain permission and notify members first.|باستثناء الوصول العام، تُطبّق التغييرات بعد إعادة التشغيل. قد يؤدي تقليل المدة أو القنوات إلى حذف رسائل نهائياً. احصل على الإذن وأبلغ الأعضاء قبل تفعيل كل الخوادم.
Retention days|أيام الحفظ
Dashboard port|منفذ اللوحة
Terminal lock in minutes|قفل الطرفية بالدقائق
Low disk warning in MiB|حد التحذير بالميبيبايت
Automatic backups|النسخ التلقائي
Use .env|اتباع ‎.env
On|تشغيل
Off|إيقاف
Auto-update|التحديث التلقائي
Allow DM opt-in|السماح بالاشتراك في حفظ الخاص
Archive all servers|أرشفة كل الخوادم
Selected channels|القنوات المحددة
Server ID, channel ID|معرّف الخادم، معرّف القناة
One pair per line. An empty list with all servers off removes server messages at restart. Backups require BACKUP_PASSWORD in .env.|زوج واحد في كل سطر. إذا كانت القائمة فارغة وأرشفة كل الخوادم معطلة، تُحذف رسائل الخوادم عند إعادة التشغيل. يلزم BACKUP_PASSWORD للنسخ.
Bot profiles|ملفات البوتات
Add profile|إضافة ملف
Slots follow token order. Profiles can narrow the global limits. Leave channel IDs blank to inherit the global scope.|الترتيب حسب الرموز. يمكن تضييق النطاق العام لكل بوت. اترك معرّفات القنوات فارغة لاعتماد النطاق العام.
Advanced TOML editor|محرر TOML متقدم
Bot slot|رقم البوت
Allowed channel IDs|معرّفات القنوات المسموحة
Record messages|حفظ الرسائل
Remove|إزالة
Low disk space. Review storage in Activity.|المساحة منخفضة. راجع التخزين في النشاط.
No events yet|لا توجد أحداث بعد
No matching records|لا توجد نتائج
Direct messages|الرسائل الخاصة
Username unavailable|اسم المستخدم غير متوفر
Dashboard locked.|اللوحة مقفلة.
Invalid dashboard token|رمز اللوحة غير صحيح
Text|نصوص
Protected logs|السجلات المحمية
Database|قاعدة البيانات
Disk free|المساحة المتاحة
More messages · est.|السعة المتبقية تقريباً
Low disk space|مساحة منخفضة
SQLite database|قاعدة بيانات SQLite
Passed|سليم
Checking…|جارٍ الفحص…
Changelog|التغييرات
No cached warnings|لا تحذيرات معروفة
Check free space|راجع المساحة المتاحة
Review config.toml and bot slots|راجع config.toml وأرقام البوتات
Check database integrity and permissions|راجع سلامة قاعدة البيانات والأذونات
Disabled|معطّل
Scheduled|مجدول
Latest|آخر إصدار
Update available|تحديث متوفر
No changelog available.|لا يتوفر سجل تغييرات.
Saving|جارٍ الحفظ
Missing backup password|كلمة مرور النسخ غير موجودة
Invalid backup settings|إعدادات النسخ غير صالحة
Failed · retry in one minute|فشل النسخ · إعادة المحاولة بعد دقيقة
Installed|مثبّت
First launch|التشغيل الأول
Backup saved|تم النسخ الاحتياطي
Backup failed|فشل النسخ الاحتياطي
Update failed|فشل التحديث
Bot error|خطأ في البوت
Automatic rollback|رجوع تلقائي
Manual rollback|رجوع يدوي
Crash recovery|التعافي بعد التعطل
Recovery stopped|توقف التعافي
Live · Newest first|مباشر · الأحدث أولاً
Newest first · Checking every five seconds|الأحدث أولاً · فحص كل خمس ثوانٍ
Live view paused · Recording continues|العرض متوقف مؤقتاً · الحفظ مستمر
Older messages · Return to page 1 for live updates|رسائل قديمة · ارجع للصفحة الأولى للعرض المباشر
Editing config.toml · Public access changes within seconds|تعديل config.toml · يتغير الوصول العام خلال ثوانٍ
Saved. Public access changes within seconds. Restart for other changes.|تم الحفظ. يتغير الوصول العام خلال ثوانٍ. أعد التشغيل لباقي التغييرات.
Visual changes pending. Save or reload before editing TOML.|تعديلات معلّقة. احفظ أو أعد التحميل قبل تعديل TOML.
Review the highlighted fields.|راجع الحقول المحددة.
Use one server and channel pair per line.|أدخل معرّف الخادم والقناة في كل سطر.
Every bot already has a profile.|لكل بوت ملف بالفعل.
Save config.toml? Public access changes within seconds. After restart, retention and channel changes can delete archived messages or expand recording. Confirm that recording is authorized.|هل تريد حفظ الإعدادات؟ سيتغير الوصول العام خلال ثوانٍ. قد تُحذف رسائل أو يتسع نطاق الحفظ عند إعادة التشغيل. تأكد من الإذن.
Discard unsaved changes and reload config.toml?|هل تريد تجاهل التعديلات وإعادة تحميل الملف؟
Delete this author’s messages and stop saving their posts across all servers?|هل تريد حذف رسائل الكاتب وإيقاف حفظها في كل الخوادم؟`.split('\n').map(row=>row.split('|')));
let rtl=false;
try{rtl=localStorage.getItem('ms-language')==='ar';}catch{}
function tr(value){return rtl?(arabic.get(value)||value):value;}
function localize(){
  const root=document.documentElement;
  root.lang=rtl?'ar':'en';root.dir=rtl?'rtl':'ltr';
  const language=document.getElementById('language');
  language.textContent=rtl?'English':'العربية';language.lang=rtl?'en':'ar';
  if(!rtl)return;
  document.querySelector('footer').textContent='Message Saver  /  2.5.1V  ·  لوحة محلية';
  const nodes=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
  while(nodes.nextNode()){
    const node=nodes.currentNode,key=node.data.trim().replace(/\s+/g,' ');
    if(arabic.has(key))node.data=node.data.replace(node.data.trim(),tr(key));
  }
  document.querySelectorAll('[placeholder]').forEach(el=>el.placeholder=tr(el.placeholder));
}
localize();
